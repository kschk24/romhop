use std::io::Write;

use clap::Subcommand;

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
    SetPlatform { slug: String, #[arg(default_value = "")] system: String },
    /// Map a RetroArch core folder name to an ES-DE system dir; empty system removes the override.
    SetCore { core: String, #[arg(default_value = "")] system: String },
}

/// Output text and exit codes identical to Python (`Set k = v`, unknown key / bad float -> stderr + exit 2).
pub fn run(cmd: ConfigCmd, ctx: &Ctx, out: &mut dyn Write, err: &mut dyn Write) -> anyhow::Result<i32> { todo!("cli-config") }
