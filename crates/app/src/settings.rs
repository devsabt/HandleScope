//! Implements the settings port with the config file and the keychain.

use std::{collections::HashMap, sync::Arc};

use handlescout_application::{Credential, CredentialSource};
use handlescout_infrastructure::credentials::{Stored, SystemKeychain, Vault};

pub fn vault() -> Arc<Vault> {
    Arc::new(Vault::new(Box::new(SystemKeychain)))
}

fn names(credential: Credential) -> (&'static str, &'static str) {
    match credential {
        Credential::GitHubToken => ("github_token", "HANDLESCOUT_GITHUB_TOKEN"),
        Credential::XToken => ("x_token", "HANDLESCOUT_X_TOKEN"),
        Credential::YouTubeKey => ("youtube_key", "HANDLESCOUT_YOUTUBE_KEY"),
        Credential::InstagramToken => ("instagram_token", "HANDLESCOUT_INSTAGRAM_TOKEN"),
        Credential::InstagramAccountId => {
            ("instagram_account_id", "HANDLESCOUT_INSTAGRAM_ACCOUNT_ID")
        }
    }
}

/// An environment variable wins over the keychain.
fn read(vault: &Vault, credential: Credential) -> Option<(String, CredentialSource)> {
    let (key, variable) = names(credential);
    if let Some(value) = std::env::var(variable).ok().filter(|v| !v.is_empty()) {
        return Some((value, CredentialSource::Environment));
    }
    vault.get(key).map(|(value, stored)| {
        let source = match stored {
            Stored::Persisted => CredentialSource::Keychain,
            Stored::SessionOnly => CredentialSource::SessionOnly,
        };
        (value, source)
    })
}

pub type Lookup = HashMap<Credential, String>;

/// Every credential that is set. Keychain calls run on a blocking thread.
pub async fn lookup(vault: &Arc<Vault>) -> anyhow::Result<Lookup> {
    let vault = Arc::clone(vault);
    Ok(tokio::task::spawn_blocking(move || {
        Credential::ALL
            .into_iter()
            .filter_map(|c| read(&vault, c).map(|(value, _)| (c, value)))
            .collect()
    })
    .await?)
}

#[cfg(feature = "gui")]
pub use service::AppSettings;

#[cfg(feature = "gui")]
mod appearance;

#[cfg(feature = "gui")]
mod service {
    use std::sync::Arc;

    use async_trait::async_trait;
    use handlescout_application::{
        Applied, BulkLimits, Credential, CredentialSource, Preferences, SettingsService,
    };
    use handlescout_domain::enums::Platform;
    use handlescout_infrastructure::{
        configuration::{AppConfig, ConfigStore},
        credentials::Vault,
    };
    use tokio::sync::Mutex;

    use super::{lookup, names, read};
    use crate::wiring;

    pub struct AppSettings {
        pub(super) store: ConfigStore,
        pub(super) config: Mutex<AppConfig>,
        vault: Arc<Vault>,
    }

    impl AppSettings {
        pub fn new(store: ConfigStore, config: AppConfig, vault: Arc<Vault>) -> Self {
            Self {
                store,
                config: Mutex::new(config),
                vault,
            }
        }

        pub async fn apply(&self) -> Result<Applied, String> {
            let config = self.config.lock().await;
            let lookup = lookup(&self.vault).await.map_err(|e| e.to_string())?;
            let engine = wiring::engine(&config, &lookup).map_err(|e| e.to_string())?;
            let mut bulk_limits = BulkLimits::new();
            if lookup.contains_key(&Credential::XToken) {
                bulk_limits.insert(Platform::X, config.network.max_x_lookups_per_run);
            }
            Ok(Applied {
                engine,
                bulk_limits,
            })
        }
    }

    #[async_trait]
    impl SettingsService for AppSettings {
        async fn preferences(&self) -> Preferences {
            let config = self.config.lock().await;
            let network = &config.network;
            Preferences {
                default_platforms: config
                    .default_platforms
                    .iter()
                    .filter_map(|id| id.parse().ok())
                    .collect(),
                max_concurrency: network.max_concurrency,
                request_timeout_secs: network.request_timeout_secs,
                request_delay_ms: network.request_delay_ms,
                max_retries: network.max_retries,
                max_x_lookups_per_run: network.max_x_lookups_per_run,
            }
        }

        async fn save(&self, preferences: Preferences) -> Result<Applied, String> {
            {
                let mut config = self.config.lock().await;
                let mut changed = config.clone();
                changed.default_platforms = preferences
                    .default_platforms
                    .iter()
                    .map(|p| p.id().to_owned())
                    .collect();
                let network = &mut changed.network;
                network.max_concurrency = preferences.max_concurrency;
                network.request_timeout_secs = preferences.request_timeout_secs;
                network.request_delay_ms = preferences.request_delay_ms;
                network.max_retries = preferences.max_retries;
                network.max_x_lookups_per_run = preferences.max_x_lookups_per_run;
                self.store.save(&changed).map_err(|e| e.to_string())?;
                *config = changed;
            }
            self.apply().await
        }

        async fn set_credential(
            &self,
            credential: Credential,
            value: Option<String>,
        ) -> Result<Applied, String> {
            if credential == Credential::InstagramAccountId
                && value.as_ref().is_some_and(|v| v.parse::<u64>().is_err())
            {
                return Err("the Instagram account ID is a number".into());
            }
            let vault = Arc::clone(&self.vault);
            tokio::task::spawn_blocking(move || {
                let key = names(credential).0;
                match value {
                    Some(value) => {
                        vault.set(key, &value);
                        Ok(())
                    }
                    None => vault.delete(key),
                }
            })
            .await
            .map_err(|e| e.to_string())??;
            self.apply().await
        }

        async fn credential_sources(&self) -> Result<Vec<(Credential, CredentialSource)>, String> {
            let vault = Arc::clone(&self.vault);
            tokio::task::spawn_blocking(move || {
                Credential::ALL
                    .into_iter()
                    .map(|c| {
                        let source =
                            read(&vault, c).map_or(CredentialSource::NotSet, |(_, source)| source);
                        (c, source)
                    })
                    .collect()
            })
            .await
            .map_err(|e| e.to_string())
        }
    }
}
