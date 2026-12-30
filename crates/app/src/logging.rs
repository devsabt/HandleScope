use anyhow::Context;
use tracing_subscriber::EnvFilter;

/// `RUST_LOG`, when set, overrides the configured filter.
pub fn init(configured_filter: &str) -> anyhow::Result<()> {
    let filter = match std::env::var("RUST_LOG") {
        Ok(value) => EnvFilter::try_new(value).context("invalid RUST_LOG")?,
        Err(_) => EnvFilter::try_new(configured_filter).context("invalid logging.filter")?,
    };
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .try_init()
        .map_err(|e| anyhow::anyhow!(e))
        .context("could not start logging")
}
