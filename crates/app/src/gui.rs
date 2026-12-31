use std::{cell::RefCell, path::PathBuf, process::ExitCode, sync::Arc};

use async_trait::async_trait;
use handlescout_application::{SessionExporter, SettingsService};
use handlescout_domain::value_objects::SessionId;
use handlescout_infrastructure::{
    configuration::{ConfigStore, default_config_path, default_database_path},
    database::SqliteRepository,
    export::{ExportFormat, export},
};
use tokio::runtime::Runtime;

use crate::settings::{self, AppSettings};

struct FileExporter(Arc<SqliteRepository>);

#[async_trait]
impl SessionExporter for FileExporter {
    async fn export(&self, session: SessionId, path: PathBuf) -> Result<usize, String> {
        let format = match path.extension().and_then(|e| e.to_str()) {
            Some("csv") => ExportFormat::Csv,
            Some("json") => ExportFormat::Json,
            _ => return Err("the file name must end in .csv or .json".into()),
        };
        export(&*self.0, session, format, &path)
            .await
            .map_err(|e| e.to_string())
    }
}

pub fn run(
    config: &handlescout_infrastructure::configuration::AppConfig,
    runtime: &Runtime,
) -> anyhow::Result<ExitCode> {
    // Opened before the window exists, so nothing is blocked while it shows.
    let repository = runtime.block_on(SqliteRepository::open(&default_database_path()?))?;
    let repository = Arc::new(repository);
    let service = AppSettings::new(
        ConfigStore::new(default_config_path()?),
        config.clone(),
        settings::vault(),
    );
    let (preferences, applied) =
        runtime.block_on(async { (service.preferences().await, service.apply().await) });
    let applied = applied.map_err(anyhow::Error::msg)?;
    let initial_appearance = runtime.block_on(service.appearance());
    let service = Arc::new(service);
    let code = handlescout_ui::run(handlescout_ui::Services {
        engine: RefCell::new(applied.engine),
        repository: repository.clone(),
        runtime: runtime.handle().clone(),
        default_platforms: preferences.default_platforms,
        exporter: Arc::new(FileExporter(repository)),
        bulk_limits: RefCell::new(applied.bulk_limits),
        settings: service.clone(),
        appearance: service,
        initial_appearance,
    });
    Ok(ExitCode::from(code))
}
