use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use directories::ProjectDirs;
use thiserror::Error;

use super::AppConfig;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("no home directory is available")]
    NoHomeDirectory,
    #[error("could not access {path}")]
    Io { path: PathBuf, source: io::Error },
    #[error("could not parse {path}")]
    Parse {
        path: PathBuf,
        source: Box<toml::de::Error>,
    },
    #[error("could not serialize the configuration")]
    Serialize(#[from] toml::ser::Error),
    #[error("invalid configuration: {0}")]
    Invalid(String),
}

/// The per-user configuration file for this operating system.
pub fn default_config_path() -> Result<PathBuf, ConfigError> {
    ProjectDirs::from("", "", "handlescout")
        .map(|dirs| dirs.config_dir().join("config.toml"))
        .ok_or(ConfigError::NoHomeDirectory)
}

/// Where the session database lives.
pub fn default_database_path() -> Result<PathBuf, ConfigError> {
    ProjectDirs::from("", "", "handlescout")
        .map(|dirs| dirs.data_dir().join("handlescout.db"))
        .ok_or(ConfigError::NoHomeDirectory)
}

pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// A missing file yields defaults. A broken file is an error and is left
    /// untouched, so the user's settings are never silently replaced.
    pub fn load(&self) -> Result<AppConfig, ConfigError> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(AppConfig::default()),
            Err(source) => return Err(self.io_error(source)),
        };
        let config: AppConfig = toml::from_str(&text).map_err(|e| ConfigError::Parse {
            path: self.path.clone(),
            source: Box::new(e),
        })?;
        config.validate().map_err(ConfigError::Invalid)?;
        Ok(config)
    }

    /// Writes to a temporary file first, then renames it over the old one.
    pub fn save(&self, config: &AppConfig) -> Result<(), ConfigError> {
        config.validate().map_err(ConfigError::Invalid)?;
        let text = toml::to_string_pretty(config)?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| self.io_error(e))?;
        }
        let temporary = self.path.with_extension("toml.tmp");
        fs::File::create(&temporary)
            .and_then(|mut file| {
                file.write_all(text.as_bytes())?;
                file.sync_all()
            })
            .and_then(|()| fs::rename(&temporary, &self.path))
            .map_err(|e| self.io_error(e))
    }

    fn io_error(&self, source: io::Error) -> ConfigError {
        ConfigError::Io {
            path: self.path.clone(),
            source,
        }
    }
}
