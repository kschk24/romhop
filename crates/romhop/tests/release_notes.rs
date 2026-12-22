//! `scripts/release_notes.sh`: the release workflow's gate and the text of the GitHub Release.
#![cfg(unix)]

use std::path::Path;
use std::process::{Command, Output};

const CHANGELOG: &str = "# Changelog

## [Unreleased]

- not yet

## [v0.2.0-beta.1] \u{2014} 2027-01-01

### Added

- the beta

## [v0.1.4] \u{2014} 2026-06-17

- older
";

fn run(name: &str, tag: &str, version: &str, changelog: &str) -> Output {
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&file, changelog).unwrap();
    Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/release_notes.sh"))
        .args([tag, version])
        .arg(&file)
        .output()
        .unwrap()
}

#[test]
fn prints_the_section_of_the_tagged_version_only() {
    let out = run("ok.md", "v0.2.0-beta.1", "0.2.0-beta.1", CHANGELOG);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "### Added\n\n- the beta\n");
}

#[test]
fn refuses_a_tag_that_is_not_the_built_version() {
    let out = run("tag.md", "v0.2.0", "0.2.0-beta.1", CHANGELOG);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Cargo.toml"));
}

#[test]
fn refuses_a_version_without_a_written_section() {
    for (name, changelog) in [
        ("missing.md", CHANGELOG),
        (
            "empty.md",
            "## [v0.3.0] \u{2014} 2027-02-02\n\n## [v0.1.4]\n\n- older\n",
        ),
    ] {
        let out = run(name, "v0.3.0", "0.3.0", changelog);
        assert!(!out.status.success(), "{name}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("CHANGELOG"), "{name}");
    }
}
