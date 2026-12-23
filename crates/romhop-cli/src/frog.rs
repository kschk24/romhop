//! Frog help menu. Art in `assets/frog.txt`.
//!
//! Layout: a bold usage band across the full width, then the art in a left gutter beside the body.
//! clap renders the body at the reduced width, so it re-wraps.
//! Sections become dim rounded panels (`╭─ Options ─╮`). Command names are bold cyan.
//! Option rows keep clap's own column layout.
use std::io::Write;

use clap::Command;

const ART: &str = include_str!("../assets/frog.txt");
/// Blank columns between the art and the body, and before the art.
const GAP: usize = 3;
const LEFT_PAD: usize = 1;
/// Below this the art is left out and the body gets the whole width.
const MIN_BODY_BESIDE_ART: usize = 40;
/// Narrower terminals get clap's plain help: the panels need this much.
const MIN_WIDTH: usize = 40;

const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const BOLD_YELLOW: &str = "\x1b[1;33m";
const BOLD_CYAN: &str = "\x1b[1;36m";
const RESET: &str = "\x1b[0m";

/// Frog only on an interactive terminal with colors allowed.
pub fn show_frog(is_tty: bool, no_color: bool) -> bool {
    is_tty && !no_color
}

/// Terminal width: `COLUMNS`, else the tty size, else 80.
pub fn terminal_width() -> usize {
    std::env::var("COLUMNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|w| *w > 0)
        .or_else(tty_columns)
        .unwrap_or(80)
}

fn tty_columns() -> Option<usize> {
    terminal_size::terminal_size().map(|(width, _)| usize::from(width.0))
}

fn art_lines() -> (Vec<&'static str>, usize) {
    let art: Vec<&str> = ART.trim_matches('\n').lines().collect();
    let w = art.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    (art, w)
}

/// The command `args` asks help for (`config set --help`, `config set -h`, `help config set`), built so usage
/// shows the full path. `None` when `args` is anything else (other flags, unknown words, no help asked for).
pub fn help_target(root: Command, args: &[String]) -> Option<Command> {
    let (last, path) = args.split_last()?;
    let mut asked = last == "--help" || last == "-h";
    let path = if asked { path } else { args };
    let mut root = root;
    root.build();
    let mut cmd = &root;
    for word in path {
        if word.starts_with('-') {
            return None;
        }
        let next = cmd.find_subcommand(word)?;
        // clap adds `help` to commands that have subcommands; the words after it go on from there.
        if word == "help" && !asked {
            asked = true;
        } else {
            cmd = next;
        }
    }
    asked.then(|| cmd.clone())
}

/// clap's help for `cmd` at `width` columns, plain text (no escape codes).
fn clap_help(cmd: &Command, width: usize) -> String {
    cmd.clone()
        .term_width(width)
        .max_term_width(width)
        .render_help()
        .to_string()
}

/// Visible length of a string with SGR escape codes.
fn visible_len(s: &str) -> usize {
    let mut n = 0;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for e in chars.by_ref() {
                if e == 'm' {
                    break;
                }
            }
        } else {
            n += 1;
        }
    }
    n
}

struct Panel {
    title: String,
    lines: Vec<String>,
}

/// clap text -> (description lines, usage line without `Usage: `, panels).
fn split_help(text: &str) -> (Vec<String>, String, Vec<Panel>) {
    let mut desc: Vec<String> = Vec::new();
    let mut usage = String::new();
    let mut panels: Vec<Panel> = Vec::new();
    for line in text.trim_end().lines() {
        if let Some(rest) = line.strip_prefix("Usage:") {
            usage = rest.trim().to_string();
        } else if !line.starts_with(' ') && line.ends_with(':') && !line.is_empty() {
            panels.push(Panel {
                title: line.trim_end_matches(':').to_string(),
                lines: Vec::new(),
            });
        } else if let Some(p) = panels.last_mut() {
            p.lines.push(line.to_string());
        } else {
            desc.push(line.to_string());
        }
    }
    while desc.last().is_some_and(|l| l.is_empty()) {
        desc.pop();
    }
    while desc.first().is_some_and(|l| l.is_empty()) {
        desc.remove(0);
    }
    for p in &mut panels {
        while p.lines.last().is_some_and(|l| l.is_empty()) {
            p.lines.pop();
        }
    }
    // Order: Arguments, Options, Commands, as in the Python CLI.
    panels.sort_by_key(|p| match p.title.as_str() {
        "Arguments" => 0,
        "Options" => 1,
        "Commands" => 2,
        _ => 3,
    });
    (desc, usage, panels)
}

/// Command row (`name  description`, continuation rows are indented): name in bold cyan.
fn color_command_row(line: &str) -> String {
    if line.starts_with(' ') || line.is_empty() {
        return line.to_string();
    }
    let end = line.find("  ").unwrap_or(line.len());
    format!("{BOLD_CYAN}{}{RESET}{}", &line[..end], &line[end..])
}

/// One dim rounded box of outer width `width` around `lines`.
fn draw_panel(panel: &Panel, width: usize) -> Vec<String> {
    let inner = width.saturating_sub(4);
    let title = format!(" {} ", panel.title);
    let dashes = width.saturating_sub(2 + 1 + title.chars().count() + 1);
    let mut out = vec![format!(
        "{DIM}╭─{RESET}{DIM}{title}{RESET}{DIM}{}{RESET}{DIM}─╮{RESET}",
        "─".repeat(dashes)
    )];
    for line in &panel.lines {
        // clap indents rows by two spaces; the panel padding replaces that.
        let line = line.strip_prefix("  ").unwrap_or(line);
        let line = if panel.title == "Commands" {
            color_command_row(line)
        } else {
            line.to_string()
        };
        let pad = inner.saturating_sub(visible_len(&line));
        out.push(format!("{DIM}│{RESET} {line}{} {DIM}│{RESET}", " ".repeat(pad)));
    }
    out.push(format!("{DIM}╰{}╯{RESET}", "─".repeat(width.saturating_sub(2))));
    out
}

/// Compose the help for `cmd` on a terminal `width` columns wide: usage band, then art beside the body.
pub fn render(cmd: &Command, width: usize) -> String {
    let (art, art_w) = art_lines();
    let gutter = LEFT_PAD + art_w + GAP;
    let (art, gutter) = match width >= gutter + MIN_BODY_BESIDE_ART {
        true => (art, gutter),
        false => (Vec::new(), 0),
    };
    let body_w = width.saturating_sub(gutter);
    // Panel text is two columns narrower than its box; clap counts its two-space row indent in that width.
    let text = clap_help(cmd, body_w.saturating_sub(2));
    let (desc, usage, panels) = split_help(&text);

    let mut body: Vec<String> = Vec::new();
    for l in &desc {
        body.push(if l.is_empty() { String::new() } else { format!(" {l}") });
    }
    if !desc.is_empty() {
        body.push(String::new());
    }
    for p in &panels {
        body.extend(draw_panel(p, body_w));
    }

    let mut out = String::new();
    let band = format!("{BOLD}{}{RESET}\n", " ".repeat(width));
    let used = " Usage: ".chars().count() + usage.chars().count();
    out.push_str(&band);
    out.push_str(&format!(
        "{BOLD} {RESET}{BOLD_YELLOW}Usage: {RESET}{BOLD}{usage}{}{RESET}\n",
        " ".repeat(width.saturating_sub(used))
    ));
    out.push_str(&band);

    let rows = art.len().max(body.len());
    for i in 0..rows {
        let art_line = art.get(i).copied().unwrap_or("");
        let left = if art_line.is_empty() {
            String::new()
        } else {
            format!("{}{art_line}", " ".repeat(LEFT_PAD))
        };
        let line = format!("{left:gutter$}{}", body.get(i).map_or("", String::as_str));
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// Prints `cmd`'s help with the frog when `out` is an interactive terminal and colors are allowed
/// (`NO_COLOR` unset) and wide enough; returns `false` and prints nothing otherwise, so the caller falls back to plain clap help.
pub fn print_help_with_frog(cmd: &Command, is_tty: bool, width: usize, out: &mut dyn Write) -> bool {
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    if !show_frog(is_tty, no_color) || width < MIN_WIDTH {
        return false;
    }
    // Cosmetics MUST NOT break --help: a failed write falls back to plain help.
    out.write_all(render(cmd, width).as_bytes()).is_ok()
}
