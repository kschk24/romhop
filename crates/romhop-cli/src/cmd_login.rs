use std::io::Write;

use clap::Args;

use crate::Ctx;

#[derive(Args, Debug)]
pub struct LoginArgs {
    #[arg(long)]
    pub url: String,
    #[arg(long)]
    pub token: String,
}

/// Store token first (keyring), then url in settings; print `Saved RomM URL <url> and token.`
pub fn run(args: LoginArgs, ctx: &Ctx, out: &mut dyn Write, err: &mut dyn Write) -> anyhow::Result<i32> { todo!("cli-login") }
