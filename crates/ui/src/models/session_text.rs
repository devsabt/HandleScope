//! One line describing a saved session.

use handlescout_domain::entities::{Progress, SessionKind, SessionState};

/// `active` means this window is running it now. A session stored as running
/// that nobody is running was cut off, for example by closing the app.
pub fn session_summary(
    kind: SessionKind,
    state: SessionState,
    active: bool,
    progress: Progress,
) -> String {
    let kind = match kind {
        SessionKind::Single => "Single",
        SessionKind::Bulk => "Bulk",
    };
    let state = match state {
        _ if active => "Running",
        SessionState::Running | SessionState::Paused | SessionState::Interrupted => "Interrupted",
        SessionState::Pending => "Not started",
        SessionState::Cancelled => "Cancelled",
        SessionState::Completed => "Completed",
    };
    format!(
        "{kind} · {state} · {} of {} checks · {} likely available · {} failed",
        progress.completed(),
        progress.total,
        progress.available,
        progress.failed
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_abandoned_run_reads_as_interrupted() {
        let text = |active| {
            session_summary(
                SessionKind::Bulk,
                SessionState::Running,
                active,
                Progress::new(2),
            )
        };
        assert!(text(false).contains("Interrupted"));
        assert!(text(true).contains("Running"));
    }
}
