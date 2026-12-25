//! `romhop setup`: asks for the RomM login and the local folders. Questions and saved values match v0.1.4.
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

use inquire::{InquireError, Password, PasswordDisplayMode};
use romhop_core::config;
use romhop_core::connect::save_connection;
use romhop_core::error::Result as CoreResult;
use romhop_core::esde_cfg;
use romhop_core::paths::Os;
use romhop_core::retroarch_cfg::{self, Detected};
use romhop_core::token;

use crate::Ctx;
use crate::cmd_login::warn_token_not_stored;
use crate::cmd_scan::{self, ScanArgs, confirm, confirm_with, read_stdin_line};

/// One answer without its line end; `None` at the end of the input.
type ReadAnswer<'a> = &'a mut dyn FnMut() -> std::io::Result<Option<String>>;

type AskHidden<'a> = &'a dyn Fn(&str) -> anyhow::Result<Option<String>>;

/// The machine around the questions. Tests replace all of it.
pub struct SetupEnv<'a> {
    pub os: Os,
    /// Suggested RetroArch folder (asked on Windows only).
    pub retroarch_folder: Option<PathBuf>,
    pub has_token: bool,
    /// ES-DE's ROMs folder, suggested when none is saved.
    pub detect_roms: &'a dyn Fn() -> Option<PathBuf>,
    pub detect: &'a dyn Fn(Option<&Path>) -> Detected,
    /// Asks for the token without showing it. `None`: read it like any other answer.
    pub ask_hidden: Option<AskHidden<'a>>,
    pub store_token: &'a dyn Fn(&str) -> CoreResult<()>,
}

pub fn run(ctx: &Ctx, out: &mut dyn Write, err: &mut dyn Write) -> anyhow::Result<i32> {
    let env = SetupEnv {
        os: Os::current(),
        retroarch_folder: std::env::var_os("APPDATA")
            .map(|dir| PathBuf::from(dir).join("RetroArch"))
            .filter(|dir| dir.exists()),
        has_token: token::get_token().is_some_and(|t| !t.is_empty()),
        detect_roms: &esde_cfg::detect_rom_dir,
        detect: &retroarch_cfg::detect,
        ask_hidden: std::io::stdin().is_terminal().then_some(&ask_hidden),
        store_token: &token::set_token,
    };
    let code = setup_with(ctx, &env, &mut read_stdin_line, out, err)?;
    if code == 0
        && confirm(
            "Scan your ROMs folder now to enable save sync for existing games?",
            true,
            out,
        )?
    {
        let args = ScanArgs {
            yes: true,
            upload_unmatched: false,
        };
        return cmd_scan::run(args, ctx, out, err);
    }
    Ok(code)
}

/// Every question up to saving. Exit code 1 when nothing was saved, or when the token was not stored.
pub fn setup_with(
    ctx: &Ctx,
    env: &SetupEnv,
    read: ReadAnswer,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<i32> {
    let mut settings = config::load_settings(&ctx.settings_path);
    let Some(token) = ask_all(&mut settings, env, read, out)? else {
        writeln!(err, "\nSetup cancelled. Nothing was saved.")?;
        return Ok(1);
    };
    let token = (!token.is_empty()).then_some(token.as_str());
    let not_stored = match save_connection(&settings, &ctx.settings_path, token, env.store_token) {
        Ok(not_stored) => not_stored,
        Err(e) => {
            writeln!(err, "Could not save settings: {e}")?;
            return Ok(1);
        }
    };
    writeln!(out, "Setup complete. Settings saved to {}", ctx.settings_path.display())?;
    if let Some(why) = not_stored {
        warn_token_not_stored(&why, "setup", err)?;
        return Ok(1);
    }
    Ok(0)
}

/// Fills `settings` and returns the token, empty to keep the stored one. `None`: the user cancelled.
fn ask_all(
    settings: &mut config::Settings,
    env: &SetupEnv,
    read: ReadAnswer,
    out: &mut dyn Write,
) -> anyhow::Result<Option<String>> {
    let url = non_empty(&settings.romm_url);
    let Some(url) = ask("RomM URL", url.as_deref(), read, out)? else {
        return Ok(None);
    };
    let Some(token) = ask_token(env, read, out)? else {
        return Ok(None);
    };
    let roms = if config::roms_root_configured(settings) {
        Some(settings.roms_root.clone())
    } else {
        (env.detect_roms)()
    };
    let roms = roms.map(|dir| dir.display().to_string());
    let Some(roms) = ask(
        "Local ROMs folder (your ES-DE library root)",
        roms.as_deref(),
        read,
        out,
    )?
    else {
        return Ok(None);
    };

    let folder = if env.os == Os::Windows {
        // A portable RetroArch can be anywhere. An empty answer skips the detection.
        let guess = env.retroarch_folder.as_ref().map(|p| p.display().to_string());
        let question = "RetroArch installation folder (where retroarch.cfg lives)";
        let Some(folder) = ask(question, Some(guess.as_deref().unwrap_or("")), read, out)? else {
            return Ok(None);
        };
        non_empty(&folder).map(|f| config::expanduser(Path::new(&f)))
    } else {
        None
    };
    let found = (env.detect)(folder.as_deref());
    let mut keep = false;
    if let (Some(saves), Some(states)) = (&found.saves_dir, &found.states_dir) {
        writeln!(out, "RetroArch saves:  {}", saves.display())?;
        writeln!(out, "RetroArch states: {}", states.display())?;
        keep = !confirm_with("Change the saves/states folders?", false, read, out)?;
    }
    let mut saves = found.saves_dir.unwrap_or_else(|| settings.saves_dir.clone());
    let mut states = found.states_dir.unwrap_or_else(|| settings.states_dir.clone());
    if !keep {
        for (question, dir) in [
            ("RetroArch saves folder", &mut saves),
            ("RetroArch states folder", &mut states),
        ] {
            let Some(answer) = ask(question, Some(&dir.display().to_string()), read, out)? else {
                return Ok(None);
            };
            *dir = config::expanduser(Path::new(&answer));
        }
    }

    settings.romm_url = url;
    settings.roms_root = config::expanduser(Path::new(&roms));
    settings.saves_dir = saves;
    settings.states_dir = states;
    settings.sort_saves_by_core = found.sort_saves;
    settings.sort_states_by_core = found.sort_states;
    Ok(Some(token))
}

/// Trimmed answer, `default` for a bare Enter. Without a default it asks again until there is one.
fn ask(
    question: &str,
    default: Option<&str>,
    read: ReadAnswer,
    out: &mut dyn Write,
) -> std::io::Result<Option<String>> {
    loop {
        match default {
            Some(d) if !d.is_empty() => write!(out, "{question} [{d}]: ")?,
            _ => write!(out, "{question}: ")?,
        }
        out.flush()?;
        let Some(line) = read()? else {
            return Ok(None);
        };
        match (line.trim(), default) {
            ("", Some(d)) => return Ok(Some(d.to_string())),
            ("", None) => {}
            (answer, _) => return Ok(Some(answer.to_string())),
        }
    }
}

fn ask_token(env: &SetupEnv, read: ReadAnswer, out: &mut dyn Write) -> anyhow::Result<Option<String>> {
    let question = if env.has_token {
        "RomM API token (rmm_...) [leave blank to keep current]"
    } else {
        "RomM API token (rmm_...)"
    };
    let default = env.has_token.then_some("");
    let Some(ask_hidden) = env.ask_hidden else {
        return Ok(ask(question, default, read, out)?);
    };
    loop {
        let Some(answer) = ask_hidden(&format!("{question}:"))? else {
            return Ok(None);
        };
        let answer = answer.trim();
        if !answer.is_empty() || env.has_token {
            return Ok(Some(answer.to_string()));
        }
    }
}

fn ask_hidden(question: &str) -> anyhow::Result<Option<String>> {
    let answer = Password::new(question)
        .without_confirmation()
        .with_display_mode(PasswordDisplayMode::Hidden)
        .prompt();
    match answer {
        Ok(token) => Ok(Some(token)),
        Err(InquireError::OperationCanceled | InquireError::OperationInterrupted) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn non_empty(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}
