//! The installed program: the GUI, and on Linux the command line too. On Windows [`console`](../console.rs)
//! is the command line, since a GUI program there has no terminal.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod cli;
#[cfg(target_os = "linux")]
mod installed;
mod startup;

use startup::Startup;

fn main() {
    #[cfg(target_os = "linux")]
    drop_bundled_library_path();
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    match startup::route(&args) {
        Startup::Gui { tray, fake, verbose } => {
            cli::init_log(&romhop_cli::Ctx::from_env(), verbose, "gui");
            #[cfg(windows)]
            romhop_core::install::remove_old_version();
            romhop_gui::run_with(romhop_gui_services(fake), tray);
            return;
        }
        Startup::SmokeExit => std::process::exit(smoke_exit()),
        #[cfg(target_os = "linux")]
        Startup::Uninstall => std::process::exit(installed::uninstall()),
        #[cfg(target_os = "linux")]
        Startup::AppImageBootstrap => {
            cli::init_log(&romhop_cli::Ctx::from_env(), false, "install");
            std::process::exit(installed::bootstrap());
        }
        Startup::Cli => {}
    }
    cli::main(&args);
}

/// Services for `romhop gui`: core-backed (real settings, keyring token, RomM) by default;
/// `--fake` swaps in the in-memory fakes (no network, no disk).
fn romhop_gui_services(fake: bool) -> romhop_ui_model::AppServices {
    if fake {
        romhop_ui_model::fakes::Fakes::new().services()
    } else {
        romhop_ui_model::real::services()
    }
}

/// v0.1.4 hands its own `LD_LIBRARY_PATH` on. The loader read it before `main`, so dropping the
/// entries takes a fresh start of the program.
#[cfg(target_os = "linux")]
fn drop_bundled_library_path() {
    use std::os::unix::process::CommandExt as _;

    const VAR: &str = "LD_LIBRARY_PATH";
    let Some(value) = std::env::var_os(VAR) else { return };
    let Some(home) = std::env::home_dir() else { return };
    let install_dir = romhop_core::install::install_dir(&home);
    let Some(clean) = romhop_core::install::clean_library_path(&value, &install_dir) else {
        return;
    };
    let Ok(exe) = std::env::current_exe() else { return };
    let mut command = std::process::Command::new(exe);
    command.args(std::env::args_os().skip(1));
    match clean.is_empty() {
        true => command.env_remove(VAR),
        false => command.env(VAR, clean),
    };
    // Returns only on failure; carrying on with the old value is better than not starting.
    eprintln!("romhop: cannot restart without the old {VAR}: {}", command.exec());
}

/// `--smoke-exit`: 0 when the GUI stack starts, else 1 and the reason.
fn smoke_exit() -> i32 {
    cli::init_log(&romhop_cli::Ctx::from_env(), false, "smoke");
    match romhop_gui::startup::smoke() {
        Ok(()) => {
            println!("romhop smoke ok");
            0
        }
        Err(reason) => {
            log::error!("smoke: {reason}");
            eprintln!("romhop: {reason}");
            1
        }
    }
}
