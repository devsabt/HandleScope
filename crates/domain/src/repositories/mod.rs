use async_trait::async_trait;

use crate::{
    entities::{AvailabilityResult, CheckJob, CheckSession, Progress, SessionState, Statistics},
    enums::Platform,
    errors::RepositoryError,
    value_objects::SessionId,
};

#[async_trait]
pub trait SessionRepository: Send + Sync {
    /// Stores the session and all its jobs in one transaction.
    async fn create(
        &self,
        session: &CheckSession,
        jobs: &[CheckJob],
    ) -> Result<(), RepositoryError>;

    async fn session(&self, id: SessionId) -> Result<CheckSession, RepositoryError>;

    async fn sessions(&self) -> Result<Vec<(CheckSession, Progress)>, RepositoryError>;

    /// Jobs for one platform that have no result yet, oldest first.
    async fn pending_jobs(
        &self,
        id: SessionId,
        platform: Platform,
        limit: usize,
    ) -> Result<Vec<CheckJob>, RepositoryError>;

    async fn record(
        &self,
        id: SessionId,
        result: &AvailabilityResult,
    ) -> Result<(), RepositoryError>;

    async fn progress(&self, id: SessionId) -> Result<Progress, RepositoryError>;

    async fn results(
        &self,
        id: SessionId,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<AvailabilityResult>, RepositoryError>;

    /// Forgets failed results so their jobs run again.
    async fn requeue_errors(&self, id: SessionId) -> Result<(), RepositoryError>;

    async fn statistics(&self) -> Result<Statistics, RepositoryError>;

    async fn set_state(&self, id: SessionId, state: SessionState) -> Result<(), RepositoryError>;
}
