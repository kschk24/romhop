//! The parts of the Windows install that the app itself handles. Plain file work, so they run everywhere.
use std::fs;

use romhop_core::install::{remove_leftovers, windows_install_dir};

#[test]
fn only_a_folder_with_an_uninstaller_is_an_install() {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("romhop.exe");
    assert_eq!(windows_install_dir(&exe), None);
    fs::write(dir.path().join("unins000.exe"), "").unwrap();
    assert_eq!(windows_install_dir(&exe), Some(dir.path()));
}

#[test]
fn leftovers_go_and_the_new_version_stays() {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name);
    for name in ["romhop.exe", "romhop.com", "romhop.exe.old"] {
        fs::write(path(name), "").unwrap();
    }
    fs::create_dir_all(path("_internal/PySide6")).unwrap();
    assert!(remove_leftovers(dir.path()));
    assert!(path("romhop.exe").exists() && path("romhop.com").exists());
    assert!(!path("romhop.exe.old").exists() && !path("_internal").exists());
    assert!(remove_leftovers(dir.path()));
}

#[test]
fn internal_stays_while_the_old_program_cannot_be_deleted() {
    let dir = tempfile::tempdir().unwrap();
    // A folder of that name fails like a running program does.
    fs::create_dir(dir.path().join("romhop.exe.old")).unwrap();
    fs::create_dir(dir.path().join("_internal")).unwrap();
    assert!(!remove_leftovers(dir.path()));
    assert!(dir.path().join("_internal").exists());
}
