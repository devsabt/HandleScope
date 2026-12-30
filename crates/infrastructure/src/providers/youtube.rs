use async_trait::async_trait;
use handlescout_domain::{
    entities::AvailabilityResult,
    enums::{DetectionMethod, Platform},
    errors::{ProviderError, RuleViolation},
    providers::PlatformProvider,
    value_objects::Username,
};

use super::common::{Check, require};
use crate::http::{HttpClient, Secret};

pub struct YouTubeProvider {
    http: HttpClient,
    base: String,
    key: Option<Secret>,
}

impl YouTubeProvider {
    pub const API: &str = "https://www.googleapis.com";

    pub fn new(http: HttpClient, base: impl Into<String>, key: Option<Secret>) -> Self {
        Self {
            http,
            base: base.into(),
            key,
        }
    }
}

#[async_trait]
impl PlatformProvider for YouTubeProvider {
    fn platform(&self) -> Platform {
        Platform::YouTube
    }

    fn validate(&self, username: &Username) -> Result<(), RuleViolation> {
        let message =
            "YouTube handles are 3 to 30 letters, digits, periods, underscores or hyphens";
        require(
            username,
            30,
            |c| c.is_alphanumeric() || "._-".contains(c),
            message,
        )?;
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
        let profile = format!("https://www.youtube.com/@{name}");
        let Some(key) = &self.key else {
            return check.unknown(
                DetectionMethod::ManualOnly,
                "no YouTube API key; check by hand",
                profile,
            );
        };
        // The key travels in a header so it never appears in a URL.
        let url = format!("{}/youtube/v3/channels", self.base);
        let response = self
            .http
            .get(
                &url,
                &[("part", "id"), ("forHandle", name.as_str())],
                &[("x-goog-api-key", key.expose())],
            )
            .await?;
        // Daily quota exhaustion arrives as a 403 with a reason in the body.
        if response.status == 403
            && String::from_utf8_lossy(&response.body).contains("quotaExceeded")
        {
            return Err(ProviderError::RateLimited {
                retry_after: Some(std::time::Duration::from_secs(3600)),
            });
        }
        response.check_common()?;
        if response.status != 200 {
            return Err(response.unexpected());
        }
        let body = response.json()?;
        if body["items"]
            .as_array()
            .is_some_and(|items| !items.is_empty())
        {
            check.taken(profile)
        } else if body["pageInfo"]["totalResults"].as_u64() == Some(0) {
            Ok(check.available())
        } else {
            check.unknown(DetectionMethod::OfficialApi, "unrecognized reply", profile)
        }
    }
}
