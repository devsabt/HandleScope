use std::time::{Instant, SystemTime};

use handlescout_domain::{
    entities::{AvailabilityResult, CheckContext},
    enums::{DetectionMethod, Platform},
    errors::{ProviderError, RuleViolation},
    value_objects::{ProfileUrl, Username},
};

pub(super) struct Check<'a> {
    pub username: &'a Username,
    pub platform: Platform,
    started: Instant,
}

impl<'a> Check<'a> {
    pub fn start(platform: Platform, username: &'a Username) -> Self {
        Self {
            username,
            platform,
            started: Instant::now(),
        }
    }

    pub fn context(&self) -> CheckContext {
        CheckContext {
            username: self.username.clone(),
            platform: self.platform,
            checked_at: SystemTime::now(),
            duration: self.started.elapsed(),
        }
    }

    pub fn taken(&self, url: String) -> Result<AvailabilityResult, ProviderError> {
        Ok(AvailabilityResult::taken(self.context(), profile(url)?))
    }

    pub fn available(&self) -> AvailabilityResult {
        AvailabilityResult::likely_available(self.context())
    }

    pub fn unknown(
        &self,
        method: DetectionMethod,
        reason: &str,
        url: String,
    ) -> Result<AvailabilityResult, ProviderError> {
        Ok(AvailabilityResult::unknown(
            self.context(),
            method,
            reason,
            Some(profile(url)?),
        ))
    }
}

fn profile(url: String) -> Result<ProfileUrl, ProviderError> {
    ProfileUrl::parse(url).map_err(|e| ProviderError::UnexpectedResponse(e.to_string()))
}

/// Shared mechanics only. Each provider supplies its own limits.
pub(super) fn require(
    username: &Username,
    max: usize,
    allowed: impl Fn(char) -> bool,
    message: &str,
) -> Result<(), RuleViolation> {
    let name = username.as_str();
    if name.chars().count() <= max && name.chars().all(allowed) {
        Ok(())
    } else {
        Err(RuleViolation(message.to_owned()))
    }
}
