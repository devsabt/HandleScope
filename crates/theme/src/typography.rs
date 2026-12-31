#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typography {
    pub family: Option<String>,
    pub size: u8,
}

impl Default for Typography {
    fn default() -> Self {
        Self {
            family: None,
            size: 13,
        }
    }
}

impl Typography {
    pub const MIN_SIZE: u8 = 10;
    pub const MAX_SIZE: u8 = 22;

    /// A CSS font list. Unsafe family names are ignored.
    pub(crate) fn css_family(&self) -> String {
        let fallback = "Inter, Cantarell, \"Segoe UI\", sans-serif";
        let safe = |name: &&str| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == ' ' || c == '-')
        };
        match self.family.as_deref().map(str::trim).filter(safe) {
            Some(name) => format!("\"{name}\", {fallback}"),
            None => fallback.to_owned(),
        }
    }
}
