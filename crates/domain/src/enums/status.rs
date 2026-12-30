#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AvailabilityStatus {
    /// An official lookup found no account. Not a guarantee of registration.
    Available,
    Taken,
    Unknown,
    /// Breaks the platform's naming rules; decided offline.
    Invalid,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confidence {
    Confirmed,
    Probable,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionMethod {
    OfficialApi,
    LocalRule,
    ManualOnly,
}
