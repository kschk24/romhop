//! The GUI's wording of core failures. No text here (or passed through it) names a CLI command.
use std::path::Path;

use romhop_core::config::RomsRootIssue;
use romhop_core::connect::LoginMissing;
use romhop_core::download_manager::Problem;
use romhop_core::error::Error;
use romhop_core::http_error::{Failure, classify, classify_download};

use super::activity::url_host;

const OTHER_SERVER: &str = "These games were queued from another RomM address.";

/// What a login lacks, without what to do about it.
pub fn login_lacks(missing: LoginMissing) -> &'static str {
    match missing {
        LoginMissing::Url => "RomM URL not set",
        LoginMissing::Token => "No API token stored",
    }
}

pub fn login_missing(missing: LoginMissing) -> String {
    format!("{}. Open Settings or run the setup wizard.", login_lacks(missing))
}

/// The keyring did not take the token (`why` is the store's reason); the run keeps it in memory.
pub fn token_not_stored(why: &str) -> String {
    format!("Your keyring did not save the token ({why}). It works until you quit romhop; then enter it again.")
}

/// Why the download queue stopped.
pub fn problem(problem: &Problem) -> String {
    match problem {
        Problem::Unreachable => "Could not reach RomM. The queue continues when it is back.".into(),
        Problem::TokenRejected => "RomM rejected the API token.".into(),
        Problem::LoginMissing(missing) => login_missing(*missing),
        Problem::RomsRoot(issue) => roms_folder_problem(issue),
        Problem::DiskFull => "The disk is full. Free some space, then try again.".into(),
        Problem::OtherServer => OTHER_SERVER.into(),
    }
}

/// Any core error.
pub fn describe(e: &Error) -> String {
    match e {
        Error::RomsRoot(issue) => roms_folder_problem(issue),
        Error::LoginMissing(missing) => login_missing(*missing),
        Error::NotOnServer => "Not found on the server any more".into(),
        Error::OtherServer => OTHER_SERVER.into(),
        _ => classify(e).map_or_else(|| e.to_string(), |f| word(&f)),
    }
}

/// Why downloads, uploads and scans cannot use this ROMs folder.
pub fn roms_folder_problem(issue: &RomsRootIssue) -> String {
    match issue {
        RomsRootIssue::NotSet => "ROMs folder not set. Open Settings and set the ROMs folder.".into(),
        problem => problem.to_string(),
    }
}

/// A failed rom download.
pub fn download(rom_name: &str, rom_id: i64, e: &Error) -> String {
    match classify_download(e) {
        Some(Failure::NoFiles) => format!(
            "RomM has no downloadable files for '{rom_name}' (id {rom_id}). \
             It looks unscanned/missing on the server - try a rescan in RomM."
        ),
        Some(f) => word(&f),
        None => describe(e),
    }
}

/// A failed connection test of `url`.
pub fn connection_test(url: &str, e: &Error) -> String {
    match classify(e) {
        Some(Failure::Unreachable(_)) => {
            let host = url_host(url).unwrap_or_else(|| "RomM".into());
            format!("Could not reach {host}. Check the address and that RomM is running.")
        }
        Some(Failure::Unauthorized(_)) => {
            "RomM rejected the token. It needs the scopes roms.read and assets.read/write.".into()
        }
        _ => describe(e),
    }
}

/// A failed library load. The raw detail is in the log file.
pub fn library(e: &Error) -> String {
    match classify(e) {
        Some(Failure::Unreachable(_)) => {
            "Could not reach RomM. The address may be wrong, or RomM is not running.".into()
        }
        Some(Failure::Unauthorized(_)) => {
            "RomM rejected the API token. It may be wrong, or lack the scopes roms.read and assets.read/write.".into()
        }
        _ if matches!(e, Error::Json(_)) => "The answer did not come from RomM. The address may be wrong.".into(),
        _ => describe(e),
    }
}

/// Why the wizard cannot finish with this ROMs folder.
pub fn wizard_folder_problem(issue: &RomsRootIssue) -> String {
    let shown = |p: &Path| p.display().to_string();
    let what = match issue {
        RomsRootIssue::NotSet => "ROMs folder is not set".into(),
        RomsRootIssue::Missing(root) => format!("ROMs folder {} is on a path that does not exist", shown(root)),
        RomsRootIssue::NotADirectory { root, at } => {
            format!("ROMs folder {}: '{}' is not a directory", shown(root), shown(at))
        }
        RomsRootIssue::NotWritable { root, .. } => format!("ROMs folder {} is not writable", shown(root)),
    };
    format!("{what}. Go back and choose one you own.")
}

fn word(f: &Failure) -> String {
    match f {
        Failure::Unauthorized(status) => format!(
            "RomM rejected the request ({}). The API token is invalid or lacks scope \
             (needs roms.read + assets.read/write). Enter a valid token in Settings.",
            Error::http_status_line(*status)
        ),
        Failure::MissingScope(scope) => format!("The API token lacks the scope {scope}."),
        Failure::NoFiles => "RomM has no downloadable files.".into(),
        Failure::Status(status) => format!("RomM returned HTTP {}.", Error::http_status_line(*status)),
        Failure::Unreachable(detail) => format!("Could not reach RomM: {detail}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn http(status: u16) -> Error {
        Error::Http {
            status,
            body: String::new(),
        }
    }

    #[test]
    fn download_failures() {
        let m = download("Animal Crossing", 1542, &http(404));
        assert!(m.contains("Animal Crossing") && m.contains("1542") && m.contains("rescan"));
        assert!(download("X", 1, &http(403)).contains("(403 Forbidden)"));
        assert_eq!(
            download("X", 1, &http(500)),
            "RomM returned HTTP 500 Internal Server Error."
        );
        assert_eq!(download("X", 1, &Error::Config("not writable".into())), "not writable");
    }

    #[test]
    fn every_problem_has_its_reason() {
        for (p, text) in [
            (
                Problem::Unreachable,
                "Could not reach RomM. The queue continues when it is back.",
            ),
            (Problem::TokenRejected, "RomM rejected the API token."),
            (
                Problem::LoginMissing(LoginMissing::Url),
                "RomM URL not set. Open Settings or run the setup wizard.",
            ),
            (
                Problem::LoginMissing(LoginMissing::Token),
                "No API token stored. Open Settings or run the setup wizard.",
            ),
            (
                Problem::RomsRoot(RomsRootIssue::NotSet),
                "ROMs folder not set. Open Settings and set the ROMs folder.",
            ),
            (Problem::DiskFull, "The disk is full. Free some space, then try again."),
            (
                Problem::OtherServer,
                "These games were queued from another RomM address.",
            ),
        ] {
            assert_eq!(problem(&p), text);
        }
        assert_eq!(
            download("X", 1, &Error::NotOnServer),
            "Not found on the server any more"
        );
    }

    #[test]
    fn a_failed_library_load_is_told_in_plain_words() {
        let down = Error::Network("io: No such host is known. (os error 11001)".into());
        assert_eq!(
            library(&down),
            "Could not reach RomM. The address may be wrong, or RomM is not running."
        );
        for status in [401, 403] {
            assert!(library(&http(status)).starts_with("RomM rejected the API token. It may be wrong"));
        }
        let html = Error::Json(serde_json::from_str::<i32>("<html>").unwrap_err());
        assert_eq!(
            library(&html),
            "The answer did not come from RomM. The address may be wrong."
        );
        assert_eq!(library(&http(500)), "RomM returned HTTP 500 Internal Server Error.");
    }

    #[test]
    fn connection_test_names_the_host_without_credentials() {
        let down = Error::Network("connection refused".into());
        assert_eq!(
            connection_test("http://user:s3cret@romm.local:8080", &down),
            "Could not reach romm.local:8080. Check the address and that RomM is running."
        );
        assert!(!describe(&http(401)).contains("romhop"));
        assert!(!connection_test("http://romm.local", &http(401)).contains("romhop"));
    }
}
