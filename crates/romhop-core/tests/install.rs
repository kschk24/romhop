use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use romhop_core::install::{Uninstall, clean_library_path, cli_link, desktop_files, install_dir};

fn put(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "x").unwrap();
}

/// An installed copy with settings, a ROM and a save.
fn installed(home: &Path) -> Uninstall {
    let config = home.join(".config/romhop");
    let autostart = home.join(".config/autostart/romhop.desktop");
    put(&install_dir(home).join("romhop"));
    for file in desktop_files(home)
        .iter()
        .chain([&autostart, &config.join("settings.ini")])
    {
        put(file);
    }
    put(&home.join("ROMs/snes/game.sfc"));
    put(&home.join("saves/game.srm"));
    fs::create_dir_all(cli_link(home).parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(install_dir(home).join("romhop"), cli_link(home)).unwrap();
    Uninstall {
        home: home.to_owned(),
        autostart_entry: autostart,
        user_dirs: vec![config],
        keep: vec![home.join("ROMs"), home.join("saves"), PathBuf::new()],
    }
}

fn user_files_exist(home: &Path) -> bool {
    home.join("ROMs/snes/game.sfc").is_file() && home.join("saves/game.srm").is_file()
}

#[test]
fn uninstall_removes_the_app_and_keeps_settings_unless_purged() {
    for purge in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let job = installed(home);
        job.run(purge).unwrap();
        assert!(!install_dir(home).exists());
        assert!(!cli_link(home).is_symlink());
        assert!(desktop_files(home).iter().all(|f| !f.exists()));
        assert!(!job.autostart_entry.exists());
        assert_eq!(job.user_dirs[0].exists(), !purge);
        assert!(user_files_exist(home));
        // A second run has nothing to do and succeeds.
        job.run(purge).unwrap();
    }
}

#[test]
fn uninstall_keeps_a_folder_that_holds_roms_or_saves() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let mut job = installed(home);
    let nested = job.user_dirs[0].join("roms");
    put(&nested.join("game.sfc"));
    job.keep = vec![nested.clone()];
    job.run(true).unwrap();
    assert!(nested.join("game.sfc").is_file());
}

#[test]
fn uninstall_leaves_a_command_that_is_not_ours() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let job = installed(home);
    fs::remove_file(cli_link(home)).unwrap();
    put(&cli_link(home));
    job.run(false).unwrap();
    assert!(cli_link(home).is_file());
}

#[test]
fn library_path_loses_only_entries_inside_the_install_folder() {
    let dir = Path::new("/home/me/.local/lib/romhop");
    let clean = |v: &str| clean_library_path(OsStr::new(v), dir);
    assert_eq!(clean("/opt/lib:/usr/lib"), None);
    assert_eq!(clean("/home/me/.local/lib/romhop-extra"), None);
    assert_eq!(
        clean("/home/me/.local/lib/romhop/_internal:/opt/lib"),
        Some("/opt/lib".into())
    );
    assert_eq!(clean("/home/me/.local/lib/romhop/_internal"), Some("".into()));
}
