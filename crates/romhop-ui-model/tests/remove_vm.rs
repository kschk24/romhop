use romhop_core::Rom;
use romhop_ui_model::services::RemoveSummary;
use romhop_ui_model::vm::remove::{ConfirmTier, RemoveVm};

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
    assert_eq!(vm.title(), "Remove G1 from your local library?");

    let mut vm2 = RemoveVm::new(vec![rom(1, false), rom(2, true), rom(3, false)]);
    assert_eq!(vm2.tier(), ConfirmTier::Strong);
    assert_eq!(vm2.local_only().iter().map(|r| r.id).collect::<Vec<_>>(), vec![2]);
    assert!(!vm2.can_confirm());
    vm2.set_understood(true);
    assert!(vm2.can_confirm());
    assert_eq!(vm2.title(), "Remove 3 games from your local library?");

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
