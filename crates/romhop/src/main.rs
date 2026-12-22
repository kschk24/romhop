use clap::Parser as _;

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
    // `romhop gui [--fake] [--tray]` launches the window (`--tray`: start hidden); everything else is the CLI.
    #[cfg(target_os = "linux")]
    let args: Vec<String> = std::env::args().collect();
    #[cfg(target_os = "linux")]
    if args.get(1).map(String::as_str) == Some("gui") {
        let has = |flag: &str| args.iter().skip(2).any(|a| a == flag);
        init_log(&romhop_cli::Ctx::from_env(), has("--verbose") || has("-v"), "gui");
        romhop_gui::run_with(romhop_gui_services(has("--fake")), has("--tray"));
        return;
    }
    {
        use clap::CommandFactory as _;
        use std::io::IsTerminal as _;
        let args: Vec<String> = std::env::args().skip(1).collect();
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
