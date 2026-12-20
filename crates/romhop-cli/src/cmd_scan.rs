use std::io::{BufRead, Write};

use clap::Args;
use romhop_core::config::{self, Settings};
use romhop_core::error::Error;
use romhop_core::local_index::{index_local_library, match_to_roms, MatchResult};
use romhop_core::mapping_cache::{seed_entry, MappingCache};
use romhop_core::platform_names::PlatformNames;
use romhop_core::romm_client::RommClient;
use romhop_core::scan::run_scan;
use romhop_core::token;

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
pub fn run(args: ScanArgs, ctx: &Ctx, out: &mut dyn Write, err: &mut dyn Write) -> anyhow::Result<i32> {
    if args.upload_unmatched {
        writeln!(err, "upload not available yet")?;
    }
    let settings = config::load_settings(&ctx.settings_path);
    if !config::roms_root_configured(&settings) {
        writeln!(err, "ROMs folder not set. Run: romhop setup  (or: romhop config set roms_root <path>)")?;
        return Ok(1);
    }
    let Some(client) = client_for(&settings) else {
        writeln!(err, "Not logged in. Run: romhop login --url <url> --token <rmm_...>")?;
        return Ok(1);
    };
    match scan(&args, &client, &settings, ctx, out) {
        Ok(()) => Ok(0),
        Err(ScanFailure::Core(e)) => report_error(e, err),
        Err(ScanFailure::Cli(e)) => Err(e),
    }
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
fn scan(
    args: &ScanArgs,
    client: &RommClient,
    settings: &Settings,
    ctx: &Ctx,
    out: &mut dyn Write,
) -> Result<(), ScanFailure> {
    let mut cache = MappingCache::load(&ctx.mapping_cache_path)?;
    let mut names = PlatformNames::load(ctx.platform_names_path.clone())?;

    if args.yes {
        let result = run_scan(client, &mut cache, &mut names, settings)?;
        write_report(&result, out)?;
        if !result.matched.is_empty() {
            writeln!(out, "Wrote {} mappings to {}", result.matched.len(), ctx.mapping_cache_path.display())?;
        }
        return Ok(());
    }

    let roms = client.list_roms(None)?;
    names.update_from_roms(&roms);
    names.save()?;
    let locals = index_local_library(&settings.roms_root, &settings.platform_overrides, None);
    let result = match_to_roms(&locals, &roms, &settings.platform_overrides);
    write_report(&result, out)?;
    if result.matched.is_empty() {
        writeln!(out, "Nothing to map.")?;
        return Ok(());
    }
    if !confirm(&format!("Write {} mappings?", result.matched.len()), out)? {
        writeln!(out, "Aborted; cache unchanged.")?;
        return Ok(());
    }
    for (local, rom) in &result.matched {
        cache.add(seed_entry(rom.id, &local.system, &rom.fs_name_no_ext, &local.file_names));
    }
    cache.save()?;
    writeln!(out, "Wrote {} mappings to {}", result.matched.len(), ctx.mapping_cache_path.display())?;
    Ok(())
}

/// Client from settings + keyring token. Checks the URL first so an unconfigured setup never touches the keyring.
fn client_for(settings: &Settings) -> Option<RommClient> {
    if settings.romm_url.is_empty() {
        return None;
    }
    let tok = token::get_token()?;
    Some(RommClient::new(&settings.romm_url, &tok))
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
        writeln!(out, "Collisions (saves disambiguated by core at sync time):")?;
        for c in &result.collisions {
            writeln!(out, "  {}: roms {:?}", c.basename, c.rom_ids)?;
        }
    }
    Ok(())
}

/// Default-No prompt. EOF on stdin counts as no.
fn confirm(question: &str, out: &mut dyn Write) -> std::io::Result<bool> {
    write!(out, "{question} [y/N]: ")?;
    out.flush()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    Ok(matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes"))
}

/// HTTP and network failures become a one-line message and exit 1, like Python `_exit_http`.
fn report_error(e: Error, err: &mut dyn Write) -> anyhow::Result<i32> {
    let msg = match &e {
        Error::Http { status: status @ (401 | 403), .. } => format!(
            "RomM rejected the request ({status}). The API token is invalid or lacks scope \
             (needs roms.read + assets.read/write). Re-run `romhop login` with a valid token."
        ),
        Error::Http { status, .. } => format!("RomM returned HTTP {status}."),
        Error::Network(detail) => format!("Could not reach RomM: {detail}"),
        _ => return Err(e.into()),
    };
    writeln!(err, "{msg}")?;
    Ok(1)
}
