// Test helpers may panic on setup failure.
#![allow(clippy::unwrap_used)]

use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime},
};

use async_trait::async_trait;
use handlescout_application::{CheckEngine, CheckerEvent, EnginePolicy};
use handlescout_domain::{
    entities::*, enums::*, errors::*, providers::PlatformProvider, value_objects::*,
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// Fails with each scripted error in turn, then reports likely available.
#[derive(Default)]
struct Fake {
    errors: Mutex<VecDeque<ProviderError>>,
    calls: AtomicUsize,
}

#[async_trait]
impl PlatformProvider for Fake {
    fn platform(&self) -> Platform {
        Platform::GitHub
    }
    fn validate(&self, name: &Username) -> Result<(), RuleViolation> {
        match name.as_str() {
            "bad" => Err(RuleViolation("bad name".into())),
            _ => Ok(()),
        }
    }
    async fn check_username(&self, name: &Username) -> Result<AvailabilityResult, ProviderError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if let Some(error) = self.errors.lock().unwrap().pop_front() {
            return Err(error);
        }
        Ok(AvailabilityResult::likely_available(CheckContext {
            username: name.clone(),
            platform: Platform::GitHub,
            checked_at: SystemTime::now(),
            duration: Duration::ZERO,
        }))
    }
}

async fn run(
    errors: Vec<ProviderError>,
    names: &[&str],
    cancel: CancellationToken,
) -> (Progress, usize, Vec<CheckerEvent>) {
    let fake = Arc::new(Fake {
        errors: Mutex::new(errors.into()),
        ..Fake::default()
    });
    let policy = EnginePolicy {
        max_concurrency: 2,
        request_delay: Duration::from_secs(1),
        max_retries: 2,
        base_backoff: Duration::from_secs(1),
        max_retry_wait: Duration::from_secs(60),
    };
    let jobs = names
        .iter()
        .map(|n| CheckJob {
            username: Username::parse(n).unwrap(),
            platform: Platform::GitHub,
        })
        .collect();
    let (sender, mut receiver) = mpsc::channel(100);
    let engine = CheckEngine::new(vec![fake.clone()], policy);
    let progress = engine.run(SessionId::new(), jobs, sender, cancel).await;
    let mut events = Vec::new();
    while let Some(event) = receiver.recv().await {
        events.push(event);
    }
    (progress, fake.calls.load(Ordering::SeqCst), events)
}

#[tokio::test(start_paused = true)]
async fn temporary_errors_are_retried() {
    let errors = vec![ProviderError::Server(500), ProviderError::Timeout];
    let (progress, calls, events) = run(errors, &["a"], CancellationToken::new()).await;
    assert_eq!((progress.available, calls), (1, 3));
    assert!(matches!(
        events.last(),
        Some(CheckerEvent::ProcessCompleted { .. })
    ));
}

#[tokio::test(start_paused = true)]
async fn retries_are_bounded() {
    let errors = vec![ProviderError::Server(500); 9];
    let (progress, calls, _) = run(errors, &["a"], CancellationToken::new()).await;
    assert_eq!((progress.failed, calls), (1, 3));
}

#[tokio::test(start_paused = true)]
async fn rejected_credentials_stop_further_requests() {
    let errors = vec![ProviderError::Unauthorized];
    let (progress, calls, _) = run(errors, &["a", "b", "c"], CancellationToken::new()).await;
    assert_eq!((progress.failed, calls), (3, 1));
}

#[tokio::test(start_paused = true)]
async fn long_rate_limits_are_not_waited_out() {
    let errors = vec![ProviderError::RateLimited {
        retry_after: Some(Duration::from_secs(3600)),
    }];
    let (progress, calls, _) = run(errors, &["a", "b"], CancellationToken::new()).await;
    assert_eq!((progress.failed, calls), (2, 1));
}

#[tokio::test(start_paused = true)]
async fn invalid_names_make_no_request() {
    let (progress, calls, _) = run(vec![], &["bad"], CancellationToken::new()).await;
    assert_eq!((progress.invalid, calls), (1, 0));
}

#[tokio::test]
async fn cancelled_run_reports_no_results() {
    let cancel = CancellationToken::new();
    cancel.cancel();
    let (progress, calls, events) = run(vec![], &["a", "b"], cancel).await;
    assert_eq!((progress.completed(), calls), (0, 0));
    assert!(matches!(
        events.last(),
        Some(CheckerEvent::ProcessCancelled { .. })
    ));
}
