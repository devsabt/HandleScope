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

/// The user's own professional account, which performs the lookup.
pub struct InstagramCredentials {
    pub account_id: u64,
    pub token: Secret,
}

pub struct InstagramProvider {
    http: HttpClient,
    base: String,
    credentials: Option<InstagramCredentials>,
}

impl InstagramProvider {
    pub const API: &str = "https://graph.facebook.com/v26.0";

    pub fn new(
        http: HttpClient,
        base: impl Into<String>,
        credentials: Option<InstagramCredentials>,
    ) -> Self {
        Self {
            http,
            base: base.into(),
            credentials,
        }
    }
}

#[async_trait]
impl PlatformProvider for InstagramProvider {
    fn platform(&self) -> Platform {
        Platform::Instagram
    }

    fn validate(&self, username: &Username) -> Result<(), RuleViolation> {
        require(
            username,
            30,
            |c| c.is_ascii_alphanumeric() || c == '_' || c == '.',
            "Instagram allows up to 30 letters, digits, periods and underscores",
        )
    }

    async fn check_username(&self, name: &Username) -> Result<AvailabilityResult, ProviderError> {
        let check = Check::start(self.platform(), name);
        if let Err(violation) = self.validate(name) {
            return Ok(AvailabilityResult::invalid(check.context(), violation.0));
        }
        let profile = format!("https://www.instagram.com/{name}/");
        let Some(credentials) = &self.credentials else {
            return check.unknown(
                DetectionMethod::ManualOnly,
                "no Instagram credentials; check by hand",
                profile,
            );
        };
        let url = format!("{}/{}", self.base, credentials.account_id);
        let fields = format!("business_discovery.username({name}){{username}}");
        let auth = format!("Bearer {}", credentials.token.expose());
        let response = self
            .http
            .get(&url, &[("fields", &fields)], &[("authorization", &auth)])
            .await?;
        response.check_common()?;
        let found = response.status == 200
            && response.json()?["business_discovery"]["username"]
                .as_str()
                .is_some_and(|u| u.eq_ignore_ascii_case(name.as_str()));
        if found {
            return check.taken(profile);
        }
        match response.status {
            // Personal accounts are invisible to this API, so a miss proves nothing.
            200 | 400 => check.unknown(
                DetectionMethod::OfficialApi,
                "not visible to Instagram's business lookup",
                profile,
            ),
            _ => Err(response.unexpected()),
        }
    }
}
