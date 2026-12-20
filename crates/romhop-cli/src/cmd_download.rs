use std::io::Write;

use clap::Args;

use crate::Ctx;

#[derive(Args, Debug)]
pub struct DownloadArgs {
    /// Game name(s) (substring match); several = batch.
    #[arg(required = true)]
    pub name: Vec<String>,
}

/// Port of cli.download: roms_root checks (exit 1), login check (`Not logged in...` exit 1), resolve each term via
/// `list_roms(Some(term))` (exact > substring, dedupe by id), then `download_rom` each with progress to `out`.
pub fn run(args: DownloadArgs, ctx: &Ctx, out: &mut dyn Write, err: &mut dyn Write) -> anyhow::Result<i32> { todo!("cli-download") }
