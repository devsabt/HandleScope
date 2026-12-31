//! Builds the engine from settings and credentials.

use std::{sync::Arc, time::Duration};

use handlescout_application::{CheckEngine, Credential, EnginePolicy};
use handlescout_infrastructure::{
    configuration::AppConfig,
    http::{HttpClient, Secret},
    providers::*,
};

use crate::settings::Lookup;

pub fn engine(config: &AppConfig, credentials: &Lookup) -> anyhow::Result<CheckEngine> {
    let secret = |c| credentials.get(&c).cloned().map(Secret::new);
    let network = &config.network;
    let http = HttpClient::new(Duration::from_secs(network.request_timeout_secs))?;
    let instagram = credentials
        .get(&Credential::InstagramAccountId)
        .and_then(|id| id.parse::<u64>().ok())
        .zip(secret(Credential::InstagramToken))
        .map(|(account_id, token)| InstagramCredentials { account_id, token });

    let providers: Vec<Arc<dyn handlescout_domain::providers::PlatformProvider>> = vec![
        Arc::new(GitHubProvider::new(
            http.clone(),
            GitHubProvider::API,
            secret(Credential::GitHubToken),
        )),
        Arc::new(XProvider::new(
            http.clone(),
            XProvider::API,
            secret(Credential::XToken),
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
            secret(Credential::YouTubeKey),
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
