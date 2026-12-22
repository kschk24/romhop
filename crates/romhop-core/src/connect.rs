//! The one rule for "logged in": a RomM URL and a non-empty token.
use crate::config::Settings;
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
/// never touches the keyring.
pub fn connect(settings: &Settings, token: impl FnOnce() -> Option<String>) -> Result<RommClient, LoginMissing> {
    check(&settings.romm_url, true)?;
    let token = token().filter(|t| !t.is_empty());
    check(&settings.romm_url, token.is_some())?;
    Ok(RommClient::new(&settings.romm_url, &token.unwrap_or_default()))
}
