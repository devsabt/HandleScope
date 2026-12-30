use std::time::Duration;

use handlescout_domain::{
    entities::{AvailabilityResult, CheckContext, CheckJob, CheckSession},
    enums::Platform,
    errors::RepositoryError,
    value_objects::{ProfileUrl, SessionId, Username},
};
use sqlx::{Decode, Row, Sqlite, Type, sqlite::SqliteRow};

use super::{codec, storage};

fn get<'r, T>(row: &'r SqliteRow, column: &str) -> Result<T, RepositoryError>
where
    T: Decode<'r, Sqlite> + Type<Sqlite>,
{
    row.try_get(column).map_err(storage)
}

pub(super) fn session(row: &SqliteRow) -> Result<CheckSession, RepositoryError> {
    let id: &str = get(row, "id")?;
    let id = uuid::Uuid::parse_str(id).map_err(storage)?;
    Ok(CheckSession::restore(
        SessionId::from_uuid(id),
        codec::read_kind(get(row, "kind")?)?,
        codec::read_state(get(row, "state")?)?,
        codec::time(get(row, "created_at")?),
    ))
}

pub(super) fn job(row: &SqliteRow) -> Result<CheckJob, RepositoryError> {
    Ok(CheckJob {
        username: Username::parse(get(row, "username")?).map_err(storage)?,
        platform: get::<&str>(row, "platform")?
            .parse::<Platform>()
            .map_err(storage)?,
    })
}

pub(super) fn result(row: &SqliteRow) -> Result<AvailabilityResult, RepositoryError> {
    let job = job(row)?;
    let duration: i64 = get(row, "duration_ms")?;
    let context = CheckContext {
        username: job.username,
        platform: job.platform,
        checked_at: codec::time(get(row, "checked_at")?),
        duration: Duration::from_millis(u64::try_from(duration).unwrap_or(0)),
    };
    let url = get::<Option<String>>(row, "profile_url")?
        .map(ProfileUrl::parse)
        .transpose()
        .map_err(storage)?;
    AvailabilityResult::restore(
        context,
        codec::read_status(get(row, "status")?)?,
        codec::read_confidence(get(row, "confidence")?)?,
        codec::read_method(get(row, "method")?)?,
        url,
        get(row, "detail")?,
    )
    .ok_or_else(|| codec::corrupt("status and confidence disagree"))
}
