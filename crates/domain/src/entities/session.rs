use std::time::SystemTime;

use crate::{
    enums::Platform,
    errors::InvalidTransition,
    value_objects::{SessionId, Username},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckJob {
    pub username: Username,
    pub platform: Platform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    Single,
    Bulk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Pending,
    Running,
    Paused,
    Cancelled,
    Completed,
    Interrupted,
}

impl SessionState {
    const fn name(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Cancelled => "cancelled",
            Self::Completed => "completed",
            Self::Interrupted => "interrupted",
        }
    }

    /// Cancelled and interrupted sessions keep pending jobs and may resume.
    pub const fn can_become(self, next: Self) -> bool {
        use SessionState::{Cancelled, Completed, Interrupted, Paused, Pending, Running};
        matches!(
            (self, next),
            (Pending, Running | Cancelled)
                | (Running, Paused | Cancelled | Completed | Interrupted)
                | (Paused, Running | Cancelled | Interrupted)
                | (Cancelled | Interrupted | Completed, Running)
        )
    }
}

#[derive(Debug, Clone)]
pub struct CheckSession {
    id: SessionId,
    kind: SessionKind,
    state: SessionState,
    created_at: SystemTime,
}

impl CheckSession {
    pub fn new(kind: SessionKind, created_at: SystemTime) -> Self {
        Self {
            id: SessionId::new(),
            kind,
            state: SessionState::Pending,
            created_at,
        }
    }

    pub fn restore(
        id: SessionId,
        kind: SessionKind,
        state: SessionState,
        created_at: SystemTime,
    ) -> Self {
        Self {
            id,
            kind,
            state,
            created_at,
        }
    }

    pub fn transition(&mut self, next: SessionState) -> Result<(), InvalidTransition> {
        if !self.state.can_become(next) {
            return Err(InvalidTransition {
                from: self.state.name(),
                to: next.name(),
            });
        }
        self.state = next;
        Ok(())
    }

    pub fn id(&self) -> SessionId {
        self.id
    }
    pub fn kind(&self) -> SessionKind {
        self.kind
    }
    pub fn state(&self) -> SessionState {
        self.state
    }
    pub fn created_at(&self) -> SystemTime {
        self.created_at
    }
}
