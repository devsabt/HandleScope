//! CSV and JSON export of one session, read in pages.

use std::{
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};

use handlescout_domain::{
    entities::AvailabilityResult, errors::RepositoryError, repositories::SessionRepository,
    value_objects::SessionId,
};
use serde_json::{Value, json};
use thiserror::Error;

const PAGE: usize = 500;
const COLUMNS: [&str; 10] = [
    "username",
    "platform",
    "status",
    "confidence",
    "method",
    "profile_url",
    "detail",
    "checked_at_ms",
    "duration_ms",
    "disclaimer",
];

#[derive(Debug, Clone, Copy)]
pub enum ExportFormat {
    Csv,
    Json,
}

#[derive(Debug, Error)]
pub enum ExportError {
    #[error(transparent)]
    Repository(#[from] RepositoryError),
    #[error("could not write the export: {0}")]
    Io(#[from] std::io::Error),
    #[error("could not write CSV: {0}")]
    Csv(#[from] csv::Error),
}

fn record(result: &AvailabilityResult) -> [String; 10] {
    use crate::database::names;
    let context = result.context();
    let (status, confidence, method) = names(result);
    let disclaimer = if status == "available" {
        "not a guarantee of registration"
    } else {
        ""
    };
    [
        context.username.as_str().to_owned(),
        context.platform.id().to_owned(),
        status.to_owned(),
        confidence.to_owned(),
        method.to_owned(),
        result.profile_url().map_or("", |u| u.as_str()).to_owned(),
        result.detail().unwrap_or_default().to_owned(),
        crate::database::unix_millis(context.checked_at).to_string(),
        context.duration.as_millis().to_string(),
        disclaimer.to_owned(),
    ]
}

/// Stops spreadsheets from running a cell as a formula.
fn defuse(cell: String) -> String {
    if cell.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{cell}")
    } else {
        cell
    }
}

/// Writes to a temporary file, then renames it, so a failure leaves no
/// half-written export behind.
pub async fn export(
    repository: &dyn SessionRepository,
    session: SessionId,
    format: ExportFormat,
    path: &Path,
) -> Result<usize, ExportError> {
    repository.session(session).await?;
    let temporary = path.with_extension("tmp");
    let mut out = BufWriter::new(File::create(&temporary)?);
    let mut count = 0;
    match format {
        ExportFormat::Csv => {
            let mut writer = csv::Writer::from_writer(&mut out);
            writer.write_record(COLUMNS)?;
            loop {
                let page = repository.results(session, count, PAGE).await?;
                for result in &page {
                    writer.write_record(record(result).map(defuse))?;
                }
                count += page.len();
                if page.len() < PAGE {
                    break;
                }
            }
            writer.flush()?;
        }
        ExportFormat::Json => {
            out.write_all(b"[")?;
            loop {
                let page = repository.results(session, count, PAGE).await?;
                for (index, result) in page.iter().enumerate() {
                    let object: serde_json::Map<String, Value> = COLUMNS
                        .iter()
                        .zip(record(result))
                        .map(|(key, value)| ((*key).to_owned(), json!(value)))
                        .collect();
                    if count + index > 0 {
                        out.write_all(b",")?;
                    }
                    out.write_all(b"\n")?;
                    serde_json::to_writer(&mut out, &object).map_err(std::io::Error::from)?;
                }
                count += page.len();
                if page.len() < PAGE {
                    break;
                }
            }
            out.write_all(b"\n]\n")?;
        }
    }
    out.into_inner()
        .map_err(std::io::IntoInnerError::into_error)?
        .sync_all()?;
    std::fs::rename(&temporary, path)?;
    Ok(count)
}
