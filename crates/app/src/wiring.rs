//! Builds the engine. Tokens come from environment variables until the
//! settings screen can store them in the operating system's keychain.

use std::{sync::Arc, time::Duration};

use handlescout_application::{CheckEngine, EnginePolicy};
use handlescout_infrastructure::{
    configuration::AppConfig,
    http::{HttpClient, Secret},
    providers::*,
};

fn variable(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn secret(name: &str) -> Option<Secret> {
    variable(name).map(Secret::new)
}

pub fn engine(config: &AppConfig) -> anyhow::Result<CheckEngine> {
    let network = &config.network;
    let http = HttpClient::new(Duration::from_secs(network.request_timeout_secs))?;
    let instagram = variable("HANDLESCOUT_INSTAGRAM_ACCOUNT_ID")
        .map(|id| id.parse::<u64>())
        .transpose()?
        .zip(secret("HANDLESCOUT_INSTAGRAM_TOKEN"))
        .map(|(account_id, token)| InstagramCredentials { account_id, token });

    let providers: Vec<Arc<dyn handlescout_domain::providers::PlatformProvider>> = vec![
        Arc::new(GitHubProvider::new(
            http.clone(),
            GitHubProvider::API,
            secret("HANDLESCOUT_GITHUB_TOKEN"),
        )),
        Arc::new(XProvider::new(
            http.clone(),
            XProvider::API,
            secret("HANDLESCOUT_X_TOKEN"),
        )),
        Arc::new(InstagramProvider::new(
            http.clone(),
            InstagramProvider::API,
            instagram,
        )),
        Arc::new(LinkedInProvider),
        Arc::new(YouTubeProvider::new(
            http,
            YouTubeProvider::API,
            secret("HANDLESCOUT_YOUTUBE_KEY"),
        )),
    ];
    let policy = EnginePolicy {
        max_concurrency: network.max_concurrency,
        request_delay: Duration::from_millis(network.request_delay_ms),
        max_retries: network.max_retries,
        base_backoff: Duration::from_secs(1),
        max_retry_wait: Duration::from_secs(60),
    };
    Ok(CheckEngine::new(providers, policy))
}

/// Whether X lookups will actually be sent, and therefore billed.
pub fn x_is_billed() -> bool {
    variable("HANDLESCOUT_X_TOKEN").is_some()
}
