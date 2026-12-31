use std::{io::BufRead, path::Path, sync::Arc, time::SystemTime};

use anyhow::{Context, bail};
use handlescout_application::{
    BulkControl, BulkLimits, CheckerEvent, Credential,
    wordlist::{self, ImportRules},
};
use handlescout_domain::{
    entities::{AvailabilityResult, CheckJob, CheckSession, SessionKind},
    enums::{AvailabilityStatus, Platform},
    repositories::SessionRepository,
    value_objects::{SessionId, Username},
};
use handlescout_infrastructure::{
    configuration::{AppConfig, default_database_path},
    database::SqliteRepository,
    export::{ExportFormat, export},
};
use tokio::sync::mpsc;

use crate::{settings, wiring};

const USAGE: &str = "usage:
  handlescout <username>
  handlescout bulk <wordlist.txt>
  handlescout sessions
  handlescout resume <session>
  handlescout retry <session>
  handlescout export <session> <file.csv|file.json>";

const MAX_WORDLIST_BYTES: u64 = 5 * 1024 * 1024;

pub async fn run(config: &AppConfig, arguments: &[String]) -> anyhow::Result<()> {
    let repository = Arc::new(SqliteRepository::open(&default_database_path()?).await?);
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["bulk", path] => {
            let names = load(Path::new(path))?;
            let id = create(config, &*repository, SessionKind::Bulk, names).await?;
            execute(config, repository, id).await
        }
        ["sessions"] => {
            for (session, progress) in repository.sessions().await? {
                println!(
                    "{}  {:?}  {:?}  {}/{}",
                    session.id().as_uuid(),
                    session.kind(),
                    session.state(),
                    progress.completed(),
                    progress.total
                );
            }
            Ok(())
        }
        ["resume", id] => execute(config, repository, parse_id(id)?).await,
        ["retry", id] => {
            let id = parse_id(id)?;
            repository.requeue_errors(id).await?;
            execute(config, repository, id).await
        }
        ["export", id, path] => {
            let format = match Path::new(path).extension().and_then(|e| e.to_str()) {
                Some("csv") => ExportFormat::Csv,
                Some("json") => ExportFormat::Json,
                _ => bail!("the file must end in .csv or .json"),
            };
            let count = export(&*repository, parse_id(id)?, format, Path::new(path)).await?;
            println!("wrote {count} results to {path}");
            Ok(())
        }
        [name] if !["bulk", "resume", "retry", "export"].contains(name) => {
            let names = vec![Username::parse(name)?];
            let id = create(config, &*repository, SessionKind::Single, names).await?;
            execute(config, repository, id).await
        }
        _ => bail!("{USAGE}"),
    }
}

fn parse_id(text: &str) -> anyhow::Result<SessionId> {
    Ok(SessionId::from_uuid(
        text.parse().context("not a session id")?,
    ))
}

fn load(path: &Path) -> anyhow::Result<Vec<Username>> {
    let size = std::fs::metadata(path)
        .with_context(|| format!("cannot read {}", path.display()))?
        .len();
    if size > MAX_WORDLIST_BYTES {
        bail!("the wordlist is larger than 5 MB");
    }
    let text = std::fs::read_to_string(path).context("the wordlist is not UTF-8 text")?;
    let list = wordlist::parse(&text, ImportRules::default());
    println!(
        "{} names, {} duplicates, {} rejected lines, {} over the limit",
        list.usernames.len(),
        list.duplicates,
        list.rejected.len(),
        list.truncated
    );
    for (line, reason) in list.rejected.iter().take(10) {
        println!("  line {line}: {reason}");
    }
    if list.usernames.is_empty() {
        bail!("nothing to check");
    }
    Ok(list.usernames)
}

async fn create(
    config: &AppConfig,
    repository: &dyn SessionRepository,
    kind: SessionKind,
    names: Vec<Username>,
) -> anyhow::Result<SessionId> {
    let platforms = config
        .default_platforms
        .iter()
        .map(|id| id.parse::<Platform>())
        .collect::<Result<Vec<_>, _>>()?;
    let jobs: Vec<CheckJob> = names
        .iter()
        .flat_map(|username| {
            platforms.iter().map(|&platform| CheckJob {
                username: username.clone(),
                platform,
            })
        })
        .collect();
    let session = CheckSession::new(kind, SystemTime::now());
    repository.create(&session, &jobs).await?;
    Ok(session.id())
}

async fn execute(
    config: &AppConfig,
    repository: Arc<SqliteRepository>,
    id: SessionId,
) -> anyhow::Result<()> {
    let vault = settings::vault();
    let lookup = settings::lookup(&vault).await?;
    let engine = wiring::engine(config, &lookup)?;
    let limits = if lookup.contains_key(&Credential::XToken) {
        let cap = config.network.max_x_lookups_per_run;
        println!("X lookups are billed; this run stops after {cap}");
        BulkLimits::from([(Platform::X, cap)])
    } else {
        BulkLimits::new()
    };
    println!("session {}", id.as_uuid());
    println!("type p to pause, r to resume (then Enter); Ctrl+C stops");

    let control = BulkControl::default();
    let interrupt = control.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            interrupt.cancel();
        }
    });
    let keys = control.clone();
    // A plain thread, so a blocked read never delays shutdown.
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            match line.trim() {
                "p" => keys.pause(),
                "r" => keys.resume(),
                _ => {}
            }
        }
    });

    let (sender, mut events) = mpsc::channel(64);
    let run = tokio::spawn(async move {
        engine
            .run_saved(repository, id, limits, sender, control)
            .await
    });
    while let Some(event) = events.recv().await {
        match event {
            CheckerEvent::CheckCompleted { result, .. } => print(&result),
            CheckerEvent::ProcessPaused { .. } => println!("paused"),
            CheckerEvent::ProcessResumed { .. } => println!("resumed"),
            CheckerEvent::PlatformSuspended {
                platform, reason, ..
            } => println!("{platform} suspended: {reason}. Resume this session later."),
            _ => {}
        }
    }
    let p = run.await??;
    println!(
        "checked {} of {}: {} likely available, {} taken, {} unknown, {} invalid, {} failed",
        p.completed(),
        p.total,
        p.available,
        p.taken,
        p.unknown,
        p.invalid,
        p.failed
    );
    Ok(())
}

fn print(result: &AvailabilityResult) {
    let status = match result.status() {
        AvailabilityStatus::Available => "Likely available",
        AvailabilityStatus::Taken => "Taken",
        AvailabilityStatus::Unknown => "Unknown",
        AvailabilityStatus::Invalid => "Invalid",
        AvailabilityStatus::Error => "Error",
    };
    let url = result.profile_url().map_or("", |u| u.as_str());
    let detail = result.detail().unwrap_or_default();
    println!(
        "{:<24} {:<10} {status:<17} {url} {detail}",
        result.context().username.as_str(),
        result.context().platform.to_string()
    );
}
