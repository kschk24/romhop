use romhop_ui_model::services::ScanSummary;
use romhop_ui_model::vm::scan::ScanVm;

#[test]
fn headline_counts_matched_and_unmatched() {
    let vm = ScanVm::new(ScanSummary {
        matched: 4,
        unmatched: vec!["Unknown Game".into()],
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
        unmatched: vec!["Zelda".into(), "Action".into(), "Mario".into()],
        collisions: 0,
    });
    assert_eq!(vm.unmatched(), vec!["Action", "Mario", "Zelda"]);
}
