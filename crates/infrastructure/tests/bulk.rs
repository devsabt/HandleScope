// Test helpers may panic on setup failure.
#![allow(clippy::unwrap_used)]

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime},
};

use async_trait::async_trait;
use handlescout_application::{
    BulkControl, BulkLimits, CheckEngine, CheckerEvent, EnginePolicy,
    wordlist::{self, ImportRules},
};
use handlescout_domain::{
    entities::*, enums::*, errors::*, providers::PlatformProvider, repositories::SessionRepository,
    value_objects::*,
};
use handlescout_infrastructure::{
    database::SqliteRepository,
    export::{ExportFormat, export},
};
use tokio::sync::mpsc;

/// Rate limits every call after `allow`; errors on the name "flaky".
struct Fake {
    platform: Platform,
    calls: AtomicUsize,
    allow: usize,
}

#[async_trait]
impl PlatformProvider for Fake {
    fn platform(&self) -> Platform {
        self.platform
    }
    fn validate(&self, _: &Username) -> Result<(), RuleViolation> {
        Ok(())
    }
    async fn check_username(&self, name: &Username) -> Result<AvailabilityResult, ProviderError> {
        if self.calls.fetch_add(1, Ordering::SeqCst) >= self.allow {
            return Err(ProviderError::RateLimited { retry_after: None });
        }
        if name.as_str() == "flaky" {
            return Err(ProviderError::Server(500));
        }
        Ok(AvailabilityResult::likely_available(CheckContext {
            username: name.clone(),
            platform: self.platform,
            checked_at: SystemTime::now(),
            duration: Duration::ZERO,
        }))
    }
}

fn engine(github_allows: usize) -> CheckEngine {
    let fake = |platform, allow| -> Arc<dyn PlatformProvider> {
        Arc::new(Fake {
            platform,
            calls: AtomicUsize::new(0),
            allow,
        })
    };
    CheckEngine::new(
        vec![
            fake(Platform::GitHub, github_allows),
            fake(Platform::X, usize::MAX),
        ],
        EnginePolicy {
            max_concurrency: 2,
            request_delay: Duration::ZERO,
            max_retries: 0,
            base_backoff: Duration::ZERO,
            max_retry_wait: Duration::ZERO,
        },
    )
}

async fn setup(names: &str) -> (tempfile::TempDir, Arc<SqliteRepository>, SessionId) {
    let dir = tempfile::tempdir().unwrap();
    let repository = Arc::new(
        SqliteRepository::open(&dir.path().join("t.db"))
            .await
            .unwrap(),
    );
    let jobs: Vec<_> = wordlist::parse(names, ImportRules::default())
        .usernames
        .into_iter()
        .flat_map(|username| {
            [Platform::GitHub, Platform::X].map(|platform| CheckJob {
                username: username.clone(),
                platform,
            })
        })
        .collect();
    let session = CheckSession::new(SessionKind::Bulk, SystemTime::now());
    repository.create(&session, &jobs).await.unwrap();
    (dir, repository, session.id())
}

async fn run(
    engine: CheckEngine,
    repository: Arc<SqliteRepository>,
    id: SessionId,
    limits: BulkLimits,
) -> Progress {
    let (sender, mut receiver) = mpsc::channel(8);
    let drain = tokio::spawn(async move { while receiver.recv().await.is_some() {} });
    let progress = engine
        .run_saved(repository, id, limits, sender, BulkControl::default())
        .await
        .unwrap();
    drain.await.unwrap();
    progress
}

#[test]
fn wordlists_are_cleaned() {
    let list = wordlist::parse(
        "\u{feff}Abc\r\n# note\n\n@abc\nbad name\nxyz\n",
        ImportRules::default(),
    );
    assert_eq!(list.usernames.len(), 2);
    assert_eq!((list.duplicates, list.rejected.len()), (1, 1));
    assert_eq!(list.rejected[0].0, 5);
}

#[tokio::test]
async fn a_rate_limited_platform_keeps_its_jobs_and_resumes() {
    let (_dir, repository, id) = setup("a\nb\nc").await;
    let first = run(engine(1), repository.clone(), id, BulkLimits::new()).await;
    assert_eq!((first.completed(), first.remaining()), (4, 2));
    let state = repository.session(id).await.unwrap().state();
    assert_eq!(state, SessionState::Interrupted);

    let second = run(
        engine(usize::MAX),
        repository.clone(),
        id,
        BulkLimits::new(),
    )
    .await;
    assert_eq!((second.completed(), second.remaining()), (6, 0));
    assert_eq!(repository.results(id, 0, 100).await.unwrap().len(), 6);
}

#[tokio::test]
async fn limits_and_error_retry() {
    let (_dir, repository, id) = setup("a\nflaky").await;
    let limits = BulkLimits::from([(Platform::X, 0)]);
    let progress = run(engine(usize::MAX), repository.clone(), id, limits).await;
    assert_eq!(
        (progress.available, progress.failed, progress.remaining()),
        (1, 1, 2)
    );
    repository.requeue_errors(id).await.unwrap();
    assert_eq!(repository.progress(id).await.unwrap().remaining(), 3);
}

#[tokio::test]
async fn pause_holds_work_and_cancel_keeps_it_pending() {
    let (_dir, repository, id) = setup("a\nb").await;
    let control = BulkControl::default();
    control.pause();
    let (sender, mut receiver) = mpsc::channel(64);
    let handle = control.clone();
    let task_repository = repository.clone();
    let task = tokio::spawn(async move {
        engine(usize::MAX)
            .run_saved(task_repository, id, BulkLimits::new(), sender, handle)
            .await
    });
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(repository.progress(id).await.unwrap().completed(), 0);
    control.cancel();
    assert_eq!(task.await.unwrap().unwrap().completed(), 0);
    let mut last = None;
    while let Some(event) = receiver.recv().await {
        last = Some(event);
    }
    assert!(matches!(last, Some(CheckerEvent::ProcessCancelled { .. })));
}

#[tokio::test]
async fn large_lists_survive_reopening_and_export() {
    let names: String = (0..600).map(|n| format!("name{n}\n")).collect();
    let (dir, repository, id) = setup(&format!("=cmd\n{names}")).await;
    run(
        engine(usize::MAX),
        repository.clone(),
        id,
        BulkLimits::new(),
    )
    .await;
    drop(repository);

    let reopened = SqliteRepository::open(&dir.path().join("t.db"))
        .await
        .unwrap();
    let csv = dir.path().join("out.csv");
    let json = dir.path().join("out.json");
    assert_eq!(
        export(&reopened, id, ExportFormat::Csv, &csv)
            .await
            .unwrap(),
        1202
    );
    export(&reopened, id, ExportFormat::Json, &json)
        .await
        .unwrap();
    assert!(std::fs::read_to_string(csv).unwrap().contains("\n'=cmd,"));
    let parsed: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(json).unwrap()).unwrap();
    assert_eq!(parsed.len(), 1202);
}

#[tokio::test]
async fn a_session_left_running_by_a_crash_resumes() {
    let (_dir, repository, id) = setup("a\nb").await;
    repository
        .set_state(id, SessionState::Running)
        .await
        .unwrap();
    let progress = run(
        engine(usize::MAX),
        repository.clone(),
        id,
        BulkLimits::new(),
    )
    .await;
    assert_eq!(progress.remaining(), 0);
    let state = repository.session(id).await.unwrap().state();
    assert_eq!(state, SessionState::Completed);
}

#[tokio::test]
async fn statistics_count_each_name_once() {
    let (_dir, repository, id) = setup("Abc\nxyz").await;
    run(
        engine(usize::MAX),
        repository.clone(),
        id,
        BulkLimits::new(),
    )
    .await;
    let statistics = repository.statistics().await.unwrap();
    assert_eq!(statistics.usernames, 2);
    let total: usize = statistics.platforms.iter().map(|(_, p)| p.total).sum();
    assert_eq!(total, 4);
}
