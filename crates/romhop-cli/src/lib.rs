//! romhop CLI: argument parsing + terminal output only. Logic lives in `romhop-core`.
use std::io::Write;
use std::path::PathBuf;

use clap::{Parser, Subcommand};

pub mod cmd_config;
pub mod cmd_download;
pub mod cmd_login;
pub mod cmd_pull;
pub mod cmd_scan;
pub mod cmd_setup;
pub mod cmd_sync;
pub mod cmd_upload;
pub mod frog;
pub mod http_error;

/// Where the CLI reads/writes state. Tests point these at temp dirs.
#[derive(Debug, Clone)]
pub struct Ctx {
    pub settings_path: PathBuf,
    pub mapping_cache_path: PathBuf,
    pub platform_names_path: PathBuf,
}

impl Ctx {
    /// Real locations from `romhop_core::paths`.
    pub fn from_env() -> Self {
        Ctx {
            settings_path: romhop_core::paths::settings_path(),
            mapping_cache_path: romhop_core::paths::mapping_cache_path(),
            platform_names_path: romhop_core::paths::platform_names_path(),
        }
    }
}

#[derive(Parser, Debug)]
#[command(name = "romhop", version, about = "Sync a RomM library with ES-DE / RetroArch")]
pub struct Cli {
    /// Show detailed log output
    #[arg(short, long, global = true)]
    pub verbose: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Ask for the RomM URL, the API token and your local folders
    Setup,
    Login(cmd_login::LoginArgs),
    Download(cmd_download::DownloadArgs),
    Scan(cmd_scan::ScanArgs),
    Sync(cmd_sync::SyncArgs),
    Pull(cmd_pull::PullArgs),
    Upload(cmd_upload::UploadArgs),
    #[command(subcommand)]
    Config(cmd_config::ConfigCmd),
}

/// Run a parsed command; returns the process exit code.
pub fn run(cli: Cli, ctx: &Ctx, out: &mut dyn Write, err: &mut dyn Write) -> anyhow::Result<i32> {
    match cli.command {
        Command::Setup => cmd_setup::run(ctx, out, err),
        Command::Login(a) => cmd_login::run(a, ctx, out, err),
        Command::Download(a) => cmd_download::run(a, ctx, out, err),
        Command::Scan(a) => cmd_scan::run(a, ctx, out, err),
        Command::Sync(a) => cmd_sync::run(a, ctx, out, err),
        Command::Pull(a) => cmd_pull::run(a, ctx, out, err),
        Command::Upload(a) => cmd_upload::run(a, ctx, out, err),
        Command::Config(c) => cmd_config::run(c, ctx, out, err),
    }
}
