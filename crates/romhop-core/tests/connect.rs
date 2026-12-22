use romhop_core::config::default_settings;
use romhop_core::connect::{LoginMissing, connect};

#[test]
fn needs_a_url_before_reading_the_token() {
    let mut s = default_settings();
    s.romm_url = "  ".into();
    let got = connect(&s, || panic!("token must not be read"));
    assert_eq!(got.err(), Some(LoginMissing::Url));
}

#[test]
fn an_empty_token_is_no_token() {
    let mut s = default_settings();
    s.romm_url = "http://romm.lan".into();
    assert_eq!(connect(&s, || None).err(), Some(LoginMissing::Token));
    assert_eq!(connect(&s, || Some(String::new())).err(), Some(LoginMissing::Token));
    assert!(connect(&s, || Some("rmm_x".into())).is_ok());
}
