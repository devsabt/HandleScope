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

pub struct GitHubProvider {
    http: HttpClient,
    base: String,
    token: Option<Secret>,
}

impl GitHubProvider {
    pub const API: &str = "https://api.github.com";

    pub fn new(http: HttpClient, base: impl Into<String>, token: Option<Secret>) -> Self {
        Self {
            http,
            base: base.into(),
            token,
        }
    }
}

#[async_trait]
impl PlatformProvider for GitHubProvider {
    fn platform(&self) -> Platform {
        Platform::GitHub
    }

    fn validate(&self, username: &Username) -> Result<(), RuleViolation> {
        let message = "GitHub allows up to 39 letters, digits and single inner hyphens";
        require(
            username,
            39,
            |c| c.is_ascii_alphanumeric() || c == '-',
            message,
        )?;
        let name = username.as_str();
        if name.starts_with('-') || name.ends_with('-') || name.contains("--") {
            return Err(RuleViolation(message.to_owned()));
        }
        Ok(())
    }

    async fn check_username(&self, name: &Username) -> Result<AvailabilityResult, ProviderError> {
        let check = Check::start(self.platform(), name);
        if let Err(violation) = self.validate(name) {
            return Ok(AvailabilityResult::invalid(check.context(), violation.0));
        }
        let auth = self
            .token
            .as_ref()
            .map(|t| format!("Bearer {}", t.expose()));
        let mut headers = vec![("accept", "application/vnd.github+json")];
        if let Some(auth) = &auth {
            headers.push(("authorization", auth));
        }
        let url = format!("{}/users/{name}", self.base);
        let response = self.http.get(&url, &[], &headers).await?;
        response.check_common()?;
        let profile = format!("https://github.com/{name}");
        match response.status {
            200 => match response.json()?["login"].as_str() {
                Some(login) if login.eq_ignore_ascii_case(name.as_str()) => check.taken(profile),
                _ => check.unknown(DetectionMethod::OfficialApi, "unrecognized reply", profile),
            },
            404 => Ok(check.available()),
            _ => Err(response.unexpected()),
        }
    }
}
