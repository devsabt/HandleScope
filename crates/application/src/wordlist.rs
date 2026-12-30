//! Turns text into a clean list of candidate names.

use std::collections::HashSet;

use handlescout_domain::{errors::UsernameError, value_objects::Username};

#[derive(Debug, Clone, Copy)]
pub struct ImportRules {
    pub lowercase: bool,
    /// Ignore lines that start with `#`.
    pub skip_comments: bool,
    pub max_entries: usize,
}

impl Default for ImportRules {
    fn default() -> Self {
        Self {
            lowercase: false,
            skip_comments: true,
            max_entries: 100_000,
        }
    }
}

#[derive(Debug, Default)]
pub struct Wordlist {
    pub usernames: Vec<Username>,
    pub duplicates: usize,
    /// Line number (from 1) and the reason.
    pub rejected: Vec<(usize, UsernameError)>,
    /// Entries left out because of `max_entries`.
    pub truncated: usize,
}

pub fn parse(text: &str, rules: ImportRules) -> Wordlist {
    let mut list = Wordlist::default();
    let mut seen = HashSet::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || (rules.skip_comments && line.starts_with('#')) {
            continue;
        }
        let lowered = rules.lowercase.then(|| line.to_lowercase());
        match Username::parse(lowered.as_deref().unwrap_or(line)) {
            Err(error) => list.rejected.push((index + 1, error)),
            Ok(name) if !seen.insert(name.dedup_key()) => list.duplicates += 1,
            Ok(_) if list.usernames.len() >= rules.max_entries => list.truncated += 1,
            Ok(name) => list.usernames.push(name),
        }
    }
    list
}
