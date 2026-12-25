use std::cell::RefCell;
use std::path::{Path, PathBuf};

use romhop_cli::Ctx;
use romhop_cli::cmd_setup::{SetupEnv, setup_with};
use romhop_core::Error;
use romhop_core::config::{self, Settings};
use romhop_core::paths::Os;
use romhop_core::retroarch_cfg::Detected;

struct Machine {
    os: Os,
    has_token: bool,
    esde_roms: Option<PathBuf>,
    found: Detected,
    keyring_works: bool,
}

impl Default for Machine {
    fn default() -> Self {
        Machine {
            os: Os::Linux,
            has_token: false,
            esde_roms: None,
            found: found("/ra/saves", "/ra/states"),
            keyring_works: true,
        }
    }
}

struct Ran {
    code: i32,
    out: String,
    err: String,
    stored: Option<String>,
    asked_folder: Option<PathBuf>,
    /// `None` when no settings file was written.
    saved: Option<Settings>,
}

fn found(saves: &str, states: &str) -> Detected {
    Detected {
        saves_dir: Some(saves.into()),
        states_dir: Some(states.into()),
        ..Default::default()
    }
}

fn ctx_in(dir: &Path) -> Ctx {
    Ctx {
        settings_path: dir.join("settings.ini"),
        mapping_cache_path: dir.join("mapping_cache.json"),
        platform_names_path: dir.join("platform_names.json"),
    }
}

fn setup(machine: Machine, before: Option<Settings>, answers: &[&str]) -> Ran {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    if let Some(s) = before {
        config::save_settings(&s, &ctx.settings_path).unwrap();
    }
    let stored = RefCell::new(None);
    let asked_folder = RefCell::new(None);
    let detect = |folder: Option<&Path>| {
        *asked_folder.borrow_mut() = folder.map(Path::to_path_buf);
        machine.found.clone()
    };
    let store = |t: &str| {
        if !machine.keyring_works {
            return Err(Error::TokenNotStored("no backend".into()));
        }
        *stored.borrow_mut() = Some(t.to_string());
        Ok(())
    };
    let env = SetupEnv {
        os: machine.os,
        retroarch_folder: None,
        has_token: machine.has_token,
        detect_roms: &|| machine.esde_roms.clone(),
        detect: &detect,
        ask_hidden: None,
        store_token: &store,
    };
    let mut answers = answers.iter().map(|a| format!("{a}\n"));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = setup_with(&ctx, &env, &mut || Ok(answers.next()), &mut out, &mut err).unwrap();
    assert_eq!(answers.next(), None, "a question was not asked");
    let saved = ctx
        .settings_path
        .exists()
        .then(|| config::load_settings(&ctx.settings_path));
    Ran {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
        stored: stored.into_inner(),
        asked_folder: asked_folder.into_inner(),
        saved,
    }
}

#[test]
fn saves_the_answers_and_the_detected_folders() {
    let mut machine = Machine::default();
    machine.found.sort_saves = true;
    machine.found.sort_states = true;
    let ran = setup(machine, None, &[" http://romm.test ", "rmm_secret", "/games/roms", "n"]);
    assert_eq!((ran.code, ran.err.as_str()), (0, ""));
    assert!(ran.out.contains("Setup complete."), "{}", ran.out);
    assert_eq!(ran.stored.as_deref(), Some("rmm_secret"));
    let saved = ran.saved.unwrap();
    assert_eq!(saved.romm_url, "http://romm.test");
    assert_eq!(saved.roms_root, PathBuf::from("/games/roms"));
    assert_eq!(saved.saves_dir, PathBuf::from("/ra/saves"));
    assert_eq!(saved.states_dir, PathBuf::from("/ra/states"));
    assert!(saved.sort_saves_by_core && saved.sort_states_by_core);
}

#[test]
fn detected_folders_can_be_changed() {
    let ran = setup(
        Machine::default(),
        None,
        &["http://romm.test", "rmm_x", "/roms", "y", "/my/saves", ""],
    );
    let saved = ran.saved.unwrap();
    assert_eq!(saved.saves_dir, PathBuf::from("/my/saves"));
    assert_eq!(saved.states_dir, PathBuf::from("/ra/states"));
}

#[test]
fn asks_for_both_folders_when_one_is_not_detected() {
    let mut machine = Machine::default();
    machine.found.states_dir = None;
    let ran = setup(machine, None, &["http://romm.test", "rmm_x", "/roms", "", "/my/states"]);
    let saved = ran.saved.unwrap();
    assert_eq!(saved.saves_dir, PathBuf::from("/ra/saves"));
    assert_eq!(saved.states_dir, PathBuf::from("/my/states"));
}

#[test]
fn enter_keeps_current_values_and_the_stored_token() {
    let mut before = config::default_settings();
    before.romm_url = "http://old.test".into();
    before.roms_root = "/old/roms".into();
    before.theme = "espresso".into();
    let machine = Machine {
        has_token: true,
        ..Default::default()
    };
    let ran = setup(machine, Some(before), &["", "", "", ""]);
    assert_eq!(ran.code, 0);
    assert_eq!(ran.stored, None);
    let saved = ran.saved.unwrap();
    assert_eq!(saved.romm_url, "http://old.test");
    assert_eq!(saved.roms_root, PathBuf::from("/old/roms"));
    assert_eq!(saved.theme, "espresso");
}

#[test]
fn suggests_the_es_de_roms_folder() {
    let machine = || Machine {
        esde_roms: Some("/esde/roms".into()),
        ..Default::default()
    };
    let ran = setup(machine(), None, &["http://romm.test", "rmm_x", "", ""]);
    assert!(ran.out.contains("[/esde/roms]"), "{}", ran.out);
    assert_eq!(ran.saved.unwrap().roms_root, PathBuf::from("/esde/roms"));

    let ran = setup(machine(), None, &["http://romm.test", "rmm_x", "/other", ""]);
    assert_eq!(ran.saved.unwrap().roms_root, PathBuf::from("/other"));
}

#[test]
fn a_saved_roms_folder_wins_over_the_es_de_one() {
    let mut before = config::default_settings();
    before.roms_root = "/old/roms".into();
    let machine = Machine {
        esde_roms: Some("/esde/roms".into()),
        ..Default::default()
    };
    let ran = setup(machine, Some(before), &["http://romm.test", "rmm_x", "", ""]);
    assert!(!ran.out.contains("/esde/roms"), "{}", ran.out);
    assert_eq!(ran.saved.unwrap().roms_root, PathBuf::from("/old/roms"));
}

#[test]
fn required_answers_are_asked_again_when_empty() {
    let ran = setup(
        Machine::default(),
        None,
        &["", "http://romm.test", "", "rmm_x", "", "/roms", ""],
    );
    assert_eq!(ran.code, 0);
    assert_eq!(ran.stored.as_deref(), Some("rmm_x"));
}

#[test]
fn the_end_of_the_input_saves_nothing() {
    let ran = setup(Machine::default(), None, &["http://romm.test", "rmm_x"]);
    assert_eq!(ran.code, 1);
    assert!(ran.err.contains("Nothing was saved"), "{}", ran.err);
    assert_eq!(ran.stored, None);
    assert!(ran.saved.is_none());
}

#[test]
fn windows_asks_where_retroarch_is() {
    let machine = |found| Machine {
        os: Os::Windows,
        found,
        ..Default::default()
    };
    let ran = setup(
        machine(found("/ra/saves", "/ra/states")),
        None,
        &["http://romm.test", "rmm_x", "/roms", "/apps/RetroArch", ""],
    );
    assert_eq!(ran.asked_folder, Some(PathBuf::from("/apps/RetroArch")));
    assert_eq!(ran.saved.unwrap().saves_dir, PathBuf::from("/ra/saves"));

    // No RetroArch: an empty answer goes on to the two folders.
    let ran = setup(
        machine(Detected::default()),
        None,
        &["http://romm.test", "rmm_x", "/roms", "", "/s", "/t"],
    );
    assert_eq!(ran.asked_folder, None);
    assert_eq!(ran.saved.unwrap().states_dir, PathBuf::from("/t"));
}

#[test]
fn a_token_that_was_not_stored_saves_the_rest_and_warns() {
    let machine = Machine {
        keyring_works: false,
        ..Default::default()
    };
    let ran = setup(machine, None, &["http://romm.test", "rmm_x", "/roms", ""]);
    assert_eq!(ran.code, 1);
    assert!(
        ran.err.contains("no backend") && ran.err.contains("run setup again"),
        "{}",
        ran.err
    );
    assert_eq!(ran.saved.unwrap().romm_url, "http://romm.test");
}
