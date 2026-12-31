//! Secrets in the operating system keychain, never in plain text files.
//!
//! All methods block, so call them off the async and GUI threads.

use std::{collections::HashMap, sync::Mutex};

/// Where secrets are persisted.
pub trait Keychain: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<String>, String>;
    fn set(&self, name: &str, value: &str) -> Result<(), String>;
    fn delete(&self, name: &str) -> Result<(), String>;
}

/// Secret Service on Linux, Keychain on macOS, Credential Manager on Windows.
pub struct SystemKeychain;

fn entry(name: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new("handlescout", name).map_err(|e| e.to_string())
}

impl Keychain for SystemKeychain {
    fn get(&self, name: &str) -> Result<Option<String>, String> {
        match entry(name)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }
    fn set(&self, name: &str, value: &str) -> Result<(), String> {
        entry(name)?.set_password(value).map_err(|e| e.to_string())
    }
    fn delete(&self, name: &str) -> Result<(), String> {
        match entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stored {
    Persisted,
    /// The keychain refused, so the value lives only in memory.
    SessionOnly,
}

/// A keychain with an in-memory fallback.
pub struct Vault {
    keychain: Box<dyn Keychain>,
    session: Mutex<HashMap<String, String>>,
}

impl Vault {
    pub fn new(keychain: Box<dyn Keychain>) -> Self {
        Self {
            keychain,
            session: Mutex::default(),
        }
    }

    fn session(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
        // The map stays consistent even if a holder panicked.
        self.session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn get(&self, name: &str) -> Option<(String, Stored)> {
        if let Some(value) = self.session().get(name) {
            return Some((value.clone(), Stored::SessionOnly));
        }
        // An unreachable keychain reads as "not set".
        let value = self.keychain.get(name).ok().flatten()?;
        Some((value, Stored::Persisted))
    }

    pub fn set(&self, name: &str, value: &str) -> Stored {
        if self.keychain.set(name, value).is_ok() {
            self.session().remove(name);
            Stored::Persisted
        } else {
            self.session().insert(name.to_owned(), value.to_owned());
            Stored::SessionOnly
        }
    }

    pub fn delete(&self, name: &str) -> Result<(), String> {
        let was_session_only = self.session().remove(name).is_some();
        match self.keychain.delete(name) {
            Err(error) if !was_session_only => Err(error),
            _ => Ok(()),
        }
    }
}
