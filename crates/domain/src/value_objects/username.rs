use std::fmt;

use crate::errors::UsernameError;

/// A normalized candidate name. Platform-specific rules belong to providers.
///
/// Characters that could change the meaning of a URL are rejected here, so
/// no provider can be tricked into requesting a different path or query.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Username(String);

impl Username {
    pub const MAX_LENGTH: usize = 100;

    pub fn parse(raw: &str) -> Result<Self, UsernameError> {
        // A UTF-8 byte order mark often starts Windows text files.
        let trimmed = raw.trim_start_matches('\u{feff}').trim();
        let name = trimmed.strip_prefix('@').unwrap_or(trimmed);

        if name.is_empty() || name == "." || name == ".." {
            return Err(UsernameError::Empty);
        }
        if name.chars().count() > Self::MAX_LENGTH {
            return Err(UsernameError::TooLong {
                max: Self::MAX_LENGTH,
            });
        }
        let forbidden = |c: &char| c.is_whitespace() || c.is_control() || "/\\?#%&@:".contains(*c);
        match name.chars().find(forbidden) {
            Some(c) => Err(UsernameError::ForbiddenCharacter(c)),
            None => Ok(Self(name.to_owned())),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Case-insensitive key used to remove duplicates.
    pub fn dedup_key(&self) -> String {
        self.0.to_lowercase()
    }
}

impl fmt::Display for Username {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
