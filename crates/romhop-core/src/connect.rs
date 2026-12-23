//! The one rule for "logged in": a RomM URL and a non-empty token.
use std::path::Path;

use crate::config::{self, Settings};
use crate::error::Error;
use crate::romm_client::RommClient;

/// What a login lacks. Each frontend words it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginMissing {
    Url,
    Token,
}

/// `has_token` means a non-empty token is stored.
pub fn check(url: &str, has_token: bool) -> Result<(), LoginMissing> {
    if url.trim().is_empty() {
        Err(LoginMissing::Url)
    } else if !has_token {
        Err(LoginMissing::Token)
    } else {
        Ok(())
    }
}

/// Authenticated client. `token` is only called when a URL is set, so an unconfigured setup
/// MUST NOT touch the keyring.
pub fn connect(settings: &Settings, token: impl FnOnce() -> Option<String>) -> Result<RommClient, LoginMissing> {
    check(&settings.romm_url, true)?;
    let token = token().filter(|t| !t.is_empty());
    check(&settings.romm_url, token.is_some())?;
    Ok(RommClient::new(&settings.romm_url, &token.unwrap_or_default()))
}

/// Which half of [`save_connection`] failed.
#[derive(Debug)]
pub enum SaveError {
    Token(Error),
    Settings(Error),
}

/// Save URL and token as one operation: token first, so a failing store leaves `settings.ini` untouched.
/// `token: None` keeps the stored one.
pub fn save_connection(
    settings: &Settings,
    path: &Path,
    token: Option<&str>,
    store: impl FnOnce(&str) -> Result<(), Error>,
) -> Result<(), SaveError> {
    if let Some(token) = token {
        store(token).map_err(SaveError::Token)?;
    }
    config::save_settings(settings, path).map_err(SaveError::Settings)
}
