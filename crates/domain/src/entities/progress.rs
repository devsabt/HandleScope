use crate::enums::AvailabilityStatus;

/// Counts individual checks (one username on one platform).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    pub total: usize,
    pub available: usize,
    pub taken: usize,
    pub unknown: usize,
    pub invalid: usize,
    pub failed: usize,
}

impl Progress {
    pub fn new(total: usize) -> Self {
        Self {
            total,
            ..Self::default()
        }
    }

    pub fn record(&mut self, status: AvailabilityStatus) {
        let counter = match status {
            AvailabilityStatus::Available => &mut self.available,
            AvailabilityStatus::Taken => &mut self.taken,
            AvailabilityStatus::Unknown => &mut self.unknown,
            AvailabilityStatus::Invalid => &mut self.invalid,
            AvailabilityStatus::Error => &mut self.failed,
        };
        *counter += 1;
    }

    pub const fn completed(&self) -> usize {
        self.available + self.taken + self.unknown + self.invalid + self.failed
    }

    pub const fn remaining(&self) -> usize {
        self.total.saturating_sub(self.completed())
    }
}
