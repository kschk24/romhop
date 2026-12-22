use std::fs;

use romhop_core::whats_new::{due, mark_seen};

#[test]
fn fresh_install_shows_nothing_but_remembers_the_version() {
    let tmp = tempfile::tempdir().unwrap();
    let (settings, seen) = (tmp.path().join("config/settings.ini"), tmp.path().join("data/seen"));

    assert!(!due(&settings, &seen, "0.2.0"));
    assert!(due(&settings, &seen, "0.3.0"), "the next update shows it");
}

#[test]
fn settings_without_a_stored_version_are_an_upgrade_from_python() {
    for name in ["settings.ini", "settings.json"] {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join(name), "x").unwrap();
        assert!(
            due(&tmp.path().join("settings.ini"), &tmp.path().join("seen"), "0.2.0"),
            "{name}"
        );
    }
}

#[test]
fn due_until_marked_and_only_for_a_newer_version() {
    let tmp = tempfile::tempdir().unwrap();
    let (settings, seen) = (tmp.path().join("settings.ini"), tmp.path().join("seen"));
    fs::write(&settings, "x").unwrap();
    mark_seen(&seen, "0.2.0-beta.1").unwrap();

    assert!(due(&settings, &seen, "0.2.0-beta.2"));
    assert!(due(&settings, &seen, "0.2.0-beta.2"), "checking does not mark it");
    mark_seen(&seen, "0.2.0-beta.2").unwrap();
    assert!(!due(&settings, &seen, "0.2.0-beta.2"));
    assert!(!due(&settings, &seen, "0.2.0-beta.1"), "a downgrade shows nothing");
}
