use std::{fmt, str::FromStr};

use crate::errors::UnknownPlatform;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Platform {
    GitHub,
    X,
    Instagram,
    LinkedIn,
    YouTube,
}

impl Platform {
    pub const ALL: [Self; 5] = [
        Self::GitHub,
        Self::X,
        Self::Instagram,
        Self::LinkedIn,
        Self::YouTube,
    ];

    /// Stable identifier for configuration and storage. Never rename.
    pub const fn id(self) -> &'static str {
        match self {
            Self::GitHub => "github",
            Self::X => "x",
            Self::Instagram => "instagram",
            Self::LinkedIn => "linkedin",
            Self::YouTube => "youtube",
        }
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::GitHub => "GitHub",
            Self::X => "X",
            Self::Instagram => "Instagram",
            Self::LinkedIn => "LinkedIn",
            Self::YouTube => "YouTube",
        })
    }
}

impl FromStr for Platform {
    type Err = UnknownPlatform;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|p| p.id() == s)
            .ok_or_else(|| UnknownPlatform(s.to_owned()))
    }
}
