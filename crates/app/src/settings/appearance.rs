//! Translates between the configuration file and theme choices.

use async_trait::async_trait;
use handlescout_theme::{Appearance, Color, ColorRole, Density};
use handlescout_ui::AppearanceStore;

use super::service::AppSettings;

impl AppSettings {
    /// Unreadable values are ignored in favour of the theme's own.
    pub async fn appearance(&self) -> Appearance {
        let config = self.config.lock().await;
        let stored = &config.appearance;
        Appearance {
            preset: config.theme.clone(),
            colors: ColorRole::ALL
                .into_iter()
                .filter_map(|role| {
                    let text = stored.colors.get(role.id())?;
                    Some((role, Color::parse(text)?))
                })
                .collect(),
            font_family: stored.font_family.clone(),
            font_size: stored.font_size,
            density: Density::ALL
                .into_iter()
                .find(|d| stored.density.as_deref() == Some(d.id()))
                .unwrap_or_default(),
            radius: stored.radius,
        }
    }
}

#[async_trait]
impl AppearanceStore for AppSettings {
    async fn save_appearance(&self, appearance: Appearance) -> Result<(), String> {
        let mut config = self.config.lock().await;
        let mut changed = config.clone();
        changed.theme = appearance.preset;
        let stored = &mut changed.appearance;
        stored.colors = appearance
            .colors
            .iter()
            .map(|(role, color)| (role.id().to_owned(), color.to_string()))
            .collect();
        stored.font_family = appearance.font_family;
        stored.font_size = appearance.font_size;
        stored.density = Some(appearance.density.id().to_owned());
        stored.radius = appearance.radius;
        self.store.save(&changed).map_err(|e| e.to_string())?;
        *config = changed;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use handlescout_application::SettingsService;
    use handlescout_infrastructure::{
        configuration::{AppConfig, ConfigStore},
        credentials::{Keychain, Vault},
    };

    use super::*;

    struct NoKeychain;

    impl Keychain for NoKeychain {
        fn get(&self, _: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn set(&self, _: &str, _: &str) -> Result<(), String> {
            Err("none".into())
        }
        fn delete(&self, _: &str) -> Result<(), String> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn saving_network_settings_keeps_the_appearance() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let vault = Arc::new(Vault::new(Box::new(NoKeychain)));
        let service = AppSettings::new(ConfigStore::new(&path), AppConfig::default(), vault);
        let chosen = Appearance {
            preset: "paper".into(),
            colors: [(ColorRole::Accent, Color::hex(0x12_3456))].into(),
            density: Density::Compact,
            radius: Some(2),
            ..Appearance::default()
        };
        service.save_appearance(chosen.clone()).await.unwrap();
        let mut preferences = service.preferences().await;
        preferences.max_retries = 1;
        service.save(preferences).await.unwrap();

        assert_eq!(service.appearance().await, chosen);
        let stored = ConfigStore::new(&path).load().unwrap();
        assert_eq!(
            (stored.theme.as_str(), stored.network.max_retries),
            ("paper", 1)
        );
    }
}
