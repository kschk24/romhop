//! `romhop upload` (port of cli.py `upload`). Stub: replaced by its unit.
use std::io::Write;

use clap::Args;

use crate::Ctx;

#[derive(Args, Debug)]
pub struct UploadArgs {
    /// Game name(s) (substring match against local unmatched games).
    pub name: Vec<String>,
    /// Filter to ES-DE system dir (repeatable, case-insensitive exact match).
    #[arg(short = 'p', long = "platform")]
    pub platform: Vec<String>,
    /// Non-interactive: upload all resolvable.
    #[arg(short = 'y', long = "yes")]
    pub yes: bool,
}

pub fn run(_args: UploadArgs, _ctx: &Ctx, _out: &mut dyn Write, _err: &mut dyn Write) -> anyhow::Result<i32> {
    todo!("cmd-upload")
}
