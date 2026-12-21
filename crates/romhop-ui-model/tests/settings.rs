//! Settings form rules, ported from Python test_gui_settings_view.py.
use std::path::PathBuf;

use romhop_core::config::{self, CATEGORY_ORDER};
use romhop_ui_model::vm::settings::{SettingsVm, TOKEN_LABEL, category_label};

fn vm() -> SettingsVm {
    SettingsVm::new(config::default_settings(), false)
}

#[test]
fn sections_follow_category_order_and_cover_schema() {
    let mut s = config::default_settings();
    s.romm_url = "https://romm.example".into();
    s.sync_enabled = true;
    let vm = SettingsVm::new(s, false);
    let sections = vm.sections();
    let cats: Vec<_> = sections.iter().map(|(c, _)| *c).collect();
    assert_eq!(cats, CATEGORY_ORDER.to_vec());
    assert_eq!(category_label("connection"), "Connection");
    let keys: Vec<_> = sections
        .iter()
        .flat_map(|(_, r)| r.iter().map(|r| r.spec.key))
        .collect();
    let mut want: Vec<_> = config::schema().iter().map(|f| f.key).collect();
    let mut got = keys.clone();
    want.sort();
    got.sort();
    assert_eq!(got, want);
    let row = |k: &str| {
        sections
            .iter()
            .flat_map(|(_, r)| r.iter())
            .find(|r| r.spec.key == k)
            .unwrap()
            .clone()
    };
    assert_eq!(row("romm_url").value, "https://romm.example");
    assert_eq!(row("sync_enabled").value, "true");
    assert_eq!(row("theme_mode").spec.options, &["system", "light", "dark"]);
    assert_eq!(row("theme_mode").value, "system");
    assert!(!row("romm_url").dirty);
}

#[test]
fn apply_coerces_edits_and_keeps_hidden_fields() {
    let mut s = config::default_settings();
    s.platform_overrides.insert("gba".into(), "Game Boy Advance".into());
    s.core_overrides.insert("MyCore".into(), "n64".into());
    let mut vm = SettingsVm::new(s.clone(), false);
    assert!(!vm.is_dirty());
    vm.set_edit("romm_url", "https://x");
    vm.set_edit("download_rate_limit_kbps", "512");
    vm.set_edit("sync_enabled", "true");
    vm.set_edit("theme_mode", "dark");
    assert!(vm.is_dirty());
    let out = vm.apply().unwrap();
    assert_eq!(out.settings.romm_url, "https://x");
    assert_eq!(out.settings.download_rate_limit_kbps, 512);
    assert!(out.settings.sync_enabled);
    assert_eq!(out.settings.theme_mode, "dark");
    assert_eq!(out.settings.platform_overrides, s.platform_overrides);
    assert_eq!(out.settings.core_overrides, s.core_overrides);
    assert_eq!(out.token, None);

    // Setting a field back to its saved text clears the edit.
    let mut vm = SettingsVm::new(s, false);
    vm.set_edit("romm_url", "https://x");
    vm.set_edit("romm_url", "");
    assert!(!vm.is_dirty());
}

#[test]
fn apply_rejects_bad_number_naming_the_field() {
    let mut vm = vm();
    vm.set_edit("download_rate_limit_kbps", "fast");
    let err = vm.apply().unwrap_err();
    assert!(err.starts_with("Download limit"), "{err}");
    let mut vm = self::vm();
    vm.set_edit("theme_mode", "neon");
    assert!(vm.apply().unwrap_err().starts_with("Theme"));
}

#[test]
fn token_blank_keeps_filled_is_trimmed_never_in_settings() {
    let mut vm = SettingsVm::new(config::default_settings(), true);
    assert!(vm.token_placeholder().to_lowercase().contains("leave blank"));
    assert_eq!(vm.token_edit(), "");
    assert_eq!(vm.apply().unwrap().token, None);
    vm.set_token_edit("  rmm_new  ");
    assert!(vm.is_dirty());
    let out = vm.apply().unwrap();
    assert_eq!(out.token.as_deref(), Some("rmm_new"));
    assert!(!config::format_ini(&out.settings).contains("rmm_new"));
    assert_eq!(
        SettingsVm::new(config::default_settings(), false).token_placeholder(),
        "Not set"
    );
}

#[test]
fn reset_and_saved_discard_edits() {
    let mut s = config::default_settings();
    s.romm_url = "https://original".into();
    let mut vm = SettingsVm::new(s, false);
    vm.set_edit("romm_url", "https://edited");
    vm.set_edit("sync_enabled", "true");
    vm.set_token_edit("tok");
    vm.reset();
    assert!(!vm.is_dirty());
    assert_eq!(vm.value("romm_url"), "https://original");
    assert_eq!(vm.value("sync_enabled"), "false");

    let mut n = config::default_settings();
    n.romm_url = "http://new.test".into();
    vm.set_edit("romm_url", "zzz");
    vm.saved(n, true);
    assert!(!vm.is_dirty());
    assert_eq!(vm.value("romm_url"), "http://new.test");
    assert!(vm.token_placeholder().contains("stored"));

    vm.set_edit("sync_enabled", "false");
    vm.set_sync_enabled(true);
    assert_eq!(vm.value("sync_enabled"), "true");
    assert!(vm.saved_settings().sync_enabled);
}

#[test]
fn filter_is_case_insensitive_and_covers_token() {
    let vm = vm();
    let labels = |q: &str| -> Vec<&'static str> {
        vm.filtered_sections(q)
            .into_iter()
            .flat_map(|(_, r)| r.into_iter().map(|r| r.spec.label))
            .collect()
    };
    let rom = labels("rom");
    assert!(rom.contains(&"RomM URL") && rom.contains(&"Rom directory"));
    assert!(!rom.contains(&"Saves directory"));
    assert_eq!(labels("SAVES"), vec!["Saves directory", "Sort saves by core"]);
    assert_eq!(labels("").len(), config::schema().len());
    assert!(vm.token_visible("api token"));
    assert!(!vm.token_visible("rom"));
    // Only the token matches: its section stays, with no schema rows.
    let only_token = vm.filtered_sections("api token");
    assert_eq!(only_token.len(), 1);
    assert!(only_token[0].1.is_empty());
    assert_eq!(TOKEN_LABEL, "API token");
}

#[test]
fn scan_button_needs_roms_root_and_shows_busy() {
    let mut vm = vm();
    assert!(!vm.scan_enabled());
    let mut s = config::default_settings();
    s.roms_root = PathBuf::from("/games");
    vm.saved(s, false);
    assert!(vm.scan_enabled());
    vm.set_scanning(true);
    assert!(!vm.scan_enabled());
    assert_eq!(vm.scan_label(), "Scanning…");
    vm.set_scanning(false);
    assert!(vm.scan_enabled());
    assert_eq!(vm.scan_label(), "Scan local library");
}

#[test]
fn field_text_matches_core_render_field_but_blanks_unset_paths() {
    use romhop_ui_model::vm::settings::field_text;
    let mut s = config::default_settings();
    s.roms_root = PathBuf::new();
    s.sync_delay_seconds = 8.0;
    s.sync_enabled = true;
    assert_eq!(field_text(&s, "roms_root"), "");
    assert_eq!(
        field_text(&s, "sync_delay_seconds"),
        config::render_field(&s, "sync_delay_seconds")
    );
    assert_eq!(field_text(&s, "sync_enabled"), "true");
    s.roms_root = PathBuf::from("/games");
    assert_eq!(field_text(&s, "roms_root"), "/games");
}
