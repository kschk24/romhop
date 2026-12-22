//! "5 left" counts the whole queue, not the batch: games added mid-run form a later batch.
use romhop_ui_model::vm::download::DownloadVm;
use romhop_ui_model::{DownloadEvent, QueueEvent};

fn queued(vm: &mut DownloadVm, pending: usize) {
    vm.apply_queue(&QueueEvent::Changed {
        pending,
        update_queued: false,
    });
}

fn batch(vm: &mut DownloadVm, total: usize) {
    vm.apply(&DownloadEvent::BatchStarted { total });
    vm.apply(&DownloadEvent::ItemStarted {
        rom_id: 1,
        name: "Frog".into(),
        index: 1,
        total,
    });
}

#[test]
fn games_left_include_those_added_mid_run() {
    let mut vm = DownloadVm::new();
    batch(&mut vm, 1);
    queued(&mut vm, 5);
    assert_eq!(vm.running_label(), "5 left \u{b7} Frog");

    queued(&mut vm, 4);
    batch(&mut vm, 4);
    assert_eq!(vm.running_label(), "4 left \u{b7} Frog");

    queued(&mut vm, 1);
    batch(&mut vm, 1);
    assert_eq!(vm.running_label(), "Frog");
}
