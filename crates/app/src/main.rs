//! Composition root: the window by default, commands when arguments are given.

mod cli;
#[cfg(feature = "gui")]
mod gui;
mod logging;
mod settings;
mod wiring;

use std::process::ExitCode;

use handlescout_infrastructure::configuration::{ConfigStore, default_config_path};

fn main() -> anyhow::Result<ExitCode> {
    let config = ConfigStore::new(default_config_path()?).load()?;
    logging::init(&config.logging.filter)?;
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let runtime = tokio::runtime::Runtime::new()?;
    #[cfg(feature = "gui")]
    if arguments.is_empty() {
        return gui::run(&config, &runtime);
    }
    runtime.block_on(cli::run(&config, &arguments))?;
    Ok(ExitCode::SUCCESS)
}
