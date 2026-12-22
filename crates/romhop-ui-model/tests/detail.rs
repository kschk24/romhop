//! Detail panel view-model rules (TASK-072.04). Checklist: Python tests/test_gui_detail_panel.py.
use romhop_core::Rom;
use romhop_ui_model::services::RomDetail;
use romhop_ui_model::vm::detail::{DetailAction, DetailVm, TextBlock};

fn rom(id: i64, name: &str) -> Rom {
    Rom {
        id,
        name: name.to_string(),
        platform_slug: "snes".to_string(),
        ..Default::default()
    }
}

fn detail(summary: Option<&str>) -> RomDetail {
    RomDetail {
        summary: summary.map(str::to_string),
        romm_url: "https://romm.example/rom/1".to_string(),
        ..Default::default()
    }
}

#[test]
fn title_drops_tag_groups_and_trims() {
    let mut vm = DetailVm::new();
    vm.show(rom(1, "Sonic (USA) (Rev 1)"), false);
    assert_eq!(vm.title(), "Sonic");
    vm.show(rom(2, "Zelda (Europe) [!]"), false);
    assert_eq!(vm.title(), "Zelda [!]");
    vm.show(rom(3, "Unclosed (tail"), false);
    assert_eq!(vm.title(), "Unclosed (tail");
}

#[test]
fn fields_show_rom_values_and_omit_empty_ones() {
    let mut vm = DetailVm::new();
    let mut r = rom(1, "Sonic");
    r.platform_name = Some("Super Nintendo".to_string());
    r.regions = vec!["USA".into(), "Europe".into()];
    r.languages = vec![];
    r.revision = Some("Rev 1".to_string());
    vm.show(r, false);
    assert_eq!(
        vm.fields(),
        vec![
            ("Platform".to_string(), "Super Nintendo".to_string()),
            ("Regions".to_string(), "USA, Europe".to_string()),
            ("Revision".to_string(), "Rev 1".to_string()),
        ]
    );
}

#[test]
fn fields_platform_falls_back_to_slug_and_detail_rows_need_detail() {
    let mut vm = DetailVm::new();
    vm.show(rom(1, "Sonic"), false);
    assert_eq!(vm.fields(), vec![("Platform".to_string(), "snes".to_string())]);
    vm.set_detail(
        1,
        RomDetail {
            size_bytes: Some(1536),
            release_year: Some(1991),
            genres: vec!["Platformer".into(), "Action".into()],
            ..detail(None)
        },
    );
    let rows = vm.fields();
    assert!(rows.contains(&("Size".to_string(), "1.5 KB".to_string())));
    assert!(rows.contains(&("Year".to_string(), "1991".to_string())));
    assert!(rows.contains(&("Genres".to_string(), "Platformer, Action".to_string())));
}

#[test]
fn late_detail_for_another_game_is_ignored() {
    let mut vm = DetailVm::new();
    vm.show(rom(1, "Sonic"), false);
    vm.show(rom(2, "Mario"), false);
    vm.set_detail(1, detail(Some("old game")));
    assert_eq!(vm.text_block(), TextBlock::Loading);
    vm.set_detail(2, detail(Some("Mario summary")));
    assert_eq!(vm.text_block(), TextBlock::Summary("Mario summary".to_string()));
}

#[test]
fn showing_a_new_game_drops_the_previous_detail() {
    let mut vm = DetailVm::new();
    vm.show(rom(1, "Sonic"), false);
    vm.set_detail(1, detail(Some("Fast.")));
    vm.show(rom(2, "Mario"), false);
    assert_eq!(vm.text_block(), TextBlock::Loading);
    assert!(!vm.actions().contains(&DetailAction::OpenInRomm));
}

#[test]
fn failed_fetch_shows_error_text_for_focused_game_only() {
    let mut vm = DetailVm::new();
    vm.show(rom(1, "Sonic"), false);
    vm.set_failed(9);
    assert_eq!(vm.text_block(), TextBlock::Loading);
    vm.set_failed(1);
    assert_eq!(vm.text_block(), TextBlock::Failed);
}

#[test]
fn text_block_is_empty_without_text_or_focus() {
    let mut vm = DetailVm::new();
    assert_eq!(vm.text_block(), TextBlock::Empty);
    vm.show(rom(1, "Sonic"), false);
    vm.set_detail(1, detail(Some("")));
    assert_eq!(vm.text_block(), TextBlock::Empty);
}

#[test]
fn actions_not_downloaded_offer_download_only_until_detail_loads() {
    let mut vm = DetailVm::new();
    assert!(vm.actions().is_empty());
    vm.show(rom(1, "Sonic"), false);
    assert_eq!(vm.actions(), vec![DetailAction::Download]);
    vm.set_detail(1, detail(None));
    assert_eq!(vm.actions(), vec![DetailAction::Download, DetailAction::OpenInRomm]);
}

#[test]
fn actions_downloaded_offer_pull_and_folder_not_download() {
    let mut vm = DetailVm::new();
    vm.show(rom(1, "Sonic"), true);
    assert_eq!(
        vm.actions(),
        vec![DetailAction::Pull, DetailAction::OpenFolder, DetailAction::Remove]
    );
    vm.set_detail(1, detail(None));
    assert_eq!(
        vm.actions(),
        vec![
            DetailAction::Pull,
            DetailAction::OpenInRomm,
            DetailAction::OpenFolder,
            DetailAction::Remove
        ]
    );
}

#[test]
fn clear_resets_everything() {
    let mut vm = DetailVm::new();
    vm.show(rom(1, "Sonic"), true);
    vm.set_detail(1, detail(Some("Fast.")));
    vm.clear();
    assert!(vm.rom().is_none());
    assert_eq!(vm.text_block(), TextBlock::Empty);
    assert!(vm.actions().is_empty());
    assert!(vm.fields().is_empty());
}

#[test]
fn platform_row_uses_service_name_for_focused_game_only() {
    let mut vm = DetailVm::new();
    vm.show(rom(1, "Sonic"), false);
    vm.set_platform_name(9, "Wrong".to_string());
    assert_eq!(vm.fields()[0].1, "snes");
    vm.set_platform_name(1, "Super Nintendo".to_string());
    assert_eq!(vm.fields()[0], ("Platform".to_string(), "Super Nintendo".to_string()));
    vm.show(rom(2, "Mario"), false);
    assert_eq!(vm.fields()[0].1, "snes");
}

#[test]
fn long_summary_collapses_with_toggle_and_resets_on_new_game() {
    let mut vm = DetailVm::new();
    vm.show(rom(1, "Sonic"), false);
    vm.set_detail(1, detail(Some("short\ntext")));
    assert!(!vm.summary_collapsible());
    assert!(!vm.summary_collapsed());
    vm.set_detail(1, detail(Some(&"word ".repeat(200))));
    assert!(vm.summary_collapsible());
    assert!(vm.summary_collapsed());
    assert_eq!(vm.summary_toggle_label(), "Show more");
    vm.toggle_summary();
    assert!(!vm.summary_collapsed());
    assert_eq!(vm.summary_toggle_label(), "Show less");
    vm.show(rom(2, "Mario"), false);
    vm.set_detail(2, detail(Some(&"word ".repeat(200))));
    assert!(vm.summary_collapsed());
    // Explicit newlines count as lines too.
    vm.set_detail(2, detail(Some(&"a\n".repeat(11))));
    assert!(vm.summary_collapsible());
    vm.set_detail(2, detail(Some(&"a\n".repeat(10))));
    assert!(!vm.summary_collapsible());
}

#[test]
fn remove_only_offered_when_downloaded() {
    let mut vm = DetailVm::new();
    vm.show(rom(1, "Sonic"), false);
    assert!(!vm.actions().contains(&DetailAction::Remove));
    vm.set_downloaded(1, true);
    assert!(vm.actions().contains(&DetailAction::Remove));
}

#[test]
fn mark_removed_clears_downloaded_of_focused_game_only() {
    let mut vm = DetailVm::new();
    vm.show(rom(1, "Sonic"), true);
    vm.mark_removed(&[2, 3]);
    assert!(vm.actions().contains(&DetailAction::Remove), "other ids leave it alone");
    vm.mark_removed(&[3, 1]);
    assert!(!vm.actions().contains(&DetailAction::Remove));
    assert!(vm.actions().contains(&DetailAction::Download));
}

#[test]
fn retry_goes_back_to_loading_only_after_a_failure() {
    let mut vm = DetailVm::new();
    assert!(vm.retry().is_none());
    vm.show(rom(1, "Sonic"), false);
    assert!(vm.retry().is_none(), "still loading");
    vm.set_failed(1);
    assert_eq!(vm.retry().map(|r| r.id), Some(1));
    assert_eq!(vm.text_block(), TextBlock::Loading);
}

#[test]
fn toggle_appears_only_above_ten_lines_of_32_characters() {
    let mut vm = DetailVm::new();
    vm.show(rom(1, "Sonic"), false);
    vm.set_detail(1, detail(Some(&"a".repeat(320))));
    assert!(!vm.summary_collapsible());
    vm.set_detail(1, detail(Some(&"a".repeat(321))));
    assert!(vm.summary_collapsible());
}
