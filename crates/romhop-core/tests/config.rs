use romhop_core::Error;
use romhop_core::config::RomsRootIssue;
use romhop_core::config::*;
use std::path::PathBuf;

#[test]
fn roundtrip_and_flags() {
    let dir = tempfile::tempdir().unwrap();
    let t = dir.path();
    let mut s = default_settings();
    s.romm_url = "http://romm.example".into();
    s.roms_root = t.join("roms");
    s.saves_dir = t.join("saves");
    s.states_dir = t.join("states");
    s.platform_overrides.insert("gba".into(), "Game Boy Advance".into());
    s.core_overrides.insert("MyCore".into(), "n64".into()); // case MUST survive
    s.sync_delay_seconds = 12.5;
    s.sync_enabled = true;
    s.start_on_login = true;
    s.sort_saves_by_core = true;
    s.sort_states_by_core = true;
    s.download_rate_limit_kbps = 512;
    s.theme_mode = "dark".into();
    s.auto_update_check = false;
    let p = t.join("settings.ini");
    save_settings(&s, &p).unwrap();
    assert_eq!(load_settings(&p), s);
}

#[test]
fn defaults() {
    let s = default_settings();
    assert!(!s.sync_enabled && !s.start_on_login && !s.sort_saves_by_core && !s.sort_states_by_core);
    assert!(s.auto_update_check);
    assert_eq!((s.download_rate_limit_kbps, s.sync_delay_seconds), (0, 8.0));
    assert_eq!((s.theme_mode.as_str(), s.theme.as_str()), ("system", "moss"));
    assert!(s.core_overrides.is_empty());
    assert!(!roms_root_configured(&s));
}

#[test]
fn schema_shape() {
    let keys: Vec<_> = schema().iter().map(|f| f.key).collect();
    assert_eq!(keys.len(), 18);
    assert!(!keys.contains(&"platform_overrides") && keys.contains(&"theme"));
    for k in ["romm_url", "upload_chunk_size_mb", "theme_mode", "sync_enabled"] {
        assert!(keys.contains(&k));
    }
    for f in schema() {
        assert!(CATEGORY_ORDER.contains(&f.category));
        assert!(["str", "path", "int", "float", "bool", "choice"].contains(&f.ty));
        assert!(!f.label.is_empty());
    }
}

#[test]
fn ini_text_matches_python_format() {
    let mut s = default_settings();
    s.romm_url = "http://romm.example".into();
    let text = format_ini(&s);
    for want in [
        "[connection]\n# Base URL of your RomM server\nromm_url = http://romm.example\n",
        "[paths]",
        "[behavior]",
        "roms_root = .\n", // MUST match Python str(Path(""))
        "sync_delay_seconds = 8.0\n",
        "sync_enabled = false\n",
        "[platform_overrides]\n\n[core_overrides]\n",
    ] {
        assert!(text.contains(want), "missing {want:?} in\n{text}");
    }
    assert!(text.ends_with("\n"));
}

#[test]
fn lenient_load() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("settings.ini");
    // bad int -> default, valid float after it still applies, bool tokens permissive
    std::fs::write(
        &p,
        "[behavior]\ndownload_rate_limit_kbps = not-a-number\nsync_delay_seconds = 3.5\nsync_enabled = YES\ndebug_logging: on\n[connection]\nromm_url = http://x\n",
    )
    .unwrap();
    let s = load_settings(&p);
    assert_eq!(s.download_rate_limit_kbps, 0);
    assert_eq!(s.sync_delay_seconds, 3.5);
    assert!(s.sync_enabled && s.debug_logging);
    assert_eq!((s.romm_url.as_str(), s.theme_mode.as_str()), ("http://x", "system"));
    // corrupt + missing -> defaults
    std::fs::write(&p, "this is not = valid [ini\n at all ]]]\n").unwrap();
    assert_eq!(load_settings(&p), default_settings());
    assert_eq!(load_settings(&d.path().join("nope.ini")), default_settings());
}

#[test]
fn migrates_legacy_json_and_ini_wins() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("settings.json"),
        r#"{"romm_url": "http://romm.legacy", "roms_root": "/games/roms",
            "platform_overrides": {"gba": "Game Boy Advance"},
            "sync_enabled": true, "download_rate_limit_kbps": 256}"#,
    )
    .unwrap();
    let ini = d.path().join("settings.ini");
    let s = load_settings(&ini);
    assert_eq!(s.romm_url, "http://romm.legacy");
    assert_eq!(s.roms_root, PathBuf::from("/games/roms"));
    assert_eq!(s.platform_overrides["gba"], "Game Boy Advance");
    assert!(s.sync_enabled);
    assert_eq!(s.download_rate_limit_kbps, 256);
    assert!(
        std::fs::read_to_string(&ini)
            .unwrap()
            .contains("romm_url = http://romm.legacy")
    );
    // existing ini is authoritative
    std::fs::write(&ini, "[connection]\nromm_url = http://current\n").unwrap();
    assert_eq!(load_settings(&ini).romm_url, "http://current");
}

#[test]
fn roms_root_checks() {
    let d = tempfile::tempdir().unwrap();
    assert!(roms_root_problem(&d.path().join("roms")).is_none());
    assert_eq!(roms_root_problem(&PathBuf::new()), Some(RomsRootIssue::NotSet));
    let file = d.path().join("f");
    std::fs::write(&file, "x").unwrap();
    assert_eq!(
        roms_root_problem(&file.join("games")),
        Some(RomsRootIssue::NotADirectory {
            root: file.join("games"),
            at: file.clone()
        })
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let ro = d.path().join("ro");
        std::fs::create_dir(&ro).unwrap();
        std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o500)).unwrap();
        let msg = roms_root_problem(&ro.join("games"));
        std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o700)).unwrap();
        // root bypasses permission bits; only assert when the dir is really unwritable
        if let Some(issue) = msg {
            assert_eq!(
                issue,
                RomsRootIssue::NotWritable {
                    root: ro.join("games"),
                    at: ro.clone()
                }
            );
        }
    }
}

#[test]
fn set_value_rules() {
    let mut s = default_settings();
    set_value(&mut s, "romm_url", "http://a").unwrap();
    set_value(&mut s, "sync_delay_seconds", "2.5").unwrap();
    set_value(&mut s, "sync_enabled", "true").unwrap();
    set_value(&mut s, "roms_root", "~/games").unwrap();
    assert_eq!(
        (s.romm_url.as_str(), s.sync_delay_seconds, s.sync_enabled),
        ("http://a", 2.5, true)
    );
    assert!(!s.roms_root.to_string_lossy().starts_with('~'));
    for (k, v) in [
        ("sync_delay_seconds", "abc"),
        ("download_rate_limit_kbps", "1.5"),
        ("nope", "1"),
        ("theme_mode", "neon"),
        ("theme", "neon"),
    ] {
        assert!(matches!(set_value(&mut s, k, v), Err(Error::Config(_))), "{k}={v}");
    }
}

#[test]
fn render_field_and_expanduser_are_public_and_consistent() {
    use romhop_core::config::{default_settings, expanduser, render_field};
    use std::path::Path;
    let mut s = default_settings();
    s.roms_root = std::path::PathBuf::new();
    s.sync_delay_seconds = 8.0;
    s.sync_enabled = true;
    assert_eq!(render_field(&s, "roms_root"), ".");
    assert_eq!(render_field(&s, "sync_delay_seconds"), "8.0");
    assert_eq!(render_field(&s, "sync_enabled"), "true");
    assert_eq!(expanduser(Path::new("/abs/x")), Path::new("/abs/x"));
    let home = std::env::home_dir().unwrap_or_default();
    assert_eq!(expanduser(Path::new("~")), home);
    assert_eq!(expanduser(Path::new("~/g")), home.join("g"));
}

#[test]
fn theme_survives_a_restart_and_unknown_values_load_as_moss() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("settings.ini");
    let mut s = default_settings();
    set_value(&mut s, "theme", "espresso").unwrap();
    save_settings(&s, &p).unwrap();
    assert_eq!(load_settings(&p).theme, "espresso");
    for ini in [
        "[behavior]\n",
        "[behavior]\ntheme = default\n",
        "[behavior]\ntheme = neon\n",
    ] {
        std::fs::write(&p, ini).unwrap();
        assert_eq!(load_settings(&p).theme, "moss", "{ini:?}");
    }
}

#[test]
fn unparsable_ini_is_backed_up_before_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.ini");
    let broken = b"romm_url = no section header\n";
    std::fs::write(&path, broken).unwrap();

    assert_eq!(load_settings(&path), default_settings());
    assert_eq!(std::fs::read(dir.path().join("settings.ini.bak")).unwrap(), broken);
}

#[cfg(not(windows))]
#[test]
fn non_utf8_ini_is_backed_up_before_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.ini");
    let latin1 = b"[paths]\nroms_root = /spiele/\xfc\n";
    std::fs::write(&path, latin1).unwrap();

    assert_eq!(load_settings(&path), default_settings());
    assert_eq!(std::fs::read(dir.path().join("settings.ini.bak")).unwrap(), latin1);
}

/// Assumes a Western ANSI code page (1252), as on the CI runners.
#[cfg(windows)]
#[test]
fn ansi_ini_keeps_non_ascii_paths() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.ini");
    std::fs::write(&path, b"[paths]\nroms_root = C:\\Spiele\\\xfc\n").unwrap();

    assert_eq!(
        load_settings(&path).roms_root,
        std::path::PathBuf::from("C:\\Spiele\\\u{fc}")
    );
    assert!(!dir.path().join("settings.ini.bak").exists());
}

#[test]
fn tilde_paths_are_expanded_from_ini_and_legacy_json() {
    let home = std::env::home_dir().unwrap();
    let ini = "[paths]\nroms_root = ~/roms\nsaves_dir = ~/saves\nstates_dir = ~\n";
    let json = r#"{"roms_root": "~/roms", "saves_dir": "~/saves", "states_dir": "~"}"#;
    for (name, text) in [("settings.ini", ini), ("settings.json", json)] {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(name), text).unwrap();

        let s = load_settings(&dir.path().join("settings.ini"));
        assert_eq!(s.roms_root, home.join("roms"), "{name}");
        assert_eq!(s.saves_dir, home.join("saves"), "{name}");
        assert_eq!(s.states_dir, home, "{name}");
    }
}
