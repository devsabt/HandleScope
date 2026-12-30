use crate::errors::InvalidProfileUrl;

/// An https link that is safe to hand to the system browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileUrl(String);

impl ProfileUrl {
    pub fn parse(url: impl Into<String>) -> Result<Self, InvalidProfileUrl> {
        let url = url.into();
        let has_host = url
            .strip_prefix("https://")
            .is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'));
        if has_host && !url.chars().any(|c| c.is_whitespace() || c.is_control()) {
            Ok(Self(url))
        } else {
            Err(InvalidProfileUrl)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
