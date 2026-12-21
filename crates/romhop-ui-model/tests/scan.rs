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

fn ug(name: &str) -> romhop_ui_model::UnmatchedGame {
    romhop_ui_model::UnmatchedGame {
        game_name: name.into(),
        system: "snes".into(),
        platform_slug: "snes".into(),
    }
}
