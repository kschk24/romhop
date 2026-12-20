//! `romhop pull` (port of cli.py `pull`). Stub: replaced by its unit.
use std::io::Write;

use clap::Args;

use crate::Ctx;

#[derive(Args, Debug)]
pub struct PullArgs {
    /// Game name (omit and use --all for everything).
    pub name: Option<String>,
    /// Pull every cached game.
    #[arg(short = 'a', long = "all")]
    pub all: bool,
    /// On conflict, always take RomM's version (no prompt).
    #[arg(long)]
    pub remote: bool,
}

pub fn run(_args: PullArgs, _ctx: &Ctx, _out: &mut dyn Write, _err: &mut dyn Write) -> anyhow::Result<i32> {
    todo!("cmd-pull")
}
