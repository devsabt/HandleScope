//! Port for writing a session's results to a file.

use std::path::PathBuf;

use async_trait::async_trait;
use handlescout_domain::value_objects::SessionId;

#[async_trait]
pub trait SessionExporter: Send + Sync {
    /// The file extension chooses the format. Returns the number written.
    async fn export(&self, session: SessionId, path: PathBuf) -> Result<usize, String>;
}
