use romhop_ui_model::events::UploadEvent;
use romhop_ui_model::services::{ScanSummary, UploadCandidate};
use romhop_ui_model::vm::menu::Move;
use romhop_ui_model::vm::scan::ScanVm;

fn ug(name: &str) -> romhop_ui_model::UnmatchedGame {
    romhop_ui_model::UnmatchedGame {
        game_name: name.into(),
        system: "gc".into(),
        platform_slug: "gc".into(),
    }
}

fn vm(matched: usize, names: &[&str], collisions: usize) -> ScanVm {
    ScanVm::new(ScanSummary {
        matched,
        unmatched: names.iter().map(|n| ug(n)).collect(),
        collisions,
    })
}

#[test]
fn texts() {
    let some = vm(42, &["b", "a"], 2);
    assert_eq!(some.headline(), "42 games found in RomM, 2 not found.");
    assert_eq!(
        some.collisions_text().unwrap(),
        "2 games share a file name. romhop tells their savegames apart by RetroArch core."
    );
    assert_eq!(some.everything_found(), None);
    assert_eq!(some.unmatched()[0].game_name, "a");
    assert_eq!(vm(1, &["a"], 0).headline(), "1 game found in RomM, 1 not found.");
    assert_eq!(vm(1, &[], 0).collisions_text(), None);
    assert_eq!(
        vm(42, &[], 0).everything_found(),
        Some(("All 42 games were found in RomM.".into(), true))
    );
    assert_eq!(
        vm(0, &[], 0).everything_found(),
        Some(("No games found in your ROMs folder.".into(), false))
    );
}

#[test]
fn rows_show_the_display_name_and_upload_the_romm_slug() {
    let mut v = vm(0, &["Pikmin", "Luigi"], 0);
    v.set_platform_name(0, "GameCube".into());
    v.set_platform_name(1, String::new());
    assert_eq!((v.unmatched_line(0), v.unmatched_line(1)), ("GameCube", "gc"));
    v.resolve(&[UploadCandidate {
        game_name: "Pikmin".into(),
        platform_slug: "ngc".into(),
        platform_name: "Nintendo GameCube".into(),
        already_uploaded: false,
    }]);
    assert_eq!(v.unmatched_line(1), "Nintendo GameCube");
    v.select_all();
    let picked = v.selected_candidates();
    assert_eq!(
        (picked[1].platform_slug.as_str(), picked[0].platform_slug.as_str()),
        ("ngc", "gc")
    );
}

#[test]
fn picker_and_batch() {
    let mut v = vm(1, &["C", "A", "B"], 0);
    assert_eq!(v.start(), None);
    v.toggle_cursor(false);
    v.move_cursor(Move::End);
    v.toggle_cursor(true);
    assert_eq!(v.selected_count(), 3);
    v.shift_released();
    v.click(1, true);
    assert_eq!(v.selected_count(), 2);

    assert_eq!(v.start().unwrap().len(), 2);
    assert_eq!(v.start(), None, "no second batch");
    assert!(v.row_disabled(0) && !v.can_select_all());
    for (index, name, ok) in [(1, "A", true), (2, "C", false)] {
        v.apply(&UploadEvent::ItemStarted {
            index,
            total: 2,
            game_name: name.into(),
        });
        v.apply(&UploadEvent::Message {
            is_error: !ok,
            message: format!("line {index}"),
        });
    }
    v.apply(&UploadEvent::Message {
        is_error: true,
        message: "line 3".into(),
    });
    assert_eq!(v.batch().log_tail(), ["line 2", "line 3"]);
    v.apply(&UploadEvent::BatchFinished { cancelled: false });
    assert_eq!(v.batch().outcome().unwrap().text, "1 failed, 1 uploaded");
    assert_eq!((v.unmatched_line(0), v.is_selected(0)), ("In RomM", false));
    assert!(v.is_selected(2) && !v.row_disabled(2));
}
