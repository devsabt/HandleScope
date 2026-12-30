//! User settings stored as TOML. API credentials never belong here.

mod model;
mod store;

pub use model::{AppConfig, LoggingConfig, NetworkConfig, ThemeChoice};
pub use store::{ConfigError, ConfigStore, default_config_path, default_database_path};
