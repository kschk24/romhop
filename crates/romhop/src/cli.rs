//! The command line, for both programs.
use clap::Parser as _;

/// Diagnostic log for this process; panics go into it too.
pub fn init_log(ctx: &romhop_cli::Ctx, verbose: bool, mode: &str) {
    let settings = romhop_core::config::load_settings(&ctx.settings_path);
    romhop_core::diag::init(&romhop_core::paths::log_dir(), &settings, verbose);
    log::info!("romhop {} {mode} started", env!("CARGO_PKG_VERSION"));
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("{info}");
        default(info);
    }));
}

/// Run the command in `args` (without the program name) and exit with its code.
pub fn main(args: &[String]) -> ! {
    {
        use clap::CommandFactory as _;
        use std::io::IsTerminal as _;
        if let Some(cmd) = romhop_cli::frog::help_target(romhop_cli::Cli::command(), args)
            && romhop_cli::frog::print_help_with_frog(
                &cmd,
                std::io::stdout().is_terminal(),
                romhop_cli::frog::terminal_width(),
                &mut std::io::stdout(),
            )
        {
            std::process::exit(0);
        }
    }
    // Not the file name: help would say `romhop.com`.
    let name = std::iter::once("romhop");
    let cli = romhop_cli::Cli::parse_from(name.chain(args.iter().map(String::as_str)));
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
