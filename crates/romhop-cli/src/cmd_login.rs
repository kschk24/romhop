use std::io::Write;

use clap::Args;
use romhop_core::config;
use romhop_core::connect::save_connection;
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

/// Exit code 1 when the token was not stored: nothing after this command could use it.
pub fn run(args: LoginArgs, ctx: &Ctx, out: &mut dyn Write, err: &mut dyn Write) -> anyhow::Result<i32> {
    login_with(args, ctx, token::set_token, out, err)
}

/// `command` is what to run again.
pub(crate) fn warn_token_not_stored(why: &str, command: &str, err: &mut dyn Write) -> std::io::Result<()> {
    writeln!(
        err,
        "Warning: could not store the token ({why}). It is not kept after this command. \
         Start a keyring service (GNOME Keyring, KWallet) and run {command} again."
    )
}

/// `run` with the token store injected, so tests never touch the real keyring.
pub fn login_with(
    args: LoginArgs,
    ctx: &Ctx,
    store_token: impl FnOnce(&str) -> CoreResult<()>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<i32> {
    let mut settings = config::load_settings(&ctx.settings_path);
    settings.romm_url = args.url.clone();
    match save_connection(&settings, &ctx.settings_path, Some(&args.token), store_token) {
        Ok(None) => {}
        Ok(Some(why)) => {
            writeln!(out, "Saved RomM URL {}.", args.url)?;
            warn_token_not_stored(&why, "login", err)?;
            return Ok(1);
        }
        Err(e) => {
            writeln!(err, "Could not save settings: {e}")?;
            return Ok(1);
        }
    }
    writeln!(out, "Saved RomM URL {} and token.", args.url)?;
    Ok(0)
}
