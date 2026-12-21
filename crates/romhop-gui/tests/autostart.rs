#![cfg(target_os = "linux")]
use std::path::Path;

use romhop_gui::platform::autostart_linux::{autostart_dir, is_enabled, set_enabled};

const EXEC: &str = "/opt/romhop/romhop";

#[test]
fn enable_writes_entry_with_gui_minimized_and_creates_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("missing").join("autostart");
    set_enabled(&dir, true, Path::new(EXEC)).unwrap();
    assert!(is_enabled(&dir));
    let text = std::fs::read_to_string(dir.join("romhop.desktop")).unwrap();
    assert!(text.starts_with("[Desktop Entry]\n"));
    assert!(text.contains("Name=romhop\n"));
    assert!(text.contains("Exec=/opt/romhop/romhop gui --minimized\n"));
    assert!(text.contains("Type=Application\n"));
}

#[test]
fn exec_with_whitespace_is_quoted() {
    let tmp = tempfile::tempdir().unwrap();
    set_enabled(tmp.path(), true, Path::new("/opt/my apps/romhop")).unwrap();
    let text = std::fs::read_to_string(tmp.path().join("romhop.desktop")).unwrap();
    assert!(text.contains("Exec=\"/opt/my apps/romhop\" gui --minimized\n"));
}

#[test]
fn disable_removes_entry_and_is_idempotent() {
    let tmp = tempfile::tempdir().unwrap();
    set_enabled(tmp.path(), true, Path::new(EXEC)).unwrap();
    set_enabled(tmp.path(), false, Path::new(EXEC)).unwrap();
    assert!(!is_enabled(tmp.path()));
    assert!(!tmp.path().join("romhop.desktop").exists());
    // Second disable with nothing to remove must still succeed.
    set_enabled(tmp.path(), false, Path::new(EXEC)).unwrap();
}

#[test]
fn is_enabled_false_for_empty_dir() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(!is_enabled(tmp.path()));
}

#[test]
fn enable_fails_when_dir_path_is_a_file() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("not-a-dir");
    std::fs::write(&file, b"x").unwrap();
    assert!(set_enabled(&file, true, Path::new(EXEC)).is_err());
}

#[test]
fn autostart_dir_ends_in_autostart() {
    assert!(autostart_dir().ends_with("autostart"));
}
