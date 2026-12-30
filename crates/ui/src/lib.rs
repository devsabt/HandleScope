//! GTK 4 presentation layer. Knows nothing about HTTP or SQL.

mod application;
mod components;
mod controllers;
mod models;
mod views;
mod window;

use std::sync::Arc;

use handlescout_application::{BulkLimits, CheckEngine, SessionExporter};
use handlescout_domain::{enums::Platform, repositories::SessionRepository};

pub use application::run;

/// Everything the interface needs, injected by the composition root.
pub struct Services {
    pub engine: CheckEngine,
    pub repository: Arc<dyn SessionRepository>,
    /// Where network and database work runs, off the GTK thread.
    pub runtime: tokio::runtime::Handle,
    pub default_platforms: Vec<Platform>,
    pub exporter: Arc<dyn SessionExporter>,
    /// Caps for platforms that bill per lookup.
    pub bulk_limits: BulkLimits,
}
