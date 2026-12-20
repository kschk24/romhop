use std::io::Write;

use clap::Args;
use romhop_core::config;
use romhop_core::error::Result as CoreResult;
use romhop_core::token;

use crate::Ctx;

#[derive(Args, Debug)]
pub struct LoginArgs {
    #[arg(long)]
    pub url: String,
    #[arg(long)]
    pub token: String,
}

/// Store token first (keyring), then url in settings; print `Saved RomM URL <url> and token.`
pub fn run(
    args: LoginArgs,
    ctx: &Ctx,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<i32> {
    login_with(args, ctx, token::set_token, out, err)
}

/// `run` with the token store injected, so tests never touch the real keyring.
/// A failing store leaves the settings file untouched (no partial state).
pub fn login_with(
    args: LoginArgs,
    ctx: &Ctx,
    store_token: impl FnOnce(&str) -> CoreResult<()>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<i32> {
    if let Err(e) = store_token(&args.token) {
        writeln!(err, "Could not store token: {e}")?;
        return Ok(1);
    }
    let mut settings = config::load_settings(&ctx.settings_path);
    settings.romm_url = args.url.clone();
    if let Err(e) = config::save_settings(&settings, &ctx.settings_path) {
        writeln!(err, "Could not save settings: {e}")?;
        return Ok(1);
    }
    writeln!(out, "Saved RomM URL {} and token.", args.url)?;
    Ok(0)
}
