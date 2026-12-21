use romhop_ui_model::events::UploadEvent;
use romhop_ui_model::services::ScanSummary;
use romhop_ui_model::vm::scan::ScanVm;

#[test]
fn headline_counts_matched_and_unmatched() {
    let vm = ScanVm::new(ScanSummary {
        matched: 4,
        unmatched: vec![ug("Unknown Game")],
        collisions: 0,
    });
    assert_eq!(vm.headline(), "Matched 4 games. 1 not found in RomM.");
}

#[test]
fn headline_with_no_unmatched() {
    let vm = ScanVm::new(ScanSummary {
        matched: 2,
        unmatched: vec![],
        collisions: 0,
    });
    assert_eq!(vm.headline(), "Matched 2 games. 0 not found in RomM.");
}

#[test]
fn unmatched_is_sorted() {
    let vm = ScanVm::new(ScanSummary {
        matched: 0,
        unmatched: vec![ug("Zelda"), ug("Action"), ug("Mario")],
        collisions: 0,
    });
    let names: Vec<String> = vm.unmatched().into_iter().map(|g| g.game_name).collect();
    assert_eq!(names, vec!["Action", "Mario", "Zelda"]);
}

fn vm3() -> ScanVm {
    ScanVm::new(ScanSummary {
        matched: 1,
        unmatched: vec![ug("C"), ug("A"), ug("B")],
        collisions: 2,
    })
}

#[test]
fn collisions_in_headline_and_section() {
    let vm = vm3();
    assert_eq!(
        vm.headline(),
        "Matched 1 games. 3 not found in RomM. 2 name collisions."
    );
    assert!(vm.collisions_text().unwrap().contains('2'));
    let none = ScanVm::new(ScanSummary::default());
    assert_eq!(none.collisions_text(), None);
    assert!(!none.headline().contains("collision"));
}

#[test]
fn unmatched_line_has_system_and_hint() {
    let line = vm3().unmatched_line(0);
    assert!(line.contains("snes") && line.contains("rescan in RomM or rename"));
}

#[test]
fn selection_click_range_and_select_all() {
    let mut vm = vm3();
    assert!(vm.click(0, false));
    vm.click(2, true);
    assert!(vm.is_selected(1));
    assert_eq!(vm.selected_candidates().len(), 3);
    assert_eq!(vm.selected_candidates()[0].game_name, "A");
    let mut vm = vm3();
    vm.select_all();
    assert_eq!(vm.selected_candidates().len(), 3);
    vm.click(1, false);
    vm.shift_released();
    assert_eq!(vm.selected_candidates().len(), 2);
}

#[test]
fn upload_progress_log_and_platform_prompt() {
    let mut vm = vm3();
    assert!(vm.on_upload_event(&UploadEvent::ItemStarted {
        index: 1,
        total: 3,
        game_name: "A".into()
    }));
    assert_eq!(vm.progress_text().unwrap(), "Uploading A (1/3)\u{2026}");
    assert!(vm.on_upload_event(&UploadEvent::Progress {
        game_name: "A".into(),
        sent: 50,
        total: 200
    }));
    assert_eq!(vm.progress_text().unwrap(), "A (1/3) \u{b7} 50 B / 200 B \u{b7} 25%");
    vm.on_upload_event(&UploadEvent::Message {
        is_error: true,
        message: "platform snes not found in RomM".into(),
    });
    assert_eq!(vm.platform_create_prompt().unwrap(), "Create platform snes?");
    vm.on_upload_event(&UploadEvent::Message {
        is_error: true,
        message: "disk full".into(),
    });
    assert_eq!(vm.log().len(), 2);
    vm.on_upload_event(&UploadEvent::BatchFinished { cancelled: false });
    assert_eq!(vm.progress_text(), None);
    assert_eq!(vm.log().last().unwrap(), "Upload complete");
}

fn ug(name: &str) -> romhop_ui_model::UnmatchedGame {
    romhop_ui_model::UnmatchedGame {
        game_name: name.into(),
        system: "snes".into(),
        platform_slug: "snes".into(),
    }
}
