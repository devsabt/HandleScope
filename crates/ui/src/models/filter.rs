use handlescout_domain::{
    entities::AvailabilityResult,
    enums::{AvailabilityStatus, Platform},
};

/// `None` means "show everything" for that column.
#[derive(Debug, Clone, Copy, Default)]
pub struct ResultFilter {
    pub status: Option<AvailabilityStatus>,
    pub platform: Option<Platform>,
}

impl ResultFilter {
    pub const STATUS_NAMES: [&'static str; 6] = [
        "All statuses",
        "Likely available",
        "Taken",
        "Unknown",
        "Invalid",
        "Error",
    ];

    /// Positions match the drop-down lists; position 0 is "all".
    pub fn from_positions(status: u32, platform: u32) -> Self {
        use AvailabilityStatus::{Available, Error, Invalid, Taken, Unknown};
        let at = |position: u32| usize::try_from(position).ok()?.checked_sub(1);
        Self {
            status: at(status)
                .and_then(|i| [Available, Taken, Unknown, Invalid, Error].get(i).copied()),
            platform: at(platform).and_then(|i| Platform::ALL.get(i).copied()),
        }
    }

    pub fn matches(&self, result: &AvailabilityResult) -> bool {
        self.status.is_none_or(|s| s == result.status())
            && self.platform.is_none_or(|p| p == result.context().platform)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_map_to_filters() {
        let all = ResultFilter::from_positions(0, 0);
        assert!(all.status.is_none() && all.platform.is_none());
        let one = ResultFilter::from_positions(1, 2);
        assert_eq!(one.status, Some(AvailabilityStatus::Available));
        assert_eq!(one.platform, Some(Platform::X));
    }
}
