use romhop_core::model::counted;
use std::io::{IsTerminal, Write};

use clap::Args;
use romhop_core::config::{self, Settings};
use romhop_core::connect;
use romhop_core::error::Error;
use romhop_core::local_index::MatchResult;
use romhop_core::mapping_cache::MappingCache;
use romhop_core::platform_names::PlatformNames;
use romhop_core::romm_client::RommClient;
use romhop_core::scan::{apply_scan, preview_scan, run_scan};
use romhop_core::token;

use crate::cmd_download::roms_root_message;
use crate::cmd_upload::{recover_session, upload_unmatched};
use crate::{Ctx, http_error};

#[derive(Args, Debug)]
pub struct ScanArgs {
    /// Skip confirmation prompts.
    #[arg(long, short = 'y')]
    pub yes: bool,
    /// After scanning, upload all resolvable unmatched local games to RomM.
    #[arg(long)]
    pub upload_unmatched: bool,
}

pub fn run(args: ScanArgs, ctx: &Ctx, out: &mut dyn Write, err: &mut dyn Write) -> anyhow::Result<i32> {
    let settings = config::load_settings(&ctx.settings_path);
    let Some(client) = client_for(&settings) else {
        writeln!(err, "Not logged in. Run: romhop login --url <url> --token <rmm_...>")?;
        return Ok(1);
    };
    scan_with_client(args, &settings, &client, ctx, out, err)
}

/// Split from `run` so tests can inject a client.
pub fn scan_with_client(
    args: ScanArgs,
    settings: &Settings,
    client: &RommClient,
    ctx: &Ctx,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<i32> {
    let info = match recover_session(ctx, client) {
        Ok(info) => info,
        Err(e) => return report_error(e, err),
    };
    if info.was_dirty {
        writeln!(out, "Note: previous upload was interrupted — re-run scan to continue.")?;
    }
    let result = match scan(&args, client, settings, ctx, out) {
        Ok(result) => result,
        Err(ScanFailure::Core(e)) => return report_error(e, err),
        Err(ScanFailure::Cli(e)) => return Err(e),
    };
    if result.unmatched.is_empty() {
        return Ok(0);
    }
    if args.upload_unmatched {
        return upload_unmatched(&result.unmatched, settings, client, ctx, args.yes, 0, out, err);
    }
    // Without the flag, only offer the upload on a terminal; `--yes` MUST NOT upload silently.
    if !args.yes && std::io::stdin().is_terminal() {
        let question = format!(
            "Upload {} to RomM now?",
            counted(result.unmatched.len(), "unmatched game")
        );
        if confirm(&question, false, out)? {
            return upload_unmatched(&result.unmatched, settings, client, ctx, false, 0, out, err);
        }
    }
    Ok(0)
}

enum ScanFailure {
    Core(Error),
    Cli(anyhow::Error),
}

impl From<Error> for ScanFailure {
    fn from(e: Error) -> Self {
        ScanFailure::Core(e)
    }
}

impl From<std::io::Error> for ScanFailure {
    fn from(e: std::io::Error) -> Self {
        ScanFailure::Cli(e.into())
    }
}

/// `--yes` runs the core `run_scan` (write without asking). Otherwise preview, ask, then seed.
/// Returns the match result in every non-error case, so the caller can upload the unmatched games even after an abort.
fn scan(
    args: &ScanArgs,
    client: &RommClient,
    settings: &Settings,
    ctx: &Ctx,
    out: &mut dyn Write,
) -> Result<MatchResult, ScanFailure> {
    let mut cache = MappingCache::load(&ctx.mapping_cache_path)?;
    let mut names = PlatformNames::load(ctx.platform_names_path.clone())?;

    if args.yes {
        let result = run_scan(client, &mut cache, &mut names, settings)?;
        write_report(&result, out)?;
        if !result.matched.is_empty() {
            writeln!(
                out,
                "Wrote {} mappings to {}",
                result.matched.len(),
                ctx.mapping_cache_path.display()
            )?;
        }
        return Ok(result);
    }

    let result = preview_scan(client, &mut names, settings)?;
    write_report(&result, out)?;
    if result.matched.is_empty() {
        writeln!(out, "Nothing to map.")?;
        return Ok(result);
    }
    if !confirm(&format!("Write {} mappings?", result.matched.len()), false, out)? {
        writeln!(out, "Aborted; cache unchanged.")?;
        return Ok(result);
    }
    apply_scan(&mut cache, settings, &result)?;
    writeln!(
        out,
        "Wrote {} mappings to {}",
        result.matched.len(),
        ctx.mapping_cache_path.display()
    )?;
    Ok(result)
}

/// Logged-in client from settings + keyring token, `None` when either is missing.
pub(crate) fn client_for(settings: &Settings) -> Option<RommClient> {
    connect::connect(settings, token::get_token).ok()
}

/// Summary line, unmatched games, and basename collisions (the Python `_run_scan` output).
pub fn write_report(result: &MatchResult, out: &mut dyn Write) -> std::io::Result<()> {
    writeln!(
        out,
        "{} matched, {} unmatched, {} basename collisions.",
        result.matched.len(),
        result.unmatched.len(),
        result.collisions.len()
    )?;
    if !result.unmatched.is_empty() {
        writeln!(out, "Unmatched (no RomM rom found — rescan in RomM or rename):")?;
        for game in &result.unmatched {
            writeln!(out, "  {}/{}", game.system, game.game_name)?;
        }
    }
    if !result.collisions.is_empty() {
        writeln!(out, "Collisions (savegames disambiguated by core at sync time):")?;
        for c in &result.collisions {
            writeln!(out, "  {}: roms {:?}", c.basename, c.rom_ids)?;
        }
    }
    Ok(())
}

/// Yes/no prompt with a default for a bare Enter. EOF on stdin counts as no.
pub(crate) fn confirm(question: &str, default: bool, out: &mut dyn Write) -> std::io::Result<bool> {
    confirm_with(question, default, &mut read_stdin_line, out)
}

/// `confirm` with the answer source injected.
pub(crate) fn confirm_with(
    question: &str,
    default: bool,
    read: &mut dyn FnMut() -> std::io::Result<Option<String>>,
    out: &mut dyn Write,
) -> std::io::Result<bool> {
    let hint = if default { "Y/n" } else { "y/N" };
    write!(out, "{question} [{hint}]: ")?;
    out.flush()?;
    let Some(line) = read()? else {
        return Ok(false);
    };
    Ok(match line.trim().to_ascii_lowercase().as_str() {
        "" => default,
        "y" | "yes" => true,
        _ => false,
    })
}

/// `None` at the end of the input.
pub(crate) fn read_stdin_line() -> std::io::Result<Option<String>> {
    let mut line = String::new();
    let read = std::io::stdin().read_line(&mut line)?;
    Ok((read > 0).then_some(line))
}

/// HTTP and network failures become a one-line message and exit 1, like Python `_exit_http`; so does an unusable
/// ROMs folder.
pub(crate) fn report_error(e: Error, err: &mut dyn Write) -> anyhow::Result<i32> {
    let msg = match &e {
        Error::RomsRoot(issue) => roms_root_message(issue),
        _ => match http_error::describe(&e) {
            Some(msg) => msg,
            None => return Err(e.into()),
        },
    };
    writeln!(err, "{msg}")?;
    Ok(1)
}
