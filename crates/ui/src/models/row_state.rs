//! What one platform row shows. Free of GTK so it can be tested.

use handlescout_domain::{
    entities::AvailabilityResult,
    enums::{AvailabilityStatus as Status, DetectionMethod, Platform},
};

#[derive(Debug, Clone)]
pub enum RowState {
    Idle,
    Waiting,
    Checking,
    Done(Box<AvailabilityResult>),
    Suspended(String),
    Cancelled,
}

impl RowState {
    pub const CLASSES: [&'static str; 6] =
        ["neutral", "busy", "available", "taken", "unknown", "failed"];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Idle => "Not checked",
            Self::Waiting => "Waiting",
            Self::Checking => "Checking…",
            Self::Suspended(_) => "Suspended",
            Self::Cancelled => "Cancelled",
            Self::Done(result) => match result.status() {
                Status::Available => "Likely available",
                Status::Taken => "Taken",
                Status::Unknown => "Unknown",
                Status::Invalid => "Invalid",
                Status::Error => "Error",
            },
        }
    }

    pub fn css_class(&self) -> &'static str {
        match self {
            Self::Idle | Self::Cancelled => "neutral",
            Self::Waiting | Self::Checking => "busy",
            Self::Suspended(_) => "failed",
            Self::Done(result) => match result.status() {
                Status::Available => "available",
                Status::Taken => "taken",
                Status::Unknown => "unknown",
                Status::Invalid | Status::Error => "failed",
            },
        }
    }

    pub fn url(&self) -> Option<&str> {
        match self {
            Self::Done(result) => result.profile_url().map(|u| u.as_str()),
            _ => None,
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Self::Suspended(reason) => reason.clone(),
            Self::Done(result) => result
                .detail()
                .or(self.url())
                .unwrap_or("No account found")
                .to_owned(),
            _ => String::new(),
        }
    }

    pub fn is_finished(&self) -> bool {
        matches!(self, Self::Done(_) | Self::Suspended(_))
    }

    /// Worth asking again: failures, and inconclusive automated lookups.
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Suspended(_) | Self::Cancelled => true,
            Self::Done(result) => {
                result.status() == Status::Error
                    || (result.status() == Status::Unknown
                        && result.method() == DetectionMethod::OfficialApi)
            }
            _ => false,
        }
    }

    pub fn summary(&self, platform: Platform) -> String {
        let username = match self {
            Self::Done(result) => result.context().username.as_str(),
            _ => "",
        };
        format!(
            "{username}\t{platform}\t{}\t{}",
            self.label(),
            self.detail()
        )
        .trim()
        .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use handlescout_domain::{entities::CheckContext, value_objects::Username};

    use super::*;

    fn context() -> CheckContext {
        CheckContext {
            username: Username::parse("devsabt").unwrap(),
            platform: Platform::LinkedIn,
            checked_at: SystemTime::now(),
            duration: Duration::ZERO,
        }
    }

    #[test]
    fn manual_checks_are_neither_available_nor_retryable() {
        let manual = AvailabilityResult::unknown(
            context(),
            DetectionMethod::ManualOnly,
            "check by hand",
            None,
        );
        let state = RowState::Done(Box::new(manual));
        assert_eq!(state.label(), "Unknown");
        assert!(!state.is_retryable());
    }

    #[test]
    fn failures_can_be_retried() {
        let failed = AvailabilityResult::error(context(), "timeout");
        assert!(RowState::Done(Box::new(failed)).is_retryable());
        assert!(RowState::Suspended("rate limited".into()).is_retryable());
    }
}
