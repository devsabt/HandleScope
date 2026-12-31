use handlescout_domain::enums::Platform;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppConfig {
    /// Platform identifiers selected by default.
    pub default_platforms: Vec<String>,
    /// A theme identifier such as "system", "light" or "dark".
    pub theme: String,
    pub appearance: AppearanceConfig,
    pub network: NetworkConfig,
    pub logging: LoggingConfig,
}

/// Raw values; the theme crate validates them when they are used.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppearanceConfig {
    pub font_family: Option<String>,
    pub font_size: Option<u8>,
    pub density: Option<String>,
    pub radius: Option<u8>,
    /// Colour overrides by role, as `#rrggbb`.
    pub colors: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NetworkConfig {
    pub max_concurrency: usize,
    pub request_timeout_secs: u64,
    /// Minimum gap between requests to the same platform.
    pub request_delay_ms: u64,
    pub max_retries: u32,
    /// X bills per lookup, so bulk runs stop after this many.
    pub max_x_lookups_per_run: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LoggingConfig {
    pub filter: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            default_platforms: Platform::ALL.iter().map(|p| p.id().to_owned()).collect(),
            theme: "system".to_owned(),
            appearance: AppearanceConfig::default(),
            network: NetworkConfig::default(),
            logging: LoggingConfig::default(),
        }
    }
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            max_concurrency: 4,
            request_timeout_secs: 15,
            request_delay_ms: 1000,
            max_retries: 3,
            max_x_lookups_per_run: 100,
        }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            filter: "info".to_owned(),
        }
    }
}

impl AppConfig {
    /// Rejects values that would break the engine or flood a platform.
    pub fn validate(&self) -> Result<(), String> {
        let network = &self.network;
        if !(1..=16).contains(&network.max_concurrency) {
            return Err("network.max_concurrency must be 1 to 16".into());
        }
        if !(1..=120).contains(&network.request_timeout_secs) {
            return Err("network.request_timeout_secs must be 1 to 120".into());
        }
        if !(200..=60_000).contains(&network.request_delay_ms) {
            return Err("network.request_delay_ms must be 200 to 60000".into());
        }
        if network.max_retries > 10 {
            return Err("network.max_retries must be at most 10".into());
        }
        for id in &self.default_platforms {
            id.parse::<Platform>().map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}
