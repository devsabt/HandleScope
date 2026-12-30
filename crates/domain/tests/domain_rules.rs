use std::time::{Duration, SystemTime};

use handlescout_domain::{
    entities::*,
    enums::*,
    errors::{ProviderError, UsernameError},
    value_objects::{ProfileUrl, Username},
};

#[test]
fn username_is_normalized() {
    let name = Username::parse("\u{feff}  @DevSabt \r\n").unwrap();
    assert_eq!(name.as_str(), "DevSabt");
    assert_eq!(name.dedup_key(), "devsabt");
}

#[test]
fn unsafe_usernames_are_rejected() {
    for raw in ["", "  @ ", ".."] {
        assert_eq!(Username::parse(raw), Err(UsernameError::Empty), "{raw:?}");
    }
    for raw in ["a b", "a/b", "a?x=1", "a#b", "%2e", "@@a"] {
        assert!(Username::parse(raw).is_err(), "{raw:?}");
    }
    assert!(Username::parse(&"a".repeat(101)).is_err());
}

#[test]
fn profile_urls_must_be_https() {
    assert!(ProfileUrl::parse("https://github.com/a").is_ok());
    for bad in [
        "http://a.com",
        "file:///etc",
        "https://",
        "https:///a",
        "https://a b",
    ] {
        assert!(ProfileUrl::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn inconclusive_results_are_never_available() {
    let context = CheckContext {
        username: Username::parse("devsabt").unwrap(),
        platform: Platform::LinkedIn,
        checked_at: SystemTime::UNIX_EPOCH,
        duration: Duration::ZERO,
    };
    let unknown = AvailabilityResult::unknown(
        context.clone(),
        DetectionMethod::ManualOnly,
        "manual check",
        None,
    );
    assert_eq!(unknown.status(), AvailabilityStatus::Unknown);
    assert_eq!(unknown.confidence(), Confidence::None);
    let free = AvailabilityResult::likely_available(context);
    assert_eq!(free.confidence(), Confidence::Probable);
}

#[test]
fn progress_adds_up() {
    let mut progress = Progress::new(3);
    progress.record(AvailabilityStatus::Taken);
    progress.record(AvailabilityStatus::Invalid);
    assert_eq!((progress.completed(), progress.remaining()), (2, 1));
}

#[test]
fn session_lifecycle_is_enforced() {
    let mut session = CheckSession::new(SessionKind::Bulk, SystemTime::now());
    assert!(session.transition(SessionState::Completed).is_err());
    assert_eq!(session.state(), SessionState::Pending);
    for next in [
        SessionState::Running,
        SessionState::Paused,
        SessionState::Running,
        SessionState::Completed,
    ] {
        session.transition(next).unwrap();
    }
    // A finished session reopens only to retry its failed checks.
    assert!(session.transition(SessionState::Paused).is_err());
}

#[test]
fn only_temporary_errors_are_retried() {
    assert!(ProviderError::Server(503).is_retryable());
    assert!(ProviderError::RateLimited { retry_after: None }.is_retryable());
    assert!(!ProviderError::Unauthorized.is_retryable());
    assert!(!ProviderError::Forbidden.is_retryable());
}

#[test]
fn platform_ids_round_trip() {
    for platform in Platform::ALL {
        assert_eq!(platform.id().parse::<Platform>().unwrap(), platform);
    }
}
