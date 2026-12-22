use clap::Parser as _;

#[cfg(target_os = "linux")]
mod installed;
#[cfg(target_os = "linux")]
mod startup;

#[cfg(target_os = "linux")]
use startup::Startup;

/// Diagnostic log for this process; panics go into it too.
fn init_log(ctx: &romhop_cli::Ctx, verbose: bool, mode: &str) {
    let settings = romhop_core::config::load_settings(&ctx.settings_path);
    romhop_core::diag::init(&romhop_core::paths::log_dir(), &settings, verbose);
    log::info!("romhop {} {mode} started", env!("CARGO_PKG_VERSION"));
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("{info}");
        default(info);
    }));
}

fn main() {
    #[cfg(target_os = "linux")]
    drop_bundled_library_path();
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    #[cfg(target_os = "linux")]
    match startup::route(&args) {
        Startup::Gui { tray, fake, verbose } => {
            init_log(&romhop_cli::Ctx::from_env(), verbose, "gui");
            romhop_gui::run_with(romhop_gui_services(fake), tray);
            return;
        }
        Startup::SmokeExit => std::process::exit(smoke_exit()),
        Startup::Uninstall => std::process::exit(installed::uninstall()),
        Startup::AppImageBootstrap => {
            init_log(&romhop_cli::Ctx::from_env(), false, "install");
            std::process::exit(installed::bootstrap());
        }
        Startup::Cli => {}
    }
    {
        use clap::CommandFactory as _;
        use std::io::IsTerminal as _;
        if let Some(cmd) = romhop_cli::frog::help_target(romhop_cli::Cli::command(), &args)
            && romhop_cli::frog::print_help_with_frog(
                &cmd,
                std::io::stdout().is_terminal(),
                romhop_cli::frog::terminal_width(),
                &mut std::io::stdout(),
            )
        {
            return;
        }
    }
    let cli = romhop_cli::Cli::parse();
    let ctx = romhop_cli::Ctx::from_env();
    init_log(&ctx, cli.verbose, "cli");
    let code = match romhop_cli::run(cli, &ctx, &mut std::io::stdout(), &mut std::io::stderr()) {
        Ok(code) => code,
        Err(e) => {
            log::error!("{e:#}");
            eprintln!("{e:#}");
            1
        }
    };
    std::process::exit(code);
}

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
/// `--smoke-exit`: 0 when the GUI stack starts, else 1 and the reason.
fn smoke_exit() -> i32 {
    init_log(&romhop_cli::Ctx::from_env(), false, "smoke");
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
