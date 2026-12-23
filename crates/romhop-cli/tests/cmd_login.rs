use std::cell::RefCell;
use std::path::PathBuf;

use romhop_cli::Ctx;
use romhop_cli::cmd_login::{LoginArgs, login_with};
use romhop_core::Error;
use romhop_core::config;

fn ctx_in(dir: &std::path::Path) -> Ctx {
    Ctx {
        settings_path: dir.join("settings.ini"),
        mapping_cache_path: dir.join("mapping_cache.json"),
        platform_names_path: dir.join("platform_names.json"),
    }
}

fn args(url: &str, token: &str) -> LoginArgs {
    LoginArgs {
        url: url.into(),
        token: token.into(),
    }
}

#[test]
fn stores_token_saves_url_and_prints_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let stored = RefCell::new(None::<String>);
    let (mut out, mut err) = (Vec::new(), Vec::new());

    let code = login_with(
        args("http://romm.local:8080", "rmm_abc"),
        &ctx,
        |t| {
            *stored.borrow_mut() = Some(t.to_string());
            Ok(())
        },
        &mut out,
        &mut err,
    )
    .unwrap();

    assert_eq!(code, 0);
    assert_eq!(stored.borrow().as_deref(), Some("rmm_abc"));
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "Saved RomM URL http://romm.local:8080 and token.\n"
    );
    assert!(err.is_empty());
    let saved = config::load_settings(&ctx.settings_path);
    assert_eq!(saved.romm_url, "http://romm.local:8080");
}

#[test]
fn a_token_that_was_not_stored_saves_the_url_and_warns() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let (mut out, mut err) = (Vec::new(), Vec::new());

    let code = login_with(
        args("http://romm.local", "rmm_abc"),
        &ctx,
        |_| Err(Error::TokenNotStored("no backend".into())),
        &mut out,
        &mut err,
    )
    .unwrap();

    assert_eq!(code, 1);
    let err = String::from_utf8(err).unwrap();
    assert!(err.contains("Warning") && err.contains("no backend"), "{err}");
    assert!(err.contains("not kept"), "{err}");
    assert_eq!(config::load_settings(&ctx.settings_path).romm_url, "http://romm.local");
}

#[test]
fn url_overwrites_previous_value_and_keeps_other_settings() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let mut prior = config::default_settings();
    prior.romm_url = "http://old".into();
    prior.roms_root = PathBuf::from("/games/es-de");
    config::save_settings(&prior, &ctx.settings_path).unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());

    login_with(args("http://new", "rmm_x"), &ctx, |_| Ok(()), &mut out, &mut err).unwrap();

    let saved = config::load_settings(&ctx.settings_path);
    assert_eq!(saved.romm_url, "http://new");
    assert_eq!(saved.roms_root, PathBuf::from("/games/es-de"));
}
