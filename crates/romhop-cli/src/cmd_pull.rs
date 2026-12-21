//! `romhop pull` (port of cli.py `pull`). Restores saves/states from RomM into the local RetroArch layout.
use std::cell::RefCell;
use std::io::{BufRead, Write};
use std::path::Path;
use std::time::SystemTime;

use clap::Args;
use romhop_core::config::{self, Settings};
use romhop_core::mapping_cache::{MappingCache, RomEntry};
use romhop_core::pull::{PullItem, PullOptions, pull_games};
use romhop_core::romm_client::RommClient;
use romhop_core::token;

use crate::{Ctx, http_error};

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

/// Port of cli.pull: name-or-all check (exit 2), login check (exit 1), then `pull_entries` with a stdin prompt for conflicts.
pub fn run(
    args: PullArgs,
    ctx: &Ctx,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<i32> {
    if args.name.is_none() && !args.all {
        writeln!(err, "Name a game or pass --all.")?;
        return Ok(2);
    }
    let settings = config::load_settings(&ctx.settings_path);
    let client = match token::get_token() {
        Some(t) if !settings.romm_url.is_empty() => RommClient::new(&settings.romm_url, &t),
        _ => {
            writeln!(
                err,
                "Not logged in. Run: romhop login --url <url> --token <rmm_...>"
            )?;
            return Ok(1);
        }
    };
    pull_entries(&args, &settings, &client, ctx, out, err, &mut read_yes)
}

/// Pull the cached games selected by `args` (all, or by name). Split from `run` so tests can pass a client pointed at a
/// local fake server and a scripted answer for conflict prompts (`ask_take_remote` -> true = take RomM's version).
#[allow(clippy::too_many_arguments)]
pub fn pull_entries(
    args: &PullArgs,
    settings: &Settings,
    client: &RommClient,
    ctx: &Ctx,
    out: &mut dyn Write,
    err: &mut dyn Write,
    ask_take_remote: &mut dyn FnMut() -> bool,
) -> anyhow::Result<i32> {
    let cache = MappingCache::load(&ctx.mapping_cache_path)?;
    let entries = cache.entries();
    if entries.is_empty() {
        writeln!(err, "No cached games. Run: romhop scan")?;
        return Ok(1);
    }
    let targets = if args.all {
        entries
    } else {
        let Some(name) = args.name.as_deref() else {
            writeln!(err, "Name a game or pass --all.")?;
            return Ok(2);
        };
        match select_entries(name, &entries, err)? {
            Ok(picked) => picked,
            Err(code) => return Ok(code),
        }
    };

    // Callbacks and the summary share `out`/`err`; RefCell lets several closures write to them.
    let out_cell = RefCell::new(out);
    let err_cell = RefCell::new(err);
    let mut opts = PullOptions {
        take_remote: args.remote,
        on_conflict: Some(Box::new(
            |item: &PullItem, _path: &Path, mtime: SystemTime| {
                let mut o = out_cell.borrow_mut();
                let _ = writeln!(
                    o,
                    "{}: local {} vs RomM {}",
                    item.file_name,
                    format_local_minute(mtime),
                    item.remote_updated
                        .as_deref()
                        .map_or_else(|| "None".to_string(), format_remote)
                );
                let _ = write!(o, "Take RomM's version? (n = keep local) [y/N]: ");
                let _ = o.flush();
                drop(o);
                ask_take_remote()
            },
        )),
        on_written: Some(Box::new(|p: &Path| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            let _ = writeln!(out_cell.borrow_mut(), "Pulled {name}");
        })),
        on_error: Some(Box::new(|p: &Path, e: &std::io::Error| {
            let _ = writeln!(
                err_cell.borrow_mut(),
                "Could not write {}: {e}",
                p.display()
            );
        })),
    };
    let result = pull_games(client, &targets, settings, &mut opts);
    drop(opts);
    let out = out_cell.into_inner();
    let err = err_cell.into_inner();

    let summary = match result {
        Ok(summary) => summary,
        Err(e) => {
            let Some(msg) = http_error::describe(&e) else {
                return Err(e.into());
            };
            writeln!(err, "{msg}")?;
            return Ok(1);
        }
    };
    let mut line = format!(
        "Pulled {}, skipped {} (up to date), kept {} local.",
        summary.written, summary.skipped, summary.kept
    );
    if summary.missing > 0 {
        line += &format!(" {} missing on RomM (skipped).", summary.missing);
    }
    if summary.failed > 0 {
        line += &format!(" {} failed.", summary.failed);
    }
    writeln!(out, "{line}")?;
    Ok(0)
}

/// Pick cached entries by game name: exact (case-insensitive) preferred, else unique substring.
/// Ambiguous -> lists the candidates, `Err(2)`. (No interactive picker yet; the Python InquirerPy path is not ported.)
fn select_entries(
    name: &str,
    entries: &[RomEntry],
    err: &mut dyn Write,
) -> anyhow::Result<Result<Vec<RomEntry>, i32>> {
    let needle = name.to_lowercase();
    let matches: Vec<RomEntry> = entries
        .iter()
        .filter(|e| e.game_name.to_lowercase().contains(&needle))
        .cloned()
        .collect();
    if matches.is_empty() {
        writeln!(err, "No cached game matching '{name}'.")?;
        return Ok(Err(1));
    }
    let exact: Vec<RomEntry> = matches
        .iter()
        .filter(|e| e.game_name.to_lowercase() == needle)
        .cloned()
        .collect();
    if exact.len() == 1 {
        return Ok(Ok(exact));
    }
    if matches.len() == 1 {
        return Ok(Ok(matches));
    }
    writeln!(
        err,
        "{} cached games match '{name}'. Be more specific:",
        matches.len()
    )?;
    for e in &matches {
        writeln!(err, "  {}", e.game_name)?;
    }
    Ok(Err(2))
}

/// Default-No prompt on stdin. EOF counts as no.
fn read_yes() -> bool {
    let mut line = String::new();
    match std::io::stdin().lock().read_line(&mut line) {
        Ok(0) | Err(_) => false,
        Ok(_) => matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes"),
    }
}

/// `%Y-%m-%d %H:%M`, same as Python's `f"{dt:%Y-%m-%d %H:%M}"`, in the given offset.
fn format_minute<Tz: chrono::TimeZone>(t: chrono::DateTime<Tz>) -> String
where
    Tz::Offset: std::fmt::Display,
{
    t.format("%Y-%m-%d %H:%M").to_string()
}

/// Local-time wrapper, like Python `datetime.fromtimestamp`.
fn format_local_minute(t: SystemTime) -> String {
    format_minute(chrono::DateTime::<chrono::Local>::from(t))
}

/// RomM `updated_at` (RFC 3339) shown in local time; unparsable input is shown as-is.
fn format_remote(s: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(s)
        .map(|d| format_minute(d.with_timezone(&chrono::Local)))
        .unwrap_or_else(|_| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, TimeZone};

    #[test]
    fn format_minute_uses_given_offset() {
        let utc = chrono::Utc
            .with_ymd_and_hms(2026, 12, 21, 23, 30, 45)
            .unwrap();
        let plus2 = FixedOffset::east_opt(2 * 3600).unwrap();
        assert_eq!(format_minute(utc.with_timezone(&plus2)), "2026-12-22 01:30");
        let minus5 = FixedOffset::west_opt(5 * 3600).unwrap();
        assert_eq!(
            format_minute(utc.with_timezone(&minus5)),
            "2026-12-21 18:30"
        );
    }

    #[test]
    fn format_remote_falls_back_to_raw() {
        assert_eq!(format_remote("not a date"), "not a date");
    }
}
