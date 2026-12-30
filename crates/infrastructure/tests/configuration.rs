// Test helpers may panic on setup failure.
#![allow(clippy::unwrap_used)]

use std::fs;

use handlescout_infrastructure::configuration::{AppConfig, ConfigError, ConfigStore, ThemeChoice};

fn store() -> (tempfile::TempDir, ConfigStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::new(dir.path().join("nested/config.toml"));
    (dir, store)
}

#[test]
fn missing_file_gives_defaults() {
    let (_dir, store) = store();
    assert_eq!(store.load().unwrap(), AppConfig::default());
}

#[test]
fn saved_settings_round_trip_and_overwrite() {
    let (_dir, store) = store();
    let mut config = AppConfig::default();
    store.save(&config).unwrap();
    config.theme = ThemeChoice::Dark;
    store.save(&config).unwrap();
    assert_eq!(store.load().unwrap(), config);
}

#[test]
fn partial_file_is_completed_with_defaults() {
    let (_dir, store) = store();
    store.save(&AppConfig::default()).unwrap();
    fs::write(store.path(), "theme = \"light\"").unwrap();
    let config = store.load().unwrap();
    assert_eq!(config.theme, ThemeChoice::Light);
    assert_eq!(config.network.max_concurrency, 4);
}

#[test]
fn bad_values_are_rejected() {
    let (_dir, store) = store();
    store.save(&AppConfig::default()).unwrap();
    for text in [
        "[network]\nmax_concurrency = 0",
        "[network]\nrequest_delay_ms = 0",
        "default_platforms = [\"myspace\"]",
    ] {
        fs::write(store.path(), text).unwrap();
        assert!(
            matches!(store.load(), Err(ConfigError::Invalid(_))),
            "{text}"
        );
    }
    fs::write(store.path(), "api_token = \"x\"").unwrap();
    assert!(matches!(store.load(), Err(ConfigError::Parse { .. })));
}
