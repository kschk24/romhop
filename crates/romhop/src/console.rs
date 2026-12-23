//! `romhop.com`: the Windows command line. `cmd` and PowerShell prefer it over `romhop.exe`, which they would
//! not wait for. Installed next to `romhop.exe`, which it starts for everything that is not a command.
use std::process::{Command, Stdio};

mod cli;
mod startup;

use startup::Startup;

fn main() {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let route = startup::route(&args);
    if route == Startup::Cli {
        cli::main(&args);
    }
    let started = std::env::current_exe().and_then(|exe| {
        let mut gui = Command::new(exe.with_file_name(format!("romhop{}", std::env::consts::EXE_SUFFIX)));
        gui.args(&args);
        match route {
            // Outlives the terminal.
            Startup::Gui { .. } => gui
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map(|_| 0),
            _ => gui.status().map(|s| s.code().unwrap_or(1)),
        }
    });
    std::process::exit(started.unwrap_or_else(|e| {
        eprintln!("romhop: cannot start the app: {e}");
        1
    }));
}
