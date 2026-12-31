//! Port for reading and changing user settings.

use async_trait::async_trait;
use handlescout_domain::enums::Platform;

use crate::{BulkLimits, CheckEngine};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    pub default_platforms: Vec<Platform>,
    pub max_concurrency: usize,
    pub request_timeout_secs: u64,
    pub request_delay_ms: u64,
    pub max_retries: u32,
    pub max_x_lookups_per_run: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Credential {
    GitHubToken,
    XToken,
    YouTubeKey,
    InstagramToken,
    InstagramAccountId,
}

impl Credential {
    pub const ALL: [Self; 5] = [
        Self::GitHubToken,
        Self::XToken,
        Self::YouTubeKey,
        Self::InstagramToken,
        Self::InstagramAccountId,
    ];
}

/// Where a credential currently comes from. Its value is never read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialSource {
    NotSet,
    Environment,
    Keychain,
    /// No keychain was available, so it is forgotten on exit.
    SessionOnly,
}

/// What the application must use after a change.
pub struct Applied {
    pub engine: CheckEngine,
    pub bulk_limits: BulkLimits,
}

#[async_trait]
pub trait SettingsService: Send + Sync {
    async fn preferences(&self) -> Preferences;

    async fn save(&self, preferences: Preferences) -> Result<Applied, String>;

    /// `None` removes the stored credential.
    async fn set_credential(
        &self,
        credential: Credential,
        value: Option<String>,
    ) -> Result<Applied, String>;

    async fn credential_sources(&self) -> Result<Vec<(Credential, CredentialSource)>, String>;
}
