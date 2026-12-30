use async_trait::async_trait;

use crate::{
    entities::AvailabilityResult,
    enums::Platform,
    errors::{ProviderError, RuleViolation},
    value_objects::Username,
};

#[async_trait]
pub trait PlatformProvider: Send + Sync {
    fn platform(&self) -> Platform;

    /// Offline check of the platform's naming rules.
    fn validate(&self, username: &Username) -> Result<(), RuleViolation>;

    async fn check_username(
        &self,
        username: &Username,
    ) -> Result<AvailabilityResult, ProviderError>;
}
