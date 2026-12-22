use romhop_core::Rom;
use romhop_ui_model::services::RemoveSummary;
use romhop_ui_model::vm::remove::{ConfirmTier, RemoveOutcome, RemoveVm, outcome};

fn rom(id: i64, missing: bool) -> Rom {
    Rom {
        id,
        name: format!("G{id}"),
        missing_from_fs: missing,
        ..Rom::default()
    }
}

#[test]
fn tiers_gate_confirm_and_list_local_only() {
    let mut vm = RemoveVm::new(vec![rom(1, false)]);
    assert_eq!(vm.tier(), ConfirmTier::Simple);
    assert!(vm.can_confirm());
    assert!(vm.local_only().is_empty());
    assert_eq!(vm.title(), "Remove G1 from this device?");
    assert_eq!(vm.button_label(), "Remove game");
    assert!(vm.message().unwrap().contains("the game again"));
    assert_eq!(vm.warning(), None);

    let mut vm2 = RemoveVm::new(vec![rom(1, false), rom(2, true), rom(3, false)]);
    assert_eq!(vm2.tier(), ConfirmTier::Strong);
    assert_eq!(vm2.local_only().iter().map(|r| r.id).collect::<Vec<_>>(), vec![2]);
    assert!(!vm2.can_confirm());
    vm2.set_understood(true);
    assert!(vm2.can_confirm());
    assert_eq!(vm2.title(), "Remove 3 games from this device?");
    assert_eq!(vm2.button_label(), "Remove 3 games");
    assert_eq!(vm2.message(), None);
    assert!(vm2.warning().unwrap().starts_with("1 of them is not in RomM"));
    assert_eq!(vm2.listed().len(), 1);
    let one = RemoveVm::new(vec![rom(1, true)]);
    assert!(one.warning().unwrap().starts_with("This game is not in RomM"));
    assert!(one.listed().is_empty());

    assert!(!vm.delete_saves());
    vm.set_delete_saves(true);
    assert!(vm.delete_saves());
}

#[test]
fn result_line_lists_errors() {
    let vm = RemoveVm::new(vec![rom(1, false)]);
    let ok = RemoveSummary {
        games_removed: 1,
        ..Default::default()
    };
    assert_eq!(vm.result_line(&ok), "Removed 1 game");
    let kept = RemoveSummary {
        saves_kept: 2,
        ..ok.clone()
    };
    assert_eq!(
        vm.result_line(&kept),
        "Removed 1 game; kept 2 save file(s) that may belong to another game"
    );
    let bad = RemoveSummary {
        games_removed: 2,
        saves_removed: 3,
        errors: vec!["denied".into()],
        ..Default::default()
    };
    let line = vm.result_line(&bad);
    assert!(
        line.contains("2 games") && line.contains("3 save") && line.contains("denied"),
        "{line}"
    );
}

#[test]
fn outcome_keeps_the_dialog_open_on_errors() {
    let summary = |games_removed, errors: &[&str]| RemoveSummary {
        games_removed,
        errors: errors.iter().map(|e| e.to_string()).collect(),
        ..Default::default()
    };
    assert_eq!(outcome(&summary(2, &[])), RemoveOutcome::Done);
    assert_eq!(
        outcome(&summary(0, &["A: denied"])),
        RemoveOutcome::Nothing("Not removed: A: denied".into())
    );
    assert_eq!(
        outcome(&summary(2, &["C: denied"])),
        RemoveOutcome::Partial("2 removed. Not removed: C: denied".into())
    );
}
