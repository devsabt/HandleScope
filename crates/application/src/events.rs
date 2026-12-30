use handlescout_domain::{
    entities::{AvailabilityResult, Progress},
    enums::Platform,
    value_objects::{SessionId, Username},
};

#[derive(Debug, Clone)]
pub enum CheckerEvent {
    CheckStarted {
        session: SessionId,
        username: Username,
        platform: Platform,
    },
    CheckCompleted {
        session: SessionId,
        result: AvailabilityResult,
    },
    ProgressUpdated {
        session: SessionId,
        progress: Progress,
    },
    ProcessPaused {
        session: SessionId,
    },
    ProcessResumed {
        session: SessionId,
    },
    /// Its remaining jobs stay pending for a later resume.
    PlatformSuspended {
        session: SessionId,
        platform: Platform,
        reason: String,
    },
    /// The run ended with jobs still pending.
    ProcessInterrupted {
        session: SessionId,
    },
    ProcessFailed {
        session: SessionId,
        reason: String,
    },
    ProcessCancelled {
        session: SessionId,
    },
    ProcessCompleted {
        session: SessionId,
    },
}
