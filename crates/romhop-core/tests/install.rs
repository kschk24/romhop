// The installer is for the Linux AppImage; its tests create symlinks.
#![cfg(unix)]

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use romhop_core::install::{
    Installed, Uninstall, bundle_dir, clean_library_path, cli_link, desktop_files, install, install_dir,
};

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

/// A mounted AppImage's program folder.
fn bundle(root: &Path, version: &str) -> PathBuf {
    let dir = root.join(format!("mount-{version}/usr/bin/romhop"));
    put(&dir.join("romhop"));
    fs::write(dir.join("romhop"), version).unwrap();
    dir
}

#[test]
fn first_install_copies_the_program_and_adds_link_and_entries() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");

    let done = install(&home, &bundle(tmp.path(), "1")).unwrap();

    assert_eq!(done, Installed::Fresh);
    let launcher = install_dir(&home).join("romhop");
    assert_eq!(fs::read_to_string(&launcher).unwrap(), "1");
    assert_eq!(fs::read_link(cli_link(&home)).unwrap(), launcher);
    let files = desktop_files(&home);
    let (menu, uninstall) = (&files[0], &files[1]);
    let exec = format!("Exec={}\n", launcher.display());
    assert!(fs::read_to_string(menu).unwrap().contains(&exec));
    let exec = format!("Exec={} --uninstall\n", launcher.display());
    assert!(fs::read_to_string(uninstall).unwrap().contains(&exec));
}

#[test]
fn upgrade_replaces_the_whole_folder_and_rewrites_entries() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    // v0.1.4: a PyInstaller folder and a command that points somewhere else.
    put(&install_dir(&home).join("romhop"));
    put(&install_dir(&home).join("_internal/lib.so"));
    put(&cli_link(&home));
    let menu = &desktop_files(&home)[0];
    put(menu);

    let done = install(&home, &bundle(tmp.path(), "2")).unwrap();

    assert_eq!(done, Installed::Upgrade);
    assert_eq!(fs::read_to_string(cli_link(&home)).unwrap(), "2");
    assert!(!install_dir(&home).join("_internal").exists());
    assert!(fs::read_to_string(menu).unwrap().contains("[Desktop Entry]"));
    let left: Vec<_> = fs::read_dir(home.join(".local/lib")).unwrap().collect();
    assert_eq!(left.len(), 1, "temporary folders are gone: {left:?}");
}

#[test]
fn failed_copy_leaves_the_old_install() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    put(&install_dir(&home).join("romhop"));

    assert!(install(&home, &tmp.path().join("missing")).is_err());

    assert_eq!(fs::read_to_string(install_dir(&home).join("romhop")).unwrap(), "x");
}

#[test]
fn exec_path_with_a_space_is_quoted() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("a home");

    install(&home, &bundle(tmp.path(), "1")).unwrap();

    let menu = &desktop_files(&home)[0];
    let exec = format!("Exec=\"{}\"\n", install_dir(&home).join("romhop").display());
    assert!(fs::read_to_string(menu).unwrap().contains(&exec));
}

#[test]
fn only_the_appimage_layout_is_a_bundle() {
    let ok = Path::new("/tmp/.mount_x/usr/bin/romhop/romhop");
    assert_eq!(bundle_dir(ok), ok.parent());
    assert_eq!(bundle_dir(Path::new("/repo/target/debug/romhop")), None);
}

#[test]
fn icons_of_every_design_size_are_installed_and_uninstalled() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let design = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design");
    let hicolor = home.join(".local/share/icons/hicolor");
    let icons: Vec<_> = [16, 32, 48, 64, 128, 256]
        .map(|n| (format!("{n}.png"), hicolor.join(format!("{n}x{n}/apps/romhop.png"))))
        .into_iter()
        .chain([("icon.svg".to_owned(), hicolor.join("scalable/apps/romhop.svg"))])
        .collect();

    install(&home, &bundle(tmp.path(), "1")).unwrap();
    for (source, installed) in &icons {
        assert_eq!(fs::read(installed).ok(), fs::read(design.join(source)).ok(), "{source}");
    }

    let job = Uninstall {
        home: home.clone(),
        autostart_entry: home.join(".config/autostart/romhop.desktop"),
        user_dirs: vec![],
        keep: vec![],
    };
    job.run(false).unwrap();
    assert!(icons.iter().all(|(_, installed)| !installed.exists()));
}
