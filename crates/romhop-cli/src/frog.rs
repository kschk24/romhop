//! Frog help menu (TASK-070, TASK-072.31): port of Python `_format_help_with_frog`. Art in `assets/frog.txt`
//! (byte-identical copy of `src/romhop/_frog.py`'s art).
//!
//! Layout as in Python: a bold usage band across the full width, then the art in a left gutter beside the
//! help body. The body is rendered by clap at the reduced width (so it re-wraps), split into its sections and
//! drawn as dim rounded panels (`╭─ Options ─╮`); command names are bold cyan. Option rows keep clap's own
//! column layout (Python/typer puts short and long switches in separate columns).
use std::io::Write;

use clap::Command;

const ART: &str = include_str!("../assets/frog.txt");
/// Blank columns between art and body, and before the art (Python `gap` / `left_pad`).
const GAP: usize = 3;
const LEFT_PAD: usize = 1;
const MIN_BODY_WIDTH: usize = 24;

const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const BOLD_YELLOW: &str = "\x1b[1;33m";
const BOLD_CYAN: &str = "\x1b[1;36m";
const RESET: &str = "\x1b[0m";

/// Frog only on an interactive terminal with colors allowed (Python `_show_frog`).
pub fn show_frog(is_tty: bool, no_color: bool) -> bool {
    is_tty && !no_color
}

/// Terminal width like Python's `shutil.get_terminal_size`: `COLUMNS`, else the tty size, else 80.
pub fn terminal_width() -> usize {
    std::env::var("COLUMNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|w| *w > 0)
        .or_else(tty_columns)
        .unwrap_or(80)
}

#[cfg(unix)]
fn tty_columns() -> Option<usize> {
    let mut ws = libc::winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: TIOCGWINSZ only writes a `winsize` into the pointer we pass.
    let ok = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) } == 0;
    (ok && ws.ws_col > 0).then_some(usize::from(ws.ws_col))
}

#[cfg(not(unix))]
fn tty_columns() -> Option<usize> {
    None
}

/// Width of the body column for a terminal of `width` columns.
fn body_width(width: usize, art_w: usize) -> usize {
    width.saturating_sub(art_w + GAP + LEFT_PAD).max(MIN_BODY_WIDTH)
}

fn art_lines() -> (Vec<&'static str>, usize) {
    let art: Vec<&str> = ART.trim_matches('\n').lines().collect();
    let w = art.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    (art, w)
}

/// The command `args` (subcommand path then `--help`/`-h`) asks help for, built so usage shows the full path.
/// `None` when `args` is anything else (flags before the help flag, unknown words, no help flag).
pub fn help_target(root: Command, args: &[String]) -> Option<Command> {
    let (last, path) = args.split_last()?;
    if last != "--help" && last != "-h" {
        return None;
    }
    let mut root = root;
    root.build();
    let mut cmd = &root;
    for word in path {
        if word.starts_with('-') {
            return None;
        }
        cmd = cmd.find_subcommand(word)?;
    }
    Some(cmd.clone())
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
    // Python order: Arguments, Options, Commands.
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
    let body_w = body_width(width, art_w);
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
    // Usage: a bold band of the full width, "Usage:" in bold yellow, padded by a blank band above and below.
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
        let pad = art_w - art_line.chars().count();
        let line = format!(
            "{}{art_line}{}{}",
            " ".repeat(LEFT_PAD),
            " ".repeat(pad + GAP),
            body.get(i).map_or("", String::as_str)
        );
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// Prints `cmd`'s help with the frog when `out` is an interactive terminal and colors are allowed
/// (`NO_COLOR` unset); returns `false` and prints nothing otherwise, so the caller falls back to plain clap help.
pub fn print_help_with_frog(cmd: &Command, is_tty: bool, width: usize, out: &mut dyn Write) -> bool {
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    if !show_frog(is_tty, no_color) {
        return false;
    }
    // Never let cosmetics break --help: a failed write falls back to plain help.
    out.write_all(render(cmd, width).as_bytes()).is_ok()
}
