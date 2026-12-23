//! API token in the OS keyring, service `romhop`, user `api_token` (spec §3; MUST read what Python keyring wrote,
//! and v0.1.4 MUST read what this writes).
use std::sync::{Mutex, MutexGuard};

use crate::error::{Error, Result};

pub const KEYRING_SERVICE: &str = "romhop";
pub const KEYRING_USER: &str = "api_token";

/// `None` when no token is stored or the keyring is unavailable.
pub fn get_token() -> Option<String> {
    map_read(entry().and_then(|e| e.get_password()))
}

/// Store the token and read it back: a keyring can report success and keep nothing.
pub fn set_token(token: &str) -> Result<()> {
    store_verified(token, write, get_token)
}

fn write(token: &str) -> keyring::Result<()> {
    let entry = entry()?;
    entry.set_password(token)?;
    // An entry built from a target name is saved without a user name, and Python keyring asks for one.
    #[cfg(windows)]
    entry
        .inner
        .update_attributes(&std::collections::HashMap::from([("username", KEYRING_USER)]))?;
    Ok(())
}

#[cfg(not(windows))]
fn entry() -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
}

/// Python keyring uses the target name `romhop`; the crate's default would be `api_token.romhop`.
#[cfg(windows)]
fn entry() -> keyring::Result<keyring::Entry> {
    // Sets the default store, which `keyring_core` needs.
    if keyring::Entry::store_status().is_err() {
        return Err(keyring::Error::NoDefaultStore);
    }
    let target = std::collections::HashMap::from([("target", KEYRING_SERVICE)]);
    let inner = keyring_core::Entry::new_with_modifiers(KEYRING_SERVICE, KEYRING_USER, &target)?;
    Ok(keyring::Entry { inner })
}

/// Read rule: a stored value is the token; a missing entry or a failing store reads as no token.
pub fn map_read(res: keyring::Result<String>) -> Option<String> {
    res.ok()
}

/// Write rule: stored only when `read` returns `token` after `write`. Else `Error::TokenNotStored`.
pub fn store_verified(
    token: &str,
    write: impl FnOnce(&str) -> keyring::Result<()>,
    read: impl FnOnce() -> Option<String>,
) -> Result<()> {
    write(token).map_err(|e| Error::TokenNotStored(e.to_string()))?;
    if read().as_deref() != Some(token) {
        return Err(Error::TokenNotStored("the keyring did not keep it".into()));
    }
    Ok(())
}

/// A token the keyring did not take, held in memory until the process ends.
#[derive(Default)]
pub struct SessionToken(Mutex<Option<String>>);

impl SessionToken {
    /// The held token, else the stored one.
    pub fn get(&self, stored: impl FnOnce() -> Option<String>) -> Option<String> {
        let held = self.held().clone();
        held.or_else(stored)
    }

    /// `store` the token. Holds it when that fails with `TokenNotStored`, and passes the error on.
    pub fn set(&self, token: &str, store: impl FnOnce(&str) -> Result<()>) -> Result<()> {
        let res = store(token);
        match &res {
            Ok(()) => *self.held() = None,
            Err(Error::TokenNotStored(_)) => *self.held() = Some(token.to_string()),
            Err(_) => {}
        }
        res
    }

    fn held(&self) -> MutexGuard<'_, Option<String>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}
