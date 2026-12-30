//! Stable text forms for stored enums. Never rename existing values.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use handlescout_domain::{
    entities::{SessionKind, SessionState},
    enums::{AvailabilityStatus, Confidence, DetectionMethod},
    errors::RepositoryError,
};

macro_rules! codec {
    ($write:ident, $read:ident, $type:ident, $($variant:ident => $text:literal),+) => {
        pub(crate) fn $write(value: $type) -> &'static str {
            match value { $($type::$variant => $text),+ }
        }
        pub(crate) fn $read(text: &str) -> Result<$type, RepositoryError> {
            match text {
                $($text => Ok($type::$variant),)+
                _ => Err(corrupt(text)),
            }
        }
    };
}

pub(crate) fn corrupt(what: &str) -> RepositoryError {
    RepositoryError::Storage(format!("unreadable stored value: {what}"))
}

codec!(status, read_status, AvailabilityStatus,
    Available => "available", Taken => "taken", Unknown => "unknown",
    Invalid => "invalid", Error => "error");
codec!(confidence, read_confidence, Confidence,
    Confirmed => "confirmed", Probable => "probable", None => "none");
codec!(method, read_method, DetectionMethod,
    OfficialApi => "official_api", LocalRule => "local_rule", ManualOnly => "manual_only");
codec!(kind, read_kind, SessionKind, Single => "single", Bulk => "bulk");
codec!(state, read_state, SessionState,
    Pending => "pending", Running => "running", Paused => "paused",
    Cancelled => "cancelled", Completed => "completed", Interrupted => "interrupted");

pub(crate) fn millis(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

pub(crate) fn time(millis: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(u64::try_from(millis).unwrap_or(0))
}
