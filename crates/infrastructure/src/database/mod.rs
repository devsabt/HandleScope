//! SQLite persistence.

mod codec;
mod rows;

use std::{path::Path, time::Duration};

use async_trait::async_trait;
use handlescout_domain::{
    entities::{AvailabilityResult, CheckJob, CheckSession, Progress, SessionState, Statistics},
    enums::Platform,
    errors::RepositoryError,
    repositories::SessionRepository,
    value_objects::SessionId,
};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

pub struct SqliteRepository {
    pool: SqlitePool,
}

fn storage(error: impl std::fmt::Display) -> RepositoryError {
    RepositoryError::Storage(error.to_string())
}

impl SqliteRepository {
    /// Opens the database, creating and migrating it as needed.
    pub async fn open(path: &Path) -> Result<Self, RepositoryError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(storage)?;
        }
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Full)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(options)
            .await
            .map_err(storage)?;
        sqlx::migrate!().run(&pool).await.map_err(storage)?;
        Ok(Self { pool })
    }
}

#[async_trait]
impl SessionRepository for SqliteRepository {
    async fn create(
        &self,
        session: &CheckSession,
        jobs: &[CheckJob],
    ) -> Result<(), RepositoryError> {
        let id = session.id().as_uuid().to_string();
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query("INSERT INTO sessions VALUES (?, ?, ?, ?)")
            .bind(&id)
            .bind(codec::kind(session.kind()))
            .bind(codec::state(session.state()))
            .bind(codec::millis(session.created_at()))
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        for (seq, job) in (0_i64..).zip(jobs) {
            sqlx::query("INSERT OR IGNORE INTO jobs VALUES (?, ?, ?, ?)")
                .bind(&id)
                .bind(seq)
                .bind(job.username.as_str())
                .bind(job.platform.id())
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        tx.commit().await.map_err(storage)
    }

    async fn session(&self, id: SessionId) -> Result<CheckSession, RepositoryError> {
        let row = sqlx::query("SELECT * FROM sessions WHERE id = ?")
            .bind(id.as_uuid().to_string())
            .fetch_optional(&self.pool)
            .await
            .map_err(storage)?
            .ok_or(RepositoryError::NotFound)?;
        rows::session(&row)
    }

    async fn sessions(&self) -> Result<Vec<(CheckSession, Progress)>, RepositoryError> {
        let rows = sqlx::query("SELECT * FROM sessions ORDER BY created_at DESC")
            .fetch_all(&self.pool)
            .await
            .map_err(storage)?;
        let mut sessions = Vec::with_capacity(rows.len());
        for row in rows {
            let session = rows::session(&row)?;
            let progress = self.progress(session.id()).await?;
            sessions.push((session, progress));
        }
        Ok(sessions)
    }

    async fn pending_jobs(
        &self,
        id: SessionId,
        platform: Platform,
        limit: usize,
    ) -> Result<Vec<CheckJob>, RepositoryError> {
        let rows = sqlx::query(
            "SELECT j.username, j.platform FROM jobs j
             LEFT JOIN results r USING (session_id, platform, username)
             WHERE j.session_id = ? AND j.platform = ? AND r.status IS NULL
             ORDER BY j.seq LIMIT ?",
        )
        .bind(id.as_uuid().to_string())
        .bind(platform.id())
        .bind(i64::try_from(limit).unwrap_or(i64::MAX))
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?;
        rows.iter().map(rows::job).collect()
    }

    async fn record(
        &self,
        id: SessionId,
        result: &AvailabilityResult,
    ) -> Result<(), RepositoryError> {
        let context = result.context();
        let duration = i64::try_from(context.duration.as_millis()).unwrap_or(i64::MAX);
        sqlx::query("INSERT OR REPLACE INTO results VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(id.as_uuid().to_string())
            .bind(context.username.as_str())
            .bind(context.platform.id())
            .bind(codec::status(result.status()))
            .bind(codec::confidence(result.confidence()))
            .bind(codec::method(result.method()))
            .bind(result.profile_url().map(|u| u.as_str()))
            .bind(result.detail())
            .bind(codec::millis(context.checked_at))
            .bind(duration)
            .execute(&self.pool)
            .await
            .map_err(storage)?;
        Ok(())
    }

    async fn progress(&self, id: SessionId) -> Result<Progress, RepositoryError> {
        let rows: Vec<(Option<String>, i64)> = sqlx::query_as(
            "SELECT r.status, COUNT(*) FROM jobs j
             LEFT JOIN results r USING (session_id, platform, username)
             WHERE j.session_id = ? GROUP BY r.status",
        )
        .bind(id.as_uuid().to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?;
        let mut progress = Progress::default();
        for (status, count) in rows {
            let count = usize::try_from(count).map_err(storage)?;
            progress.total += count;
            if let Some(status) = status {
                let status = codec::read_status(&status)?;
                for _ in 0..count {
                    progress.record(status);
                }
            }
        }
        Ok(progress)
    }

    async fn results(
        &self,
        id: SessionId,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<AvailabilityResult>, RepositoryError> {
        let rows = sqlx::query(
            "SELECT r.* FROM results r
             JOIN jobs j USING (session_id, platform, username)
             WHERE r.session_id = ? ORDER BY j.seq LIMIT ? OFFSET ?",
        )
        .bind(id.as_uuid().to_string())
        .bind(i64::try_from(limit).unwrap_or(i64::MAX))
        .bind(i64::try_from(offset).unwrap_or(i64::MAX))
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?;
        rows.iter().map(rows::result).collect()
    }

    async fn requeue_errors(&self, id: SessionId) -> Result<(), RepositoryError> {
        sqlx::query("DELETE FROM results WHERE session_id = ? AND status = 'error'")
            .bind(id.as_uuid().to_string())
            .execute(&self.pool)
            .await
            .map_err(storage)?;
        Ok(())
    }

    async fn statistics(&self) -> Result<Statistics, RepositoryError> {
        let usernames: i64 =
            sqlx::query_scalar("SELECT COUNT(DISTINCT lower(username)) FROM results")
                .fetch_one(&self.pool)
                .await
                .map_err(storage)?;
        let rows: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT platform, status, COUNT(*) FROM results GROUP BY platform, status",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?;
        let mut platforms = Platform::ALL.map(|p| (p, Progress::default()));
        for (platform, status, count) in rows {
            let platform: Platform = platform.parse().map_err(storage)?;
            let status = codec::read_status(&status)?;
            let entry = platforms.iter_mut().find(|(p, _)| *p == platform);
            if let Some((_, progress)) = entry {
                for _ in 0..count {
                    progress.record(status);
                    progress.total += 1;
                }
            }
        }
        Ok(Statistics {
            usernames: usize::try_from(usernames).map_err(storage)?,
            platforms: platforms.into(),
        })
    }

    async fn set_state(&self, id: SessionId, state: SessionState) -> Result<(), RepositoryError> {
        let done = sqlx::query("UPDATE sessions SET state = ? WHERE id = ?")
            .bind(codec::state(state))
            .bind(id.as_uuid().to_string())
            .execute(&self.pool)
            .await
            .map_err(storage)?;
        if done.rows_affected() == 0 {
            return Err(RepositoryError::NotFound);
        }
        Ok(())
    }
}

pub(crate) use codec::millis as unix_millis;

/// The stable status, confidence and method names, shared with export.
pub(crate) fn names(result: &AvailabilityResult) -> (&'static str, &'static str, &'static str) {
    (
        codec::status(result.status()),
        codec::confidence(result.confidence()),
        codec::method(result.method()),
    )
}
