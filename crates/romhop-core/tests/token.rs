use romhop_core::Error;
use romhop_core::token::{self, KEYRING_SERVICE, KEYRING_USER};

// The real keyring is never touched here: it is the user's stored API token.
// Only the pure read/write rules are checked; the live roundtrip runs on the CI Windows job.

#[test]
fn keyring_names_match_python() {
    assert_eq!(KEYRING_SERVICE, "romhop");
    assert_eq!(KEYRING_USER, "api_token");
}

#[test]
fn read_returns_stored_token() {
    assert_eq!(
        token::map_read(Ok("rmm_secret".to_string())),
        Some("rmm_secret".to_string())
    );
}

#[test]
fn read_missing_or_unavailable_store_is_none() {
    assert_eq!(token::map_read(Err(keyring::Error::NoEntry)), None);
    assert_eq!(token::map_read(Err(keyring::Error::NoDefaultStore)), None);
    assert_eq!(
        token::map_read(Err(keyring::Error::PlatformFailure(Box::new(
            std::io::Error::other("no secret service"),
        )))),
        None
    );
}

#[test]
fn write_ok_is_ok() {
    assert!(token::map_write(Ok(())).is_ok());
}

#[test]
fn write_failure_surfaces_as_keyring_error() {
    for err in [
        keyring::Error::NoDefaultStore,
        keyring::Error::NoEntry,
        keyring::Error::Invalid("password".into(), "empty".into()),
    ] {
        let msg = err.to_string();
        match token::map_write(Err(err)) {
            Err(Error::Keyring(m)) => assert_eq!(m, msg),
            other => panic!("expected Keyring error, got {other:?}"),
        }
    }
}

/// Touches the real OS keyring (Secret Service / Credential Manager): run with `cargo test -- --ignored`.
#[test]
#[ignore = "needs a real, unlocked OS keyring"]
fn real_keyring_round_trip() {
    romhop_core::token::set_token("romhop-test-token").unwrap();
    assert_eq!(
        romhop_core::token::get_token().as_deref(),
        Some("romhop-test-token")
    );
}
