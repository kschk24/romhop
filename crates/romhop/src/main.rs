use clap::Parser as _;

fn main() {
    // `romhop gui [--fake] [--tray]` launches the window (`--tray`: start hidden); everything else is the CLI.
    #[cfg(target_os = "linux")]
    let args: Vec<String> = std::env::args().collect();
    #[cfg(target_os = "linux")]
    if args.get(1).map(String::as_str) == Some("gui") {
        let has = |flag: &str| args.iter().skip(2).any(|a| a == flag);
        romhop_gui::run_with(romhop_gui_services(has("--fake")), has("--tray"));
        return;
    }
    if top_level_help_requested(std::env::args().skip(1)) {
        use clap::CommandFactory as _;
        use std::io::IsTerminal as _;
        let body = romhop_cli::Cli::command().render_help().to_string();
        if romhop_cli::frog::print_help_with_frog(&body, std::io::stdout().is_terminal(), &mut std::io::stdout()) {
            return;
        }
    }
    let cli = romhop_cli::Cli::parse();
    let ctx = romhop_cli::Ctx::from_env();
    let code = match romhop_cli::run(cli, &ctx, &mut std::io::stdout(), &mut std::io::stderr()) {
        Ok(code) => code,
        Err(e) => {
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

/// Exactly `romhop --help` / `-h` (subcommand help stays plain clap).
fn top_level_help_requested(mut args: impl Iterator<Item = String>) -> bool {
    matches!((args.next().as_deref(), args.next()), (Some("--help" | "-h"), None))
}
