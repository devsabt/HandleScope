use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, SystemTime},
};

use handlescout_domain::{
    entities::{AvailabilityResult, CheckContext, CheckJob, Progress},
    enums::Platform,
    errors::ProviderError,
    providers::PlatformProvider,
    value_objects::SessionId,
};
use tokio::{
    sync::{Semaphore, mpsc},
    task::JoinSet,
    time::Instant,
};
use tokio_util::sync::CancellationToken;

use crate::{events::CheckerEvent, pacer::Pacer};

#[derive(Debug, Clone, Copy)]
pub struct EnginePolicy {
    pub max_concurrency: usize,
    pub request_delay: Duration,
    pub max_retries: u32,
    pub base_backoff: Duration,
    /// Longer rate limits are reported instead of waited out.
    pub max_retry_wait: Duration,
}

struct Slot {
    provider: Arc<dyn PlatformProvider>,
    pacer: Pacer,
}

pub(crate) struct Shared {
    slots: HashMap<Platform, Slot>,
    permits: Semaphore,
    policy: EnginePolicy,
}

/// Keep one engine for the whole application so rate limits are remembered.
#[derive(Clone)]
pub struct CheckEngine {
    pub(crate) shared: Arc<Shared>,
}

impl CheckEngine {
    pub fn new(providers: Vec<Arc<dyn PlatformProvider>>, policy: EnginePolicy) -> Self {
        let slots = providers
            .into_iter()
            .map(|provider| {
                let platform = provider.platform();
                let pacer = Pacer::default();
                (platform, Slot { provider, pacer })
            })
            .collect();
        let permits = Semaphore::new(policy.max_concurrency.max(1));
        Self {
            shared: Arc::new(Shared {
                slots,
                permits,
                policy,
            }),
        }
    }

    /// Runs the jobs, emitting events as each one finishes.
    ///
    /// Spawns one task per job, which suits single checks. Bulk processing
    /// must feed this in pages.
    pub async fn run(
        &self,
        session: SessionId,
        jobs: Vec<CheckJob>,
        events: mpsc::Sender<CheckerEvent>,
        cancel: CancellationToken,
    ) -> Progress {
        // Dropping the event receiver cancels only this run.
        let cancel = cancel.child_token();
        let mut progress = Progress::new(jobs.len());
        let mut tasks = JoinSet::new();
        let mut running = HashMap::new();

        for job in jobs {
            let shared = Arc::clone(&self.shared);
            let (events, cancel, task_job) = (events.clone(), cancel.clone(), job.clone());
            let handle = tasks.spawn(async move {
                tokio::select! {
                    biased;
                    () = cancel.cancelled() => None,
                    result = shared.check(session, task_job, &events) => Some(result),
                }
            });
            running.insert(handle.id(), job);
        }

        while let Some(joined) = tasks.join_next_with_id().await {
            let result = match joined {
                Ok((_, Some(result))) => result,
                Ok((_, None)) => continue,
                // A panicking provider must not lose its job.
                Err(error) => match running.get(&error.id()) {
                    Some(job) => AvailabilityResult::error(
                        context(job, Instant::now()),
                        "the provider stopped unexpectedly",
                    ),
                    None => continue,
                },
            };
            progress.record(result.status());
            let completed = CheckerEvent::CheckCompleted { session, result };
            let updated = CheckerEvent::ProgressUpdated { session, progress };
            if events.send(completed).await.is_err() || events.send(updated).await.is_err() {
                cancel.cancel();
            }
        }

        let last = if progress.remaining() > 0 {
            CheckerEvent::ProcessCancelled { session }
        } else {
            CheckerEvent::ProcessCompleted { session }
        };
        // Nobody listening is not an error at this point.
        let _ = events.send(last).await;
        progress
    }
}

pub(crate) fn context(job: &CheckJob, started: Instant) -> CheckContext {
    CheckContext {
        username: job.username.clone(),
        platform: job.platform,
        checked_at: SystemTime::now(),
        duration: started.elapsed(),
    }
}

impl Shared {
    async fn check(
        &self,
        session: SessionId,
        job: CheckJob,
        events: &mpsc::Sender<CheckerEvent>,
    ) -> AvailabilityResult {
        let started = Instant::now();
        let started_event = CheckerEvent::CheckStarted {
            session,
            username: job.username.clone(),
            platform: job.platform,
        };
        // A closed channel is handled by the collector loop.
        let _ = events.send(started_event).await;

        match self.try_check(&job).await {
            Ok(result) => result,
            Err(error) => AvailabilityResult::error(context(&job, started), error.to_string()),
        }
    }

    /// Validates, then asks the provider, retrying temporary failures.
    pub(crate) async fn try_check(
        &self,
        job: &CheckJob,
    ) -> Result<AvailabilityResult, ProviderError> {
        let started = Instant::now();
        let Some(slot) = self.slots.get(&job.platform) else {
            return Ok(AvailabilityResult::error(
                context(job, started),
                "platform not configured",
            ));
        };
        if let Err(violation) = slot.provider.validate(&job.username) {
            return Ok(AvailabilityResult::invalid(
                context(job, started),
                violation.0,
            ));
        }
        let mut attempt = 0;
        loop {
            let error = match self.attempt(slot, job).await {
                Ok(result) => return Ok(result),
                Err(error) => error,
            };
            let Some(wait) = self.retry_wait(slot, &error, attempt).await else {
                return Err(error);
            };
            slot.pacer.defer(wait).await;
            attempt += 1;
        }
    }

    async fn attempt(
        &self,
        slot: &Slot,
        job: &CheckJob,
    ) -> Result<AvailabilityResult, ProviderError> {
        slot.pacer.wait(self.policy.request_delay).await?;
        // Taken after pacing so a waiting platform does not starve the others.
        let _permit = self
            .permits
            .acquire()
            .await
            .map_err(|_| ProviderError::Network("engine is shutting down".into()))?;
        slot.provider.check_username(&job.username).await
    }

    /// Returns how long to wait before retrying, or `None` to give up.
    async fn retry_wait(
        &self,
        slot: &Slot,
        error: &ProviderError,
        attempt: u32,
    ) -> Option<Duration> {
        match error {
            ProviderError::Unauthorized | ProviderError::Forbidden => {
                slot.pacer.block(error.clone(), None).await;
                return None;
            }
            ProviderError::RateLimited {
                retry_after: Some(wait),
            } if *wait > self.policy.max_retry_wait => {
                slot.pacer.block(error.clone(), Some(*wait)).await;
                return None;
            }
            _ => {}
        }
        if !error.is_retryable() || attempt >= self.policy.max_retries {
            return None;
        }
        if let ProviderError::RateLimited {
            retry_after: Some(wait),
        } = error
        {
            return Some(*wait);
        }
        let backoff = self.policy.base_backoff * 2u32.saturating_pow(attempt);
        // Cheap jitter: up to a quarter extra, taken from the clock.
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let jitter = backoff / 4 * (nanos % 1000) / 1000;
        Some((backoff + jitter).min(self.policy.max_retry_wait))
    }
}
