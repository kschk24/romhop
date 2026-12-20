use std::io::Write;

use clap::Args;

use crate::Ctx;

#[derive(Args, Debug)]
pub struct ScanArgs {
    /// Skip confirmation prompts.
    #[arg(long, short = 'y')]
    pub yes: bool,
    /// Accepted for CLI parity; upload is a later phase: print "upload not available yet" when given.
    #[arg(long)]
    pub upload_unmatched: bool,
}

/// Port of cli.scan / `_run_scan` without the upload part and without upload_session recovery.
pub fn run(args: ScanArgs, ctx: &Ctx, out: &mut dyn Write, err: &mut dyn Write) -> anyhow::Result<i32> { todo!("cli-scan") }
