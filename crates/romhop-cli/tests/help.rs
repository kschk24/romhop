use clap::{Arg, Command};
use romhop_cli::frog::{help_target, print_help_with_frog, render, show_frog};

fn cli() -> Command {
    Command::new("romhop")
        .about("Sync a RomM library with a local ES-DE/RetroArch setup, and keep a very long description so it has to wrap")
        .subcommand(Command::new("login").about("Log in"))
        .subcommand(
            Command::new("config").subcommand(
                Command::new("set")
                    .about("Set one setting")
                    .arg(Arg::new("key").required(true)),
            ),
        )
}

/// Visible text of every line (SGR codes removed).
fn plain(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in s.lines() {
        let mut t = String::new();
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                for e in chars.by_ref() {
                    if e == 'm' {
                        break;
                    }
                }
            } else {
                t.push(c);
            }
        }
        out.push(t);
    }
    out
}

#[test]
fn frog_only_on_tty_without_no_color() {
    assert!(show_frog(true, false));
    assert!(!show_frog(false, false));
    assert!(!show_frog(true, true));
    // Piped: nothing printed, caller falls back to plain clap help.
    let mut out = Vec::new();
    assert!(!print_help_with_frog(&cli(), false, 100, &mut out));
    assert!(out.is_empty());
}

#[test]
fn tty_prints_frog_for_top_level_and_subcommand_help() {
    // NO_COLOR is not set by the test runner env here; skip rather than race on env mutation.
    if std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()) {
        return;
    }
    let root = cli();
    let sub = help_target(root.clone(), &["config".into(), "set".into(), "--help".into()]).unwrap();
    for cmd in [root, sub] {
        let mut out = Vec::new();
        assert!(print_help_with_frog(&cmd, true, 100, &mut out));
        let text = String::from_utf8(out).unwrap();
        assert!(plain(&text).iter().any(|l| l.contains(":+**-")), "frog missing");
    }
}

#[test]
fn usage_band_then_art_beside_coloured_panels() {
    let text = render(&cli(), 100);
    let lines = plain(&text);
    assert_eq!(lines[0].trim(), "");
    assert_eq!(lines[1].trim(), "Usage: romhop [COMMAND]");
    assert_eq!(lines[2].trim(), "");
    assert!(lines[3].trim_start().starts_with(":+**-"));
    assert_eq!(text.matches("Usage:").count(), 1);
    // Python colours: bold-yellow "Usage:", bold-cyan command names, dim panel borders.
    assert!(text.contains("\x1b[1;33mUsage: "));
    assert!(text.contains("\x1b[1;36mlogin"));
    assert!(text.contains("\x1b[2m╭─"));
    let joined = lines.join("\n");
    for needle in ["╭─ Options ", "╭─ Commands ", "-h, --help", "Log in"] {
        assert!(joined.contains(needle), "missing {needle}");
    }
    // Python order: Options before Commands.
    assert!(joined.find("Options").unwrap() < joined.find("Commands").unwrap());
}

#[test]
fn body_is_rewrapped_to_the_terminal_width() {
    for width in [100, 70] {
        let lines = plain(&render(&cli(), width));
        for l in &lines {
            assert!(l.chars().count() <= width, "line wider than {width}: {l:?}");
        }
        let desc: Vec<&String> = lines
            .iter()
            .filter(|l| l.contains("wrap") || l.contains("Sync a RomM"))
            .collect();
        assert!(!desc.is_empty());
    }
    // The long description needs more rows at 70 columns than at 100.
    let rows = |w| {
        plain(&render(&cli(), w))
            .iter()
            .filter(|l| l.contains("RomM") || l.contains("wrap"))
            .count()
    };
    assert!(rows(70) >= rows(100));
}

#[test]
fn subcommand_help_shows_full_usage_path_and_arguments_panel() {
    let sub = help_target(cli(), &["config".into(), "set".into(), "-h".into()]).unwrap();
    let joined = plain(&render(&sub, 100)).join("\n");
    assert!(joined.contains("Usage: romhop config set <key>"));
    assert!(joined.contains("╭─ Arguments "));
    assert!(joined.find("Arguments").unwrap() < joined.find("Options").unwrap());
}

#[test]
fn help_target_only_for_subcommand_path_plus_help_flag() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert!(help_target(cli(), &s(&["--help"])).is_some());
    assert!(help_target(cli(), &s(&["login", "-h"])).is_some());
    assert!(help_target(cli(), &s(&["login"])).is_none());
    assert!(help_target(cli(), &s(&["nope", "--help"])).is_none());
    assert!(help_target(cli(), &s(&["--verbose", "login", "--help"])).is_none());
    assert!(help_target(cli(), &[]).is_none());
}

#[test]
fn help_command_works_like_the_help_flag() {
    let target = |a: &[&str]| help_target(cli(), &a.iter().map(|x| x.to_string()).collect::<Vec<_>>());
    let usage = |a: &[&str]| target(a).unwrap().render_usage().to_string();
    assert_eq!(usage(&["help"]), usage(&["--help"]));
    assert_eq!(usage(&["help", "config", "set"]), usage(&["config", "set", "--help"]));
    assert_eq!(usage(&["config", "help", "set"]), usage(&["config", "set", "--help"]));
    assert!(target(&["help", "nope"]).is_none());
    // `help` is a value here, not a command.
    assert!(target(&["config", "set", "help"]).is_none());
}

#[test]
fn a_tiny_width_does_not_panic() {
    let text = render(&cli(), 10);
    assert!(plain(&text).join("\n").contains("Options"));
}

#[test]
fn narrow_terminals_drop_the_frog_and_nothing_overflows() {
    use clap::CommandFactory as _;
    fn all(cmd: &Command, found: &mut Vec<Command>) {
        found.push(cmd.clone());
        cmd.get_subcommands().for_each(|c| all(c, found));
    }
    let mut root = romhop_cli::Cli::command();
    root.build();
    let mut commands = Vec::new();
    all(&root, &mut commands);
    for width in [40, 50, 60, 78, 79, 80, 120] {
        for cmd in &commands {
            let lines = plain(&render(cmd, width));
            assert_eq!(lines.iter().any(|l| l.contains(":+**-")), width >= 79, "width {width}");
            // The usage line may wrap; the panels must not.
            for l in &lines[3..] {
                assert!(l.chars().count() <= width, "{} at {width}: {l:?}", cmd.get_name());
            }
        }
    }
    let mut out = Vec::new();
    assert!(!print_help_with_frog(&root, true, 39, &mut out));
}
