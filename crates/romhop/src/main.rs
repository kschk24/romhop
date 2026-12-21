use clap::Parser as _;

fn main() {
    // `romhop gui [--fake]` launches the window; everything else is the CLI.
    #[cfg(target_os = "linux")]
    let args: Vec<String> = std::env::args().collect();
    #[cfg(target_os = "linux")]
    if args.get(1).map(String::as_str) == Some("gui") {
        romhop_gui::run(romhop_gui_services(args.iter().any(|a| a == "--fake")));
        return;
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
