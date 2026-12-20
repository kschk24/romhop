//! `romhop sync` (port of cli.py `sync`). Stub: replaced by its unit.
use std::io::Write;

use clap::Args;

use crate::Ctx;

#[derive(Args, Debug)]
pub struct SyncArgs {
}

pub fn run(_args: SyncArgs, _ctx: &Ctx, _out: &mut dyn Write, _err: &mut dyn Write) -> anyhow::Result<i32> {
    todo!("cmd-sync")
}
