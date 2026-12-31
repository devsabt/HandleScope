//! GTK 4 presentation layer. Knows nothing about HTTP or SQL.

mod application;
mod components;
mod controllers;
mod models;
mod theme_runtime;
mod views;
mod window;

use std::sync::Arc;

use std::cell::RefCell;

use handlescout_application::{BulkLimits, CheckEngine, SessionExporter, SettingsService};
use handlescout_domain::{enums::Platform, repositories::SessionRepository};

pub use application::run;

/// Keeps the person's look between runs.
#[async_trait::async_trait]
pub trait AppearanceStore: Send + Sync {
    async fn save_appearance(&self, appearance: Appearance) -> Result<(), String>;
}

pub use handlescout_theme::Appearance;

/// Everything the interface needs, injected by the composition root.
pub struct Services {
    /// Replaced when settings change; running checks keep the old one.
    pub engine: RefCell<CheckEngine>,
    pub repository: Arc<dyn SessionRepository>,
    /// Where network and database work runs, off the GTK thread.
    pub runtime: tokio::runtime::Handle,
    pub default_platforms: Vec<Platform>,
    pub exporter: Arc<dyn SessionExporter>,
    /// Caps for platforms that bill per lookup.
    pub bulk_limits: RefCell<BulkLimits>,
    pub settings: Arc<dyn SettingsService>,
    pub appearance: Arc<dyn AppearanceStore>,
    pub initial_appearance: Appearance,
}
