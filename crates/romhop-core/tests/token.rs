use std::cell::RefCell;

use romhop_core::Error;
use romhop_core::token::{self, KEYRING_SERVICE, KEYRING_USER, SessionToken};

// The real keyring is never touched here: it is the user's stored API token.
// The rules are checked against fake stores; the live roundtrip runs on the CI Windows job.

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
        token::map_read(Err(keyring::Error::PlatformFailure(Box::new(std::io::Error::other(
            "no secret service"
        ),)))),
        None
    );
}

#[test]
fn a_token_that_reads_back_is_stored() {
    let kept = RefCell::new(None);
    let write = |t: &str| {
        *kept.borrow_mut() = Some(t.to_string());
        Ok(())
    };
    assert!(token::store_verified("rmm_x", write, || kept.borrow().clone()).is_ok());
}

#[test]
fn a_write_that_reports_success_but_keeps_nothing_or_something_else_is_not_stored() {
    for kept in [None, Some("rmm_old".to_string())] {
        let res = token::store_verified("rmm_x", |_| Ok(()), || kept.clone());
        assert!(matches!(res, Err(Error::TokenNotStored(_))), "{res:?}");
    }
}

#[test]
fn a_missing_keyring_is_not_stored_and_carries_its_message() {
    let msg = keyring::Error::NoDefaultStore.to_string();
    let res = token::store_verified("rmm_x", |_| Err(keyring::Error::NoDefaultStore), || None);
    match res {
        Err(Error::TokenNotStored(m)) => assert_eq!(m, msg),
        other => panic!("expected TokenNotStored, got {other:?}"),
    }
}

#[test]
fn a_token_the_keyring_did_not_take_is_held_until_one_is_stored() {
    let session = SessionToken::default();
    let old = || Some("rmm_old".to_string());
    assert_eq!(session.get(old).as_deref(), Some("rmm_old"));

    let res = session.set("rmm_new", |_| Err(Error::TokenNotStored("locked".into())));
    assert!(res.is_err());
    // It beats the old one the keyring still has.
    assert_eq!(session.get(old).as_deref(), Some("rmm_new"));

    session.set("rmm_next", |_| Ok(())).unwrap();
    assert_eq!(session.get(old).as_deref(), Some("rmm_old"));
}

/// Touches the real OS keyring (Secret Service / Credential Manager): run with `cargo test -- --ignored`.
#[test]
#[ignore = "needs a real, unlocked OS keyring"]
fn real_keyring_round_trip() {
    romhop_core::token::set_token("romhop-test-token").unwrap();
    assert_eq!(romhop_core::token::get_token().as_deref(), Some("romhop-test-token"));
}

// The two halves of the round trip with Python keyring (.github/workflows/rust.yml).
#[cfg(windows)]
#[test]
#[ignore = "needs the token Python stored: run by the Windows CI job"]
fn reads_the_token_python_stored() {
    assert_eq!(token::get_token().as_deref(), Some("rmm_from_python"));
}

#[cfg(windows)]
#[test]
#[ignore = "overwrites the stored token: run by the Windows CI job"]
fn stores_a_token_for_python() {
    token::set_token("rmm_from_rust").unwrap();
}
