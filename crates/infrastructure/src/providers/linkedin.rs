use async_trait::async_trait;
use handlescout_domain::{
    entities::AvailabilityResult,
    enums::{DetectionMethod, Platform},
    errors::{ProviderError, RuleViolation},
    providers::PlatformProvider,
    value_objects::Username,
};

use super::common::{Check, require};

/// Makes no network request: it only builds a link for a manual check.
pub struct LinkedInProvider;

#[async_trait]
impl PlatformProvider for LinkedInProvider {
    fn platform(&self) -> Platform {
        Platform::LinkedIn
    }

    fn validate(&self, username: &Username) -> Result<(), RuleViolation> {
        let message = "LinkedIn custom URLs are 3 to 100 letters, digits or hyphens";
        require(username, 100, |c| c.is_alphanumeric() || c == '-', message)?;
        if username.as_str().chars().count() < 3 {
            return Err(RuleViolation(message.to_owned()));
        }
        Ok(())
    }

    async fn check_username(&self, name: &Username) -> Result<AvailabilityResult, ProviderError> {
        let check = Check::start(self.platform(), name);
        if let Err(violation) = self.validate(name) {
            return Ok(AvailabilityResult::invalid(check.context(), violation.0));
        }
        check.unknown(
            DetectionMethod::ManualOnly,
            "LinkedIn does not permit automated lookup; check by hand",
            format!("https://www.linkedin.com/in/{name}/"),
        )
    }
}
