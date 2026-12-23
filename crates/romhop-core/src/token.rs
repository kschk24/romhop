//! API token in the OS keyring, service `romhop`, user `api_token` (spec §3; MUST read what Python keyring wrote).
use crate::error::{Error, Result};

pub const KEYRING_SERVICE: &str = "romhop";
pub const KEYRING_USER: &str = "api_token";

/// `None` when no token is stored or the keyring is unavailable.
pub fn get_token() -> Option<String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER);
    map_read(entry.and_then(|e| e.get_password()))
}

pub fn set_token(token: &str) -> Result<()> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER);
    map_write(entry.and_then(|e| e.set_password(token)))
}

/// Read rule: a stored value is the token; a missing entry or a failing store reads as no token.
pub fn map_read(res: keyring::Result<String>) -> Option<String> {
    res.ok()
}

/// Write rule: any keyring failure surfaces as `Error::Keyring` with the store's message.
pub fn map_write(res: keyring::Result<()>) -> Result<()> {
    res.map_err(|e| Error::Keyring(e.to_string()))
}
