//! The CLI's wording of failed RomM calls (mirrors Python `_exit_http`).
use romhop_core::error::Error;
use romhop_core::http_error::{Failure, classify, classify_download};

/// Message for an auth/HTTP/network failure; `None` for any other error (caller decides).
pub fn describe(e: &Error) -> Option<String> {
    match classify(e)? {
        Failure::Unauthorized(status) => Some(format!(
            "RomM rejected the request ({}). The API token is invalid or lacks scope \
             (needs roms.read + assets.read/write). Re-run `romhop login` or `romhop setup` with a valid token.",
            Error::http_status_line(status)
        )),
        Failure::Status(status) => Some(format!("RomM returned HTTP {}.", Error::http_status_line(status))),
        Failure::Unreachable(detail) => Some(format!("Could not reach RomM: {detail}")),
        Failure::MissingScope(_) | Failure::NoFiles => None,
    }
}

/// Friendly text for a failed `list_roms` call.
pub fn list_error_message(e: &Error) -> String {
    describe(e).unwrap_or_else(|| format!("Could not reach RomM: {e}"))
}

/// Per-rom download failure text.
pub fn download_error_message(rom_name: &str, e: &Error) -> String {
    match classify_download(e) {
        Some(Failure::NoFiles) => {
            format!("Failed {rom_name}: RomM has no downloadable files — try a rescan in RomM.")
        }
        Some(Failure::Unauthorized(status) | Failure::Status(status)) => {
            format!("Failed {rom_name}: HTTP {}.", Error::http_status_line(status))
        }
        _ => format!("Failed {rom_name}: {e}"),
    }
}
