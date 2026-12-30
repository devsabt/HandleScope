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

pub struct XProvider {
    http: HttpClient,
    base: String,
    token: Option<Secret>,
}

impl XProvider {
    pub const API: &str = "https://api.x.com";

    pub fn new(http: HttpClient, base: impl Into<String>, token: Option<Secret>) -> Self {
        Self {
            http,
            base: base.into(),
            token,
        }
    }
}

#[async_trait]
impl PlatformProvider for XProvider {
    fn platform(&self) -> Platform {
        Platform::X
    }

    fn validate(&self, username: &Username) -> Result<(), RuleViolation> {
        require(
            username,
            15,
            |c| c.is_ascii_alphanumeric() || c == '_',
            "X allows up to 15 letters, digits and underscores",
        )
    }

    async fn check_username(&self, name: &Username) -> Result<AvailabilityResult, ProviderError> {
        let check = Check::start(self.platform(), name);
        if let Err(violation) = self.validate(name) {
            return Ok(AvailabilityResult::invalid(check.context(), violation.0));
        }
        let profile = format!("https://x.com/{name}");
        let api = DetectionMethod::OfficialApi;
        let Some(token) = &self.token else {
            return check.unknown(
                DetectionMethod::ManualOnly,
                "no X API token; check by hand",
                profile,
            );
        };
        let auth = format!("Bearer {}", token.expose());
        let url = format!("{}/2/users/by/username/{name}", self.base);
        let response = self
            .http
            .get(&url, &[], &[("authorization", &auth)])
            .await?;
        response.check_common()?;
        match response.status {
            200 => {}
            // X documents 404 for suspended accounts too.
            404 => return check.unknown(api, "missing or suspended", profile),
            _ => return Err(response.unexpected()),
        }
        let body = response.json()?;
        if body["data"]["username"]
            .as_str()
            .is_some_and(|u| u.eq_ignore_ascii_case(name.as_str()))
        {
            return check.taken(profile);
        }
        let error = &body["errors"][0];
        let not_found = error["type"]
            .as_str()
            .is_some_and(|t| t.ends_with("/resource-not-found"));
        let suspended = error["detail"]
            .as_str()
            .is_some_and(|d| d.to_lowercase().contains("suspend"));
        // Names under four characters cannot be newly registered.
        if not_found && !suspended && name.as_str().len() >= 4 {
            Ok(check.available())
        } else {
            check.unknown(api, "X did not confirm the name is free", profile)
        }
    }
}
