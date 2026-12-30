//! Saved runs. Every result is stored before anyone is told about it.
//!
//! Each platform has its own lane that works through its jobs in order, so a
//! slow or blocked platform never holds back the others.

use std::{collections::HashMap, sync::Arc};

use handlescout_domain::{
    entities::{CheckJob, CheckSession, Progress, SessionState},
    enums::Platform,
    errors::{ProviderError, RepositoryError},
    repositories::SessionRepository,
    value_objects::SessionId,
};
use tokio::{
    sync::{Mutex, mpsc, watch},
    task::JoinSet,
};
use tokio_util::sync::CancellationToken;

use crate::{CheckEngine, CheckerEvent, engine::context};

const PAGE: usize = 50;
/// This many network failures in a row suggests the connection is down.
const NETWORK_FAILURE_LIMIT: u32 = 5;

/// The most jobs a platform may run in one go; absent means no limit.
pub type BulkLimits = HashMap<Platform, usize>;

#[derive(Clone)]
pub struct BulkControl {
    pause: watch::Sender<bool>,
    cancel: CancellationToken,
}

impl Default for BulkControl {
    fn default() -> Self {
        Self {
            pause: watch::Sender::new(false),
            cancel: CancellationToken::new(),
        }
    }
}

impl BulkControl {
    pub fn pause(&self) {
        self.pause.send_replace(true);
    }
    pub fn resume(&self) {
        self.pause.send_replace(false);
    }
    /// Stops the run. A control cannot be reused after this.
    pub fn cancel(&self) {
        self.cancel.cancel();
    }
}

struct Run {
    engine: CheckEngine,
    repository: Arc<dyn SessionRepository>,
    session: SessionId,
    events: mpsc::Sender<CheckerEvent>,
    cancel: CancellationToken,
    progress: Mutex<Progress>,
}

impl Run {
    /// A listener that has gone away must not stop results being saved.
    async fn emit(&self, event: CheckerEvent) {
        let _ = self.events.send(event).await;
    }

    async fn lane(
        &self,
        platform: Platform,
        mut budget: usize,
        mut paused: watch::Receiver<bool>,
    ) -> Result<(), RepositoryError> {
        let mut network_failures = 0;
        loop {
            let jobs = self
                .repository
                .pending_jobs(self.session, platform, PAGE.min(budget))
                .await?;
            if jobs.is_empty() {
                return Ok(());
            }
            for job in jobs {
                tokio::select! {
                    biased;
                    () = self.cancel.cancelled() => return Ok(()),
                    ready = paused.wait_for(|p| !p) => if ready.is_err() { return Ok(()) },
                }
                let outcome = tokio::select! {
                    biased;
                    () = self.cancel.cancelled() => return Ok(()),
                    outcome = self.check(&job) => outcome,
                };
                budget -= 1;
                let result = match outcome {
                    Ok(result) => {
                        network_failures = 0;
                        result
                    }
                    Err(error) => {
                        if matches!(error, ProviderError::Network(_) | ProviderError::Timeout) {
                            network_failures += 1;
                        }
                        let stop = matches!(
                            error,
                            ProviderError::Unauthorized
                                | ProviderError::Forbidden
                                | ProviderError::RateLimited { .. }
                        );
                        if stop || network_failures >= NETWORK_FAILURE_LIMIT {
                            self.emit(CheckerEvent::PlatformSuspended {
                                session: self.session,
                                platform,
                                reason: error.to_string(),
                            })
                            .await;
                            return Ok(());
                        }
                        handlescout_domain::entities::AvailabilityResult::error(
                            context(&job, tokio::time::Instant::now()),
                            error.to_string(),
                        )
                    }
                };
                self.repository.record(self.session, &result).await?;
                // Held while sending so progress events stay in order.
                let mut progress = self.progress.lock().await;
                progress.record(result.status());
                let session = self.session;
                self.emit(CheckerEvent::CheckCompleted { session, result })
                    .await;
                let progress = *progress;
                self.emit(CheckerEvent::ProgressUpdated { session, progress })
                    .await;
            }
        }
    }

    async fn check(
        &self,
        job: &CheckJob,
    ) -> Result<handlescout_domain::entities::AvailabilityResult, ProviderError> {
        self.emit(CheckerEvent::CheckStarted {
            session: self.session,
            username: job.username.clone(),
            platform: job.platform,
        })
        .await;
        self.engine.shared.try_check(job).await
    }
}

impl CheckEngine {
    /// Runs, or resumes, the pending jobs of a saved session.
    pub async fn run_saved(
        &self,
        repository: Arc<dyn SessionRepository>,
        session: SessionId,
        limits: BulkLimits,
        events: mpsc::Sender<CheckerEvent>,
        control: BulkControl,
    ) -> Result<Progress, RepositoryError> {
        let mut saved: CheckSession = repository.session(session).await?;
        // A session still marked running was cut off by a crash.
        if matches!(saved.state(), SessionState::Running | SessionState::Paused) {
            saved
                .transition(SessionState::Interrupted)
                .map_err(|e| RepositoryError::Storage(e.to_string()))?;
        }
        repository.set_state(session, SessionState::Running).await?;

        let run = Arc::new(Run {
            engine: self.clone(),
            progress: Mutex::new(repository.progress(session).await?),
            repository: Arc::clone(&repository),
            session,
            events,
            cancel: control.cancel.clone(),
        });

        let mut lanes = JoinSet::new();
        for platform in Platform::ALL {
            let run = Arc::clone(&run);
            let budget = limits.get(&platform).copied().unwrap_or(usize::MAX);
            let paused = control.pause.subscribe();
            lanes.spawn(async move { run.lane(platform, budget, paused).await });
        }

        let mut paused = control.pause.subscribe();
        let mut failure = None;
        loop {
            tokio::select! {
                joined = lanes.join_next() => {
                    let error = match joined {
                        None => break,
                        Some(Ok(Ok(()))) => continue,
                        Some(Ok(Err(error))) => error.to_string(),
                        Some(Err(error)) => error.to_string(),
                    };
                    run.cancel.cancel();
                    failure.get_or_insert(error);
                }
                Ok(()) = paused.changed() => {
                    let is_paused = *paused.borrow_and_update();
                    let (state, event) = if is_paused {
                        (SessionState::Paused, CheckerEvent::ProcessPaused { session })
                    } else {
                        (SessionState::Running, CheckerEvent::ProcessResumed { session })
                    };
                    repository.set_state(session, state).await?;
                    run.emit(event).await;
                }
            }
        }

        let progress = *run.progress.lock().await;
        let (state, event) = if let Some(reason) = failure.clone() {
            (
                SessionState::Interrupted,
                CheckerEvent::ProcessFailed { session, reason },
            )
        } else if progress.remaining() == 0 {
            (
                SessionState::Completed,
                CheckerEvent::ProcessCompleted { session },
            )
        } else if control.cancel.is_cancelled() {
            (
                SessionState::Cancelled,
                CheckerEvent::ProcessCancelled { session },
            )
        } else {
            (
                SessionState::Interrupted,
                CheckerEvent::ProcessInterrupted { session },
            )
        };
        repository.set_state(session, state).await?;
        run.emit(event).await;
        match failure {
            Some(reason) => Err(RepositoryError::Storage(reason)),
            None => Ok(progress),
        }
    }
}
