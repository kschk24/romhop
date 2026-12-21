//! Frog help menu (TASK-070): port of Python `_format_help_with_frog`. Art in `assets/frog.txt`
//! (byte-identical copy of `src/romhop/_frog.py`'s art).
use std::io::Write;

/// Prints the top-level `--help` with the frog art in a left gutter beside the clap help body when `out`
/// is an interactive terminal and colors are allowed (`NO_COLOR` unset); returns `false` and prints nothing
/// otherwise, so the caller falls back to plain clap help. Subcommand help is never decorated unless Python's is.
pub fn print_help_with_frog(_help_body: &str, _is_tty: bool, _out: &mut dyn Write) -> bool {
    todo!("frog")
}
