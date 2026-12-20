use clap::Parser as _;

fn main() {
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
