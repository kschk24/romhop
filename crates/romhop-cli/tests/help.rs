use romhop_cli::frog::{print_help_with_frog, render, show_frog};

const BODY: &str = "Sync a RomM library\n\nUsage: romhop <COMMAND>\n\nCommands:\n  login  Log in\n  sync   Sync saves\n\nOptions:\n  -h, --help  Print help\n";

#[test]
fn frog_only_on_tty_without_no_color() {
    assert!(show_frog(true, false));
    assert!(!show_frog(false, false));
    assert!(!show_frog(true, true));
    let mut out = Vec::new();
    assert!(!print_help_with_frog(BODY, false, &mut out));
    assert!(out.is_empty());
}

#[test]
fn art_is_identical_to_python_source() {
    let py = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/romhop/_frog.py")).unwrap();
    let art = include_str!("../assets/frog.txt");
    assert!(py.contains(art.trim_matches('\n')));
}

#[test]
fn usage_first_then_art_beside_body() {
    let text = render(BODY, 100);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "Usage: romhop <COMMAND>");
    assert_eq!(lines[1], "");
    let art_top = lines[2];
    assert!(art_top.trim_start().starts_with(":+**-"));
    // Body sits right of the art, after the gutter.
    let desc = lines.iter().find(|l| l.contains("Sync a RomM library")).unwrap();
    let col = desc.find("Sync").unwrap();
    assert!(col > 30, "body starts after art gutter, got column {col}");
    for needle in ["Commands:", "login  Log in", "Options:", "--help"] {
        assert!(text.contains(needle), "missing {needle}");
    }
    assert_eq!(text.matches("Usage:").count(), 1);
}

#[test]
fn narrow_terminal_keeps_minimum_body_width() {
    let text = render(BODY, 10);
    assert!(text.contains("Sync a RomM library"));
}
