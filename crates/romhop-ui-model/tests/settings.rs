//! Settings form rules (spec §9).
use std::path::PathBuf;

use romhop_core::config;
use romhop_ui_model::vm::settings::{
    BAD_NUMBER, Control, DISPLAY, FormItem, SaveBar, SettingsVm, TOKEN, TOKEN_KEY, control, field_text, form,
    option_label,
};

fn vm() -> SettingsVm {
    SettingsVm::new(config::default_settings(), false)
}

fn labels(query: &str, w: f32) -> Vec<&'static str> {
    form(query, w)
        .into_iter()
        .filter_map(|i| match i {
            FormItem::Field(d) => Some(d.label),
            _ => None,
        })
        .collect()
}

#[test]
fn every_schema_key_has_exactly_one_display_entry() {
    for f in config::schema() {
        assert_eq!(DISPLAY.iter().filter(|d| d.key == f.key).count(), 1, "{}", f.key);
    }
    assert_eq!(DISPLAY.len(), config::schema().len());
    // Each group title appears once, and the token follows the URL.
    let items = form("", 1280.);
    let groups: Vec<_> = items
        .iter()
        .filter_map(|i| match i {
            FormItem::Group(g) => Some(*g),
            _ => None,
        })
        .collect();
    assert_eq!(
        groups,
        [
            "Connection",
            "Folders",
            "Appearance",
            "Save sync",
            "Downloads and uploads",
            "App"
        ]
    );
    assert_eq!(items[2], FormItem::Field(&TOKEN));
    assert!(DISPLAY.iter().all(|d| !d.label.is_empty()));
    // Help is a tooltip; a row whose label says it all has none.
    let bare: Vec<_> = DISPLAY.iter().filter(|d| d.help.is_empty()).map(|d| d.key).collect();
    assert_eq!(bare, ["romm_url", "roms_root", "saves_dir", "states_dir"]);
    let units: Vec<_> = DISPLAY
        .iter()
        .filter(|d| control(d.key) == Control::Number)
        .map(|d| d.unit)
        .collect();
    assert_eq!(units, ["seconds", "KB/s", "MB", "seconds"]);
    assert_eq!(control("roms_root"), Control::Path);
    assert_eq!(control("theme"), Control::ThemeCards);
    assert_eq!(control("theme_mode"), Control::Choice);
    assert_eq!(option_label("system"), "System");
}

#[test]
fn an_existing_ini_keeps_its_sections_and_keys() {
    let old = "[connection]\nromm_url = http://romm.local\n\n[paths]\nroms_root = /games\nsaves_dir = /s\n\
               states_dir = /t\n\n[behavior]\nsync_enabled = false\nsync_delay_seconds = 5.0\n\
               sort_saves_by_core = false\nsort_states_by_core = false\ndownload_rate_limit_kbps = 0\n\
               upload_chunk_size_mb = 10\nscan_timeout_seconds = 120\nstart_on_login = false\n\
               desktop_notifications = false\ntheme_mode = dark\nauto_update_check = true\n\
               update_include_prereleases = false\ndebug_logging = false\n\n[platform_overrides]\n\
               gba = gba2\n\n[core_overrides]\nMyCore = n64\n";
    let shape = |ini: &str| {
        let mut section = String::new();
        let mut keys: Vec<String> = ini
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                if l.starts_with('[') {
                    section = l.to_string();
                    return None;
                }
                Some(format!("{section}{}", l.split('=').next().unwrap().trim()))
            })
            .collect();
        keys.sort();
        keys
    };
    let path = std::env::temp_dir().join(format!("romhop-settings-{}.ini", std::process::id()));
    std::fs::write(&path, old).unwrap();
    let mut vm = SettingsVm::new(config::load_settings(&path), false);
    vm.set_edit("sync_enabled", "true");
    config::save_settings(&vm.apply().unwrap().settings, &path).unwrap();
    let new = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    // `theme` is the one key an old file gets added.
    let mut want = shape(old);
    want.push("[behavior]theme".into());
    want.sort();
    assert_eq!(shape(&new), want);
    assert!(new.contains("sync_enabled = true") && new.contains("gba = gba2"));
}

#[test]
fn save_bar_follows_edits_and_the_save_result() {
    let mut vm = vm();
    let bar = |vm: &SettingsVm| (vm.save_bar().text(), vm.save_bar().can_act());
    assert_eq!(bar(&vm), (None, false));
    vm.set_edit("romm_url", "http://x");
    assert_eq!(bar(&vm), (Some("1 unsaved change".into()), true));
    vm.set_token_edit("t");
    assert_eq!(bar(&vm).0.unwrap(), "2 unsaved changes");

    let out = vm.apply().unwrap();
    assert_eq!(vm.save_bar(), SaveBar::Saving);
    assert_eq!(
        (vm.save_bar().save_label(), vm.save_bar().can_act()),
        ("Saving…", false)
    );
    vm.save_failed("disk full".into());
    assert_eq!(bar(&vm), (Some("Not saved. disk full".into()), true));
    assert!(vm.is_dirty(), "a failed save keeps the edits");

    vm.apply().unwrap();
    vm.save_ok(out.settings.clone(), true, None);
    assert_eq!(bar(&vm), (Some("Settings saved".into()), false));
    // The echo of our own save keeps the message; the next edit ends it.
    vm.saved(out.settings.clone(), true);
    assert_eq!(vm.save_bar(), SaveBar::Saved);
    vm.set_edit("romm_url", "http://y");
    assert_eq!(vm.save_bar(), SaveBar::Dirty(1));

    vm.apply().unwrap();
    vm.save_ok(out.settings, true, Some("ROMs folder is not writable.".into()));
    assert_eq!(bar(&vm).0.unwrap(), "Saved. ROMs folder is not writable.");
}

#[test]
fn an_invalid_value_names_its_field_until_edited() {
    let mut vm = vm();
    vm.set_edit("download_rate_limit_kbps", "fast");
    vm.set_edit("sync_delay_seconds", "5s");
    // The first one in form order.
    let bad = vm.apply().unwrap_err();
    assert_eq!((bad.key, bad.message.as_str()), ("sync_delay_seconds", BAD_NUMBER));
    assert_eq!(vm.save_bar().text().unwrap(), "Not saved. Fix the marked field.");
    assert!(vm.save_bar().can_act());
    vm.set_edit("sync_delay_seconds", "5");
    assert!(vm.invalid().is_none());
    assert_eq!(vm.apply().unwrap_err().key, "download_rate_limit_kbps");
}

#[test]
fn apply_coerces_edits_and_keeps_hidden_fields() {
    let mut s = config::default_settings();
    s.platform_overrides.insert("gba".into(), "Game Boy Advance".into());
    let mut vm = SettingsVm::new(s.clone(), false);
    vm.set_edit("download_rate_limit_kbps", " 512 ");
    vm.set_edit("sync_enabled", "true");
    vm.set_edit("theme_mode", "dark");
    let out = vm.apply().unwrap();
    assert_eq!(out.settings.download_rate_limit_kbps, 512);
    assert!(out.settings.sync_enabled);
    assert_eq!(out.settings.theme_mode, "dark");
    assert_eq!(out.settings.platform_overrides, s.platform_overrides);
    assert_eq!(out.token, None);
    // Setting a field back to its saved text clears the edit.
    let mut vm = SettingsVm::new(s, false);
    vm.set_edit("romm_url", "https://x");
    vm.set_edit("romm_url", "");
    assert!(!vm.is_dirty());
}

#[test]
fn token_blank_keeps_filled_is_trimmed_never_in_settings() {
    let mut vm = SettingsVm::new(config::default_settings(), true);
    assert_eq!(vm.token_placeholder(), "Stored. Leave empty to keep it.");
    assert_eq!(vm.apply().unwrap().token, None);
    vm.set_token_edit("  rmm_new  ");
    assert!(vm.is_dirty() && vm.is_edited(TOKEN_KEY));
    let out = vm.apply().unwrap();
    assert_eq!(out.token.as_deref(), Some("rmm_new"));
    assert!(!config::format_ini(&out.settings).contains("rmm_new"));
    assert_eq!(self::vm().token_placeholder(), "rmm_…");
}

#[test]
fn discard_drops_edits_and_sync_toggle_is_mirrored() {
    let mut s = config::default_settings();
    s.romm_url = "https://original".into();
    let mut vm = SettingsVm::new(s, false);
    vm.set_edit("romm_url", "https://edited");
    vm.set_token_edit("tok");
    vm.reset();
    assert!(!vm.is_dirty());
    assert_eq!(vm.value("romm_url"), "https://original");
    vm.set_edit("sync_enabled", "false");
    vm.set_sync_enabled(true);
    assert_eq!(vm.value("sync_enabled"), "true");
    assert!(vm.saved_settings().sync_enabled);
}

#[test]
fn search_matches_label_help_and_group_and_tools_moves_into_the_form() {
    assert_eq!(labels("ROMS FOLDER", 1280.), ["ROMs folder"]);
    assert_eq!(labels("keyring", 1280.), ["API token"]);
    assert_eq!(
        labels("folders", 1280.),
        ["ROMs folder", "Saves folder", "States folder"]
    );
    assert_eq!(labels("", 1280.).len(), DISPLAY.len() + 1);
    assert!(form("wallpaper", 820.).is_empty());
    assert_eq!(form("", 1079.).last(), Some(&FormItem::Tools));
    assert_ne!(form("", 1080.).last(), Some(&FormItem::Tools));
}

#[test]
fn scan_needs_a_folder_and_reports_running_and_failed() {
    let mut vm = vm();
    assert!(!vm.scan_enabled());
    let mut s = config::default_settings();
    s.roms_root = PathBuf::from("/games");
    vm.saved(s, false);
    assert!(vm.scan_enabled());
    vm.begin_scan();
    assert!(!vm.scan_enabled());
    assert_eq!(vm.scan_label(), "Scanning…");
    vm.finish_scan(Err("could not reach romm.local.".into()));
    assert!(vm.scan_enabled());
    assert_eq!(vm.scan_label(), "Scan local library");
    assert_eq!(
        vm.scan_error_text().unwrap(),
        "Scan failed: could not reach romm.local. Check the connection, then scan again."
    );
    vm.begin_scan();
    assert_eq!(vm.scan_error_text(), None);
}

#[test]
fn field_text_matches_core_render_field_but_blanks_unset_paths() {
    let mut s = config::default_settings();
    s.roms_root = PathBuf::new();
    s.sync_delay_seconds = 8.0;
    assert_eq!(field_text(&s, "roms_root"), "");
    assert_eq!(
        field_text(&s, "sync_delay_seconds"),
        config::render_field(&s, "sync_delay_seconds")
    );
    s.roms_root = PathBuf::from("/games");
    assert_eq!(field_text(&s, "roms_root"), "/games");
}
