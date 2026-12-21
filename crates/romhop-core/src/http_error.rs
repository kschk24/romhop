//! One wording for failed RomM calls, shared by the CLI and the GUI services (mirrors Python `_exit_http`).
use crate::error::Error;

/// Message for an auth/HTTP/network failure; `None` for any other error (caller decides).
pub fn describe(e: &Error) -> Option<String> {
    match e {
        Error::Http {
            status: status @ (401 | 403),
            ..
        } => Some(format!(
            "RomM rejected the request ({}). The API token is invalid or lacks scope \
             (needs roms.read + assets.read/write). Re-run `romhop login` or `romhop setup` with a valid token.",
            Error::http_status_line(*status)
        )),
        Error::Http { status, .. } => Some(format!(
            "RomM returned HTTP {}.",
            Error::http_status_line(*status)
        )),
        Error::Network(detail) => Some(format!("Could not reach RomM: {detail}")),
        _ => None,
    }
}
