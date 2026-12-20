//! API token in the OS keyring, service `romhop`, user `api_token` (spec §3; must read what Python keyring wrote).
use crate::error::Result;

pub const KEYRING_SERVICE: &str = "romhop";
pub const KEYRING_USER: &str = "api_token";

/// `None` when no token is stored or the keyring is unavailable.
pub fn get_token() -> Option<String> { todo!("token") }
pub fn set_token(token: &str) -> Result<()> { todo!("token") }
