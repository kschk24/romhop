//! `--appimage-bootstrap` and `--uninstall`: pick the folders and ask; `romhop_core::install` does the work.
use std::io::{BufRead as _, IsTerminal as _, Write as _};
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::rc::Rc;

use romhop_core::config::{self, expanduser};
use romhop_core::install::{self, Installed, Uninstall};
use romhop_core::paths;
use romhop_gui::platform::autostart_linux::{autostart_dir, entry_path};

/// The exit code. Nothing is touched unless the GUI of this version starts on this system. A first
/// install then starts the app; an upgrade must not (v0.1.4 restarts it itself).
pub fn bootstrap() -> i32 {
    match try_bootstrap() {
        Ok(()) => 0,
        Err(reason) => {
            log::error!("install: {reason}");
            eprintln!("romhop: not installed: {reason}");
            1
        }
    }
}

fn try_bootstrap() -> Result<(), String> {
    let home = std::env::home_dir().ok_or("no home folder")?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let bundle = install::bundle_dir(&exe).ok_or("this is not the AppImage installer")?;
    romhop_gui::startup::smoke()?;
    match install::install(&home, bundle).map_err(|e| e.to_string())? {
        Installed::Upgrade => log::info!("upgraded"),
        Installed::Fresh => {
            log::info!("installed");
            // Installed all the same: the menu entry starts it.
            if let Err(e) = start(&install::install_dir(&home).join("romhop")) {
                log::warn!("installed, but not started: {e}");
                eprintln!("romhop: installed, but not started: {e}");
            }
        }
    }
    Ok(())
}

/// Detached, without the AppImage's variables: it outlives the installer.
fn start(launcher: &Path) -> std::io::Result<()> {
    let mut command = Command::new(launcher);
    for name in ["APPDIR", "APPIMAGE", "ARGV0", "OWD"] {
        command.env_remove(name);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(drop)
}

/// The exit code. No diagnostic log here: it would recreate the folders being removed.
pub fn uninstall() -> i32 {
    let Some(home) = std::env::home_dir() else {
        eprintln!("romhop: no home folder; nothing removed");
        return 1;
    };
    let settings = config::load_settings(&paths::settings_path());
    let log_dir = paths::log_dir();
    let job = Uninstall {
        home,
        autostart_entry: entry_path(&autostart_dir()),
        user_dirs: vec![
            paths::config_dir(),
            paths::data_dir(),
            paths::cache_dir(),
            // `<state>/romhop/log`: take the `romhop` folder with it.
            log_dir.parent().map_or(log_dir.clone(), Into::into),
        ],
        keep: [&settings.roms_root, &settings.saves_dir, &settings.states_dir]
            .map(|p| expanduser(p))
            .into(),
    };
    let remove = move |purge| job.run(purge).map_err(|e| e.to_string());

    // The menu entry has no terminal (`Terminal=false`), so it gets a window.
    if std::io::stdin().is_terminal() {
        print!("Also delete romhop's settings and cache? [y/N] ");
        let _ = std::io::stdout().flush();
        let mut answer = String::new();
        // No answer (Ctrl-D, read error) keeps the settings.
        let _ = std::io::stdin().lock().read_line(&mut answer);
        let purge = matches!(answer.trim(), "y" | "Y" | "yes");
        return report(remove(purge));
    }
    let remove = Rc::new(remove);
    match romhop_gui::startup::uninstall_dialog(settings.theme, settings.theme_mode, remove.clone()) {
        Ok(Some(result)) => report(result),
        // Cancelled.
        Ok(None) => 0,
        Err(reason) => {
            eprintln!("romhop: {reason}; keeping settings and cache");
            report(remove(false))
        }
    }
}

fn report(result: Result<(), String>) -> i32 {
    match result {
        Ok(()) => {
            println!("romhop uninstalled; ROMs and saves were left untouched");
            0
        }
        Err(e) => {
            eprintln!("romhop: {e}");
            1
        }
    }
}
