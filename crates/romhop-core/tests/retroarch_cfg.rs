use std::ffi::OsString;
use std::fs;

use romhop_core::paths::{Env, Os};
use romhop_core::retroarch_cfg::{Detected, detect_for, parse_cfg};

fn write_cfg(dir: &std::path::Path, text: &str) -> std::path::PathBuf {
    let cfg = dir.join("retroarch.cfg");
    fs::write(&cfg, text).unwrap();
    cfg
}

#[test]
fn parses_dirs_and_sort_flags() {
    let d = tempfile::tempdir().unwrap();
    let cfg = write_cfg(
        d.path(),
        "savefile_directory = \"/data/saves\"\nsavestate_directory = \"/data/states\"\n\
         sort_savefiles_enable = \"true\"\nsort_savestates_enable = \"false\"\n",
    );
    let got = parse_cfg(&cfg, d.path());
    assert_eq!(got.saves_dir.as_deref(), Some("/data/saves".as_ref()));
    assert_eq!(got.states_dir.as_deref(), Some("/data/states".as_ref()));
    assert!(got.sort_saves);
    assert!(!got.sort_states);
}

#[test]
fn colon_is_relative_to_cfg_dir_and_default_or_empty_is_none() {
    let d = tempfile::tempdir().unwrap();
    let cfg = write_cfg(
        d.path(),
        "savefile_directory = \":\\saves\\gba\"\nsavestate_directory = \"default\"\n",
    );
    let got = parse_cfg(&cfg, d.path());
    assert_eq!(got.saves_dir, Some(d.path().join("saves").join("gba")));
    assert_eq!(got.states_dir, None);
    let cfg = write_cfg(d.path(), "savefile_directory = \"\"\n");
    assert_eq!(parse_cfg(&cfg, d.path()), Detected::default());
}

#[test]
fn tilde_expands_and_last_assignment_wins() {
    let d = tempfile::tempdir().unwrap();
    let cfg = write_cfg(
        d.path(),
        "savefile_directory = \"/old\"\nsavefile_directory = \"~/ra/saves\"\n",
    );
    let got = parse_cfg(&cfg, std::path::Path::new("/home/u"));
    assert_eq!(got.saves_dir, Some("/home/u/ra/saves".into()));
}

#[test]
fn missing_file_is_all_unset() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(parse_cfg(&d.path().join("nope.cfg"), d.path()), Detected::default());
}

#[test]
fn linux_detect_reads_xdg_config_home() {
    let d = tempfile::tempdir().unwrap();
    let ra = d.path().join("retroarch");
    fs::create_dir_all(&ra).unwrap();
    write_cfg(&ra, "savefile_directory = \"/s\"\n");
    let env = Env {
        xdg_config_home: Some(OsString::from(d.path())),
        home: "/nonexistent".into(),
        ..Env::default()
    };
    let got = detect_for(Os::Linux, &env, None);
    assert_eq!(got.saves_dir, Some("/s".into()));
    // No cfg anywhere -> nothing detected.
    let env = Env {
        home: d.path().join("empty"),
        ..Env::default()
    };
    assert_eq!(detect_for(Os::Linux, &env, None), Detected::default());
}

#[test]
fn windows_detect_needs_install_folder() {
    let d = tempfile::tempdir().unwrap();
    write_cfg(d.path(), "savestate_directory = \"D:\\\\states\"\n");
    let env = Env::default();
    assert_eq!(detect_for(Os::Windows, &env, None), Detected::default());
    let got = detect_for(Os::Windows, &env, Some(d.path()));
    assert_eq!(got.states_dir, Some("D:\\\\states".into()));
}
