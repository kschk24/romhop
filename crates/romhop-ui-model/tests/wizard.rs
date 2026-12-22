//! Setup wizard VM, ported from Python tests/test_gui_setup_wizard.py.
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use romhop_core::config::default_settings;
use romhop_ui_model::fakes::FakeSettings;
use romhop_ui_model::vm::wizard::{DetectState, TestState, WizardPage, WizardVm, persist, should_auto_launch, tilde};
use romhop_ui_model::{RetroarchDetect, SettingsService};

fn configured_vm(roms: &str) -> WizardVm {
    let mut vm = WizardVm::new(default_settings(), None);
    vm.set_url("http://romm.test");
    vm.set_token("rmm_new");
    vm.test_started();
    vm.test_finished(Ok(()));
    vm.next();
    vm.set_roms_root(PathBuf::from(roms));
    vm.next();
    vm
}

#[test]
fn auto_launch_when_url_or_token_missing() {
    let mut s = default_settings();
    assert!(should_auto_launch(&s, true));
    s.romm_url = "http://romm.test".into();
    assert!(should_auto_launch(&s, false));
    assert!(!should_auto_launch(&s, true));
}

#[test]
fn prefills_from_settings_and_skips_cwd_placeholder() {
    let mut s = default_settings();
    s.romm_url = "http://romm.saved".into();
    s.roms_root = "/games/roms".into();
    s.saves_dir = "/games/saves".into();
    s.states_dir = "/games/states".into();
    let vm = WizardVm::new(s.clone(), None);
    assert_eq!(vm.page(), WizardPage::Connection);
    assert_eq!(vm.url(), "http://romm.saved");
    assert_eq!(vm.roms_root(), &PathBuf::from("/games/roms"));
    assert_eq!(vm.saves_dir(), &PathBuf::from("/games/saves"));
    assert_eq!(vm.states_dir(), &PathBuf::from("/games/states"));

    s.roms_root = ".".into();
    s.saves_dir = PathBuf::new();
    s.states_dir = PathBuf::new();
    let detected = RetroarchDetect {
        saves_dir: "/ra/saves".into(),
        states_dir: "/ra/states".into(),
    };
    let mut vm = WizardVm::new(s, Some(detected.clone()));
    assert_eq!(vm.roms_root(), &PathBuf::new());
    assert_eq!(vm.saves_dir(), &PathBuf::from("/ra/saves"));
    assert_eq!(vm.states_dir(), &PathBuf::from("/ra/states"));

    // Detect button overwrites typed values.
    vm.set_saves_dir("/typed".into());
    vm.apply_detect(detected);
    assert_eq!(vm.saves_dir(), &PathBuf::from("/ra/saves"));
}

#[test]
fn test_blocks_next_and_edit_relocks() {
    let mut vm = WizardVm::new(default_settings(), None);
    vm.set_url("http://romm.test");
    vm.set_token("rmm_x");
    assert!(!vm.can_next());
    assert!(!vm.can_back());
    vm.next();
    assert_eq!(vm.page(), WizardPage::Connection);

    vm.test_started();
    assert_eq!(vm.test(), &TestState::Testing);
    assert!(!vm.can_test());
    assert!(!vm.can_next());
    vm.test_finished(Ok(()));
    assert!(vm.can_next());

    vm.set_url("http://changed");
    assert_eq!(vm.test(), &TestState::Untested);
    assert!(!vm.can_next());

    vm.test_started();
    vm.test_finished(Ok(()));
    vm.set_token("other");
    assert!(!vm.can_next());

    // A result for values edited meanwhile is dropped.
    vm.test_started();
    vm.set_url("http://again");
    vm.test_finished(Ok(()));
    assert_eq!(vm.test(), &TestState::Untested);
}

#[test]
fn failed_test_keeps_locked_with_message() {
    let mut vm = WizardVm::new(default_settings(), None);
    vm.set_url("http://romm.test");
    vm.test_started();
    vm.test_finished(Err("401 unauthorized".into()));
    assert!(!vm.can_next());
    assert!(vm.test_status().contains("401"));
}

#[test]
fn paths_page_requires_roms_root_and_back_works() {
    let mut vm = WizardVm::new(default_settings(), None);
    vm.set_url("http://romm.test");
    vm.test_started();
    vm.test_finished(Ok(()));
    vm.next();
    assert_eq!(vm.page(), WizardPage::Paths);
    assert!(vm.can_back());
    assert!(!vm.can_next());
    vm.set_roms_root("/games/roms".into());
    assert!(vm.can_next());
    vm.next();
    assert_eq!(vm.page(), WizardPage::Finish);
    assert!(!vm.can_next());
    vm.back();
    assert_eq!(vm.page(), WizardPage::Paths);
    vm.back();
    assert_eq!(vm.page(), WizardPage::Connection);
    assert_eq!(vm.test(), &TestState::Ok); // going back keeps the passed test
}

#[test]
fn finish_builds_result_only_on_last_page() {
    let mut vm = WizardVm::new(default_settings(), None);
    assert!(vm.finish().is_none());
    vm = configured_vm("/games/roms");
    vm.set_saves_dir("/s".into());
    vm.set_states_dir(PathBuf::new()); // blank keeps the default
    assert!(vm.scan()); // scan opt-in is checked by default
    vm.set_scan(false);
    let r = vm.finish().expect("on Finish");
    assert_eq!(r.settings.romm_url, "http://romm.test");
    assert_eq!(r.settings.roms_root, PathBuf::from("/games/roms"));
    assert_eq!(r.settings.saves_dir, PathBuf::from("/s"));
    assert_eq!(r.settings.states_dir, default_settings().states_dir);
    assert_eq!(r.token, "rmm_new");
    assert!(!r.scan);
}

#[test]
fn finish_problem_flags_unwritable_roms_root() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let ok = configured_vm(tmp.path().join("roms").to_str().unwrap());
    assert_eq!(ok.finish_problem(), None);

    let ro = tmp.path().join("ro");
    std::fs::create_dir(&ro).unwrap();
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o500)).unwrap();
    let vm = configured_vm(ro.join("games").to_str().unwrap());
    let problem = vm.finish_problem();
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o700)).unwrap();
    // root ignores permissions; only assert when the probe really failed.
    if let Some(p) = problem {
        let dir = ro.join("games");
        assert_eq!(
            p,
            format!(
                "ROMs folder {} is not writable. Go back and choose one you own.",
                dir.display()
            )
        );
    }
}

#[test]
fn persist_saves_and_stores_token_only_when_typed() {
    let fake = FakeSettings::new(default_settings(), Some("rmm_existing"));
    let r = configured_vm("/games/roms").finish().unwrap();
    persist(&r, &fake).unwrap();
    assert_eq!(fake.saves.load(Ordering::SeqCst), 1);
    assert_eq!(fake.load().romm_url, "http://romm.test");
    assert_eq!(fake.token.lock().unwrap().as_deref(), Some("rmm_new"));

    let mut blank = r.clone();
    blank.token = String::new();
    *fake.token.lock().unwrap() = Some("rmm_existing".into());
    persist(&blank, &fake).unwrap();
    assert_eq!(fake.saves.load(Ordering::SeqCst), 2);
    assert_eq!(fake.token.lock().unwrap().as_deref(), Some("rmm_existing"));
}

#[test]
fn next_untested_starts_test_then_advances() {
    use romhop_ui_model::vm::wizard::NextAction;
    let mut vm = WizardVm::new(default_settings(), None);
    vm.set_url("https://romm.lan/");
    vm.set_token("tok");
    assert!(vm.next_enabled());
    assert_eq!(vm.next_clicked(), NextAction::StartTest);
    assert_eq!(vm.test(), &TestState::Testing);
    assert_eq!(vm.next_label(), "Testing\u{2026}");
    assert!(!vm.next_enabled());
    assert_eq!(vm.next_clicked(), NextAction::Ignored, "double click ignored");
    vm.test_finished(Ok(()));
    assert_eq!(vm.page(), WizardPage::Paths);
    assert_eq!(vm.test(), &TestState::Ok);
    assert_eq!(vm.test_status(), "Connected to romm.lan");
    assert!(!vm.test_status().contains("tok"));
}

#[test]
fn next_failure_stays_and_retry_works() {
    use romhop_ui_model::vm::wizard::NextAction;
    let mut vm = WizardVm::new(default_settings(), None);
    vm.set_url("http://romm.test");
    assert_eq!(vm.next_clicked(), NextAction::StartTest);
    vm.test_finished(Err("401 unauthorized".into()));
    assert_eq!(vm.page(), WizardPage::Connection);
    assert_eq!(vm.test_status(), "401 unauthorized");
    assert!(vm.next_enabled());
    assert_eq!(vm.next_clicked(), NextAction::StartTest);
}

#[test]
fn test_button_does_not_advance_and_ok_next_advances() {
    use romhop_ui_model::vm::wizard::NextAction;
    let mut vm = WizardVm::new(default_settings(), None);
    vm.set_url("http://romm.test");
    vm.test_started();
    vm.test_finished(Ok(()));
    assert_eq!(vm.page(), WizardPage::Connection);
    assert_eq!(vm.next_clicked(), NextAction::Advanced);
    assert_eq!(vm.page(), WizardPage::Paths);
}

#[test]
fn edit_during_next_test_cancels_advance() {
    use romhop_ui_model::vm::wizard::NextAction;
    let mut vm = WizardVm::new(default_settings(), None);
    vm.set_url("http://romm.test");
    assert_eq!(vm.next_clicked(), NextAction::StartTest);
    vm.set_token("changed");
    assert_eq!(vm.test(), &TestState::Untested);
    vm.test_finished(Ok(()));
    assert_eq!(vm.page(), WizardPage::Connection);
}

#[test]
fn esde_roms_root_fills_only_when_unset() {
    let mut vm = WizardVm::new(default_settings(), None);
    assert!(!vm.apply_esde_roms_root(None));
    assert!(!vm.apply_esde_roms_root(Some(PathBuf::new())));
    assert_eq!(vm.roms_root(), &PathBuf::new());
    assert!(vm.apply_esde_roms_root(Some("/home/u/Games/Emulation".into())));
    assert_eq!(vm.roms_root(), &PathBuf::from("/home/u/Games/Emulation"));

    // A typed or saved value is never overwritten.
    assert!(!vm.apply_esde_roms_root(Some("/other".into())));
    assert_eq!(vm.roms_root(), &PathBuf::from("/home/u/Games/Emulation"));
    let mut s = default_settings();
    s.roms_root = "/saved".into();
    let mut vm = WizardVm::new(s, None);
    assert!(!vm.apply_esde_roms_root(Some("/esde".into())));
    assert_eq!(vm.roms_root(), &PathBuf::from("/saved"));
}

#[test]
fn startup_detect_keeps_set_values() {
    let d = RetroarchDetect {
        saves_dir: "/ra/saves".into(),
        states_dir: "/ra/states".into(),
    };
    let mut s = default_settings();
    s.saves_dir = PathBuf::new();
    s.states_dir = "/mine".into();
    let mut vm = WizardVm::new(s, None);
    vm.apply_detect_if_unset(d);
    assert_eq!(vm.saves_dir(), &PathBuf::from("/ra/saves"));
    assert_eq!(vm.states_dir(), &PathBuf::from("/mine"));
}

#[test]
fn page_titles_steps_and_footer_hint() {
    let mut vm = WizardVm::new(default_settings(), None);
    assert_eq!(
        (vm.title(), vm.step_label().as_str()),
        ("Connect to RomM", "Step 1 of 3")
    );
    assert_eq!(vm.footer_hint(), None);
    vm.test_started();
    vm.test_finished(Ok(()));
    vm.next();
    vm.set_roms_root(PathBuf::new());
    assert_eq!((vm.title(), vm.step()), ("Choose your folders", 2));
    assert_eq!(vm.footer_hint(), Some("Set a ROMs folder first"));
    vm.set_roms_root("/games/roms".into());
    assert_eq!(vm.footer_hint(), None);
    vm.next();
    assert_eq!((vm.title(), vm.step()), ("Ready to go", 3));
}

#[test]
fn detect_button_reports_what_it_found() {
    let mut vm = WizardVm::new(default_settings(), None);
    assert_eq!(vm.detect_state(), DetectState::NotRun);
    vm.detect_finished(None);
    assert_eq!(vm.detect_state(), DetectState::NotFound);
    vm.detect_finished(Some(RetroarchDetect {
        saves_dir: "/ra/saves".into(),
        states_dir: "/ra/states".into(),
    }));
    assert_eq!(vm.detect_state(), DetectState::Found);
    assert_eq!(vm.saves_dir(), &PathBuf::from("/ra/saves"));
}

#[test]
fn summary_drops_scheme_and_writes_home_as_tilde() {
    let home = romhop_core::config::expanduser(std::path::Path::new("~"));
    let mut vm = configured_vm(home.join("ROMs").to_str().unwrap());
    vm.set_url("http://romm.local:8080/");
    vm.set_saves_dir("/srv/saves".into());
    assert_eq!(
        vm.summary(),
        [
            ("RomM", "romm.local:8080".to_string()),
            ("ROMs", "~/ROMs".to_string()),
            ("Saves", "/srv/saves".to_string()),
        ]
    );
    assert_eq!(tilde(&home), "~");
}

#[test]
fn connection_errors_name_the_host_and_no_cli_command() {
    let fail = |message: &str| {
        let mut vm = WizardVm::new(default_settings(), None);
        vm.set_url("http://romm.local:8080");
        vm.test_started();
        vm.test_finished(Err(message.into()));
        vm.test_status()
    };
    assert_eq!(
        fail("Could not reach RomM: connection refused"),
        "Could not reach romm.local:8080. Check the address and that RomM is running."
    );
    assert!(!fail("RomM rejected the request (401). Re-run `romhop login`.").contains("romhop"));
}
