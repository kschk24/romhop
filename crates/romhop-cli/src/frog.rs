//! Frog help menu (TASK-070): port of Python `_format_help_with_frog`. Art in `assets/frog.txt`
//! (byte-identical copy of `src/romhop/_frog.py`'s art).
use std::io::Write;

const ART: &str = include_str!("../assets/frog.txt");
/// Blank columns between art and body, and before the art (Python `gap` / `left_pad`).
const GAP: usize = 3;
const LEFT_PAD: usize = 1;
const MIN_BODY_WIDTH: usize = 24;

/// Frog only on an interactive terminal with colors allowed (Python `_show_frog`).
pub fn show_frog(is_tty: bool, no_color: bool) -> bool {
    is_tty && !no_color
}

/// Terminal width: `COLUMNS` when set and sane, else 80.
fn terminal_width() -> usize {
    std::env::var("COLUMNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|w| *w > 0)
        .unwrap_or(80)
}

/// Compose the help: usage paragraph full width first, then the art in a left gutter beside the rest of
/// the clap body (description + Commands/Options). Lines of the body are never re-wrapped; a line wider
/// than `width` is cut at the terminal edge so the gutter layout stays intact.
pub fn render(help_body: &str, width: usize) -> String {
    let art: Vec<&str> = ART.trim_matches('\n').lines().collect();
    let art_w = art.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let body_w = width.saturating_sub(art_w + GAP + LEFT_PAD).max(MIN_BODY_WIDTH);

    // clap prints `Usage: ...` as a paragraph after the description; Python prints it above the grid.
    let lines: Vec<&str> = help_body.trim_end().lines().collect();
    let usage_at = lines.iter().position(|l| l.starts_with("Usage:"));
    let (usage, rest): (Vec<&str>, Vec<&str>) = match usage_at {
        Some(i) => {
            let end = lines[i..]
                .iter()
                .position(|l| l.is_empty())
                .map_or(lines.len(), |n| i + n);
            let usage = lines[i..end].to_vec();
            let mut rest = lines[..i].to_vec();
            rest.extend_from_slice(&lines[end..]);
            (usage, rest)
        }
        None => (Vec::new(), lines),
    };
    let rest: Vec<&str> = {
        // Drop blank lines left at the edges by removing the usage paragraph.
        let first = rest.iter().position(|l| !l.is_empty()).unwrap_or(rest.len());
        let last = rest.iter().rposition(|l| !l.is_empty()).map_or(first, |i| i + 1);
        rest[first..last].to_vec()
    };

    let mut out = String::new();
    for u in &usage {
        out.push_str(u);
        out.push('\n');
    }
    if !usage.is_empty() {
        out.push('\n');
    }
    let rows = art.len().max(rest.len());
    for i in 0..rows {
        let art_line = art.get(i).copied().unwrap_or("");
        let pad = art_w - art_line.chars().count();
        let body: String = rest.get(i).copied().unwrap_or("").chars().take(body_w).collect();
        let mut line = format!("{}{art_line}{}{body}", " ".repeat(LEFT_PAD), " ".repeat(pad + GAP));
        line.truncate(line.trim_end().len());
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// Prints the top-level `--help` with the frog art in a left gutter beside the clap help body when `out`
/// is an interactive terminal and colors are allowed (`NO_COLOR` unset); returns `false` and prints nothing
/// otherwise, so the caller falls back to plain clap help. Subcommand help is never decorated unless Python's is.
pub fn print_help_with_frog(help_body: &str, is_tty: bool, out: &mut dyn Write) -> bool {
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    if !show_frog(is_tty, no_color) {
        return false;
    }
    // Never let cosmetics break --help: a failed write falls back to plain help.
    out.write_all(render(help_body, terminal_width()).as_bytes()).is_ok()
}
