use super::Progress;
use crate::enums::Platform;

/// Totals over every saved session.
#[derive(Debug, Clone, Default)]
pub struct Statistics {
    /// Distinct names with at least one result, ignoring case.
    pub usernames: usize,
    pub platforms: Vec<(Platform, Progress)>,
}
