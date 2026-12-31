#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Density {
    Compact,
    #[default]
    Comfortable,
    Spacious,
}

impl Density {
    pub const ALL: [Self; 3] = [Self::Compact, Self::Comfortable, Self::Spacious];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Comfortable => "comfortable",
            Self::Spacious => "spacious",
        }
    }

    /// Vertical row padding and control height, in pixels.
    pub(crate) const fn metrics(self) -> (u8, u8) {
        match self {
            Self::Compact => (5, 28),
            Self::Comfortable => (10, 36),
            Self::Spacious => (15, 44),
        }
    }
}
