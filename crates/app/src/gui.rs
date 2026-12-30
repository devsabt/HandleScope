use std::{path::PathBuf, process::ExitCode, sync::Arc};

use async_trait::async_trait;
use handlescout_application::{BulkLimits, SessionExporter};
use handlescout_domain::{enums::Platform, value_objects::SessionId};
use handlescout_infrastructure::{
    configuration::{AppConfig, default_database_path},
    database::SqliteRepository,
    export::{ExportFormat, export},
};
use tokio::runtime::Runtime;

use crate::wiring;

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

pub fn run(config: &AppConfig, runtime: &Runtime) -> anyhow::Result<ExitCode> {
    // Opened before the window exists, so nothing is blocked while it shows.
    let repository = runtime.block_on(SqliteRepository::open(&default_database_path()?))?;
    let default_platforms = config
        .default_platforms
        .iter()
        .map(|id| id.parse::<Platform>())
        .collect::<Result<_, _>>()?;
    let repository = Arc::new(repository);
    let mut bulk_limits = BulkLimits::new();
    if wiring::x_is_billed() {
        bulk_limits.insert(Platform::X, config.network.max_x_lookups_per_run);
    }
    let code = handlescout_ui::run(handlescout_ui::Services {
        engine: wiring::engine(config)?,
        repository: repository.clone(),
        exporter: Arc::new(FileExporter(repository)),
        bulk_limits,
        runtime: runtime.handle().clone(),
        default_platforms,
    });
    Ok(ExitCode::from(code))
}
