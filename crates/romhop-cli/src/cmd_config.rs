use std::io::Write;

use clap::Subcommand;
use romhop_core::config::{self, Settings};
use romhop_core::model::Overrides;

use crate::Ctx;

#[derive(Subcommand, Debug)]
pub enum ConfigCmd {
    /// Print the settings file location.
    Path,
    /// Print all current settings in INI format.
    Show,
    /// Set one setting. Paths accept ~ expansion.
    Set { key: String, value: String },
    /// Map a RomM platform slug to an ES-DE system dir; empty system removes the override.
    SetPlatform {
        slug: String,
        #[arg(default_value = "")]
        system: String,
    },
    /// Map a RetroArch core folder name to an ES-DE system dir; empty system removes the override.
    SetCore {
        core: String,
        #[arg(default_value = "")]
        system: String,
    },
}

/// Keys `config set` accepts (same set and order as Python `_PATH_KEYS`/`_STR_KEYS`/`_FLOAT_KEYS`).
const PATH_KEYS: &[&str] = &["roms_root", "saves_dir", "states_dir"];
const STR_KEYS: &[&str] = &["romm_url"];
const FLOAT_KEYS: &[&str] = &["sync_delay_seconds"];

/// Output text and exit codes identical to Python (`Set k = v`, unknown key / bad float -> stderr + exit 2).
pub fn run(
    cmd: ConfigCmd,
    ctx: &Ctx,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<i32> {
    match cmd {
        ConfigCmd::Path => {
            writeln!(out, "{}", ctx.settings_path.display())?;
            Ok(0)
        }
        ConfigCmd::Show => {
            let settings = config::load_settings(&ctx.settings_path);
            writeln!(out, "{}", config::format_ini(&settings))?;
            Ok(0)
        }
        ConfigCmd::Set { key, value } => set(&key, &value, ctx, out, err),
        ConfigCmd::SetPlatform { slug, system } => {
            let mut settings = config::load_settings(&ctx.settings_path);
            edit_override(&mut settings.platform_overrides, slug, system);
            config::save_settings(&settings, &ctx.settings_path)?;
            writeln!(
                out,
                "platform_overrides = {}",
                py_dict(&settings.platform_overrides)
            )?;
            Ok(0)
        }
        ConfigCmd::SetCore { core, system } => {
            let mut settings = config::load_settings(&ctx.settings_path);
            edit_override(&mut settings.core_overrides, core, system);
            config::save_settings(&settings, &ctx.settings_path)?;
            writeln!(
                out,
                "core_overrides = {}",
                py_dict(&settings.core_overrides)
            )?;
            Ok(0)
        }
    }
}

fn set(
    key: &str,
    value: &str,
    ctx: &Ctx,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<i32> {
    let settable = PATH_KEYS.contains(&key) || STR_KEYS.contains(&key) || FLOAT_KEYS.contains(&key);
    if !settable {
        let allowed: Vec<&str> = PATH_KEYS
            .iter()
            .chain(STR_KEYS)
            .chain(FLOAT_KEYS)
            .copied()
            .collect();
        writeln!(
            err,
            "Unknown setting '{key}'. Settable: {}",
            allowed.join(", ")
        )?;
        return Ok(2);
    }
    if FLOAT_KEYS.contains(&key) && value.trim().parse::<f64>().is_err() {
        writeln!(err, "{key} must be a number, got {}", py_repr(value))?;
        return Ok(2);
    }
    let mut settings = config::load_settings(&ctx.settings_path);
    config::set_value(&mut settings, key, value)?;
    config::save_settings(&settings, &ctx.settings_path)?;
    writeln!(out, "Set {key} = {}", display_value(&settings, key))?;
    Ok(0)
}

/// Empty `system` removes the override, as in Python (`if system:` / `pop`).
fn edit_override(map: &mut Overrides, key: String, system: String) {
    if system.is_empty() {
        map.remove(&key);
    } else {
        map.insert(key, system);
    }
}

/// The value as Python's `str()`/`print` shows it for a settable key.
fn display_value(settings: &Settings, key: &str) -> String {
    match key {
        "roms_root" => settings.roms_root.display().to_string(),
        "saves_dir" => settings.saves_dir.display().to_string(),
        "states_dir" => settings.states_dir.display().to_string(),
        "romm_url" => settings.romm_url.clone(),
        // `{:?}` keeps the trailing `.0` Python prints for whole floats.
        "sync_delay_seconds" => format!("{:?}", settings.sync_delay_seconds),
        _ => String::new(),
    }
}

/// Python `repr(dict)` of a str->str map, e.g. `{'gba': 'gba'}`.
fn py_dict(map: &Overrides) -> String {
    let items: Vec<String> = map
        .iter()
        .map(|(k, v)| format!("{}: {}", py_repr(k), py_repr(v)))
        .collect();
    format!("{{{}}}", items.join(", "))
}

/// Python `repr(str)`: single quotes unless the text holds `'` and no `"`.
fn py_repr(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}
