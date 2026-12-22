//! Update banner rules (TASK-072.12), ported from Python tests/test_gui_update_flow.py.
use romhop_ui_model::events::{DownloadEvent, QueueEvent, UpdateEvent};
use romhop_ui_model::services::UpdateInfo;
use romhop_ui_model::vm::update::{
    BannerButton as B, BannerState, ManualOutcome, Retry, UpdateAction, UpdateVm, should_check_on_start,
};

fn info(version: &str) -> UpdateInfo {
    UpdateInfo {
        version: version.into(),
        prerelease: false,
        notes_url: "https://example.com/n".into(),
    }
}

#[test]
fn available_shows_banner_with_version_and_later_hides_it() {
    let mut vm = UpdateVm::new();
    assert_eq!(vm.state(), &BannerState::Hidden);
    vm.apply(&UpdateEvent::Available(info("0.4.0")));
    assert!(matches!(vm.state(), BannerState::Available(_)));
    assert!(vm.message().contains("0.4.0"));
    vm.dismiss();
    assert_eq!(vm.state(), &BannerState::Hidden);
}

#[test]
fn prerelease_is_marked_in_message() {
    let mut vm = UpdateVm::new();
    let mut pre = info("0.5.0-rc1");
    pre.prerelease = true;
    vm.apply(&UpdateEvent::Available(pre));
    assert!(vm.message().contains("(pre-release)"));
}

#[test]
fn up_to_date_and_checking_keep_banner_hidden() {
    let mut vm = UpdateVm::new();
    vm.apply(&UpdateEvent::Checking);
    assert_eq!(vm.state(), &BannerState::Hidden);
    vm.apply(&UpdateEvent::UpToDate);
    assert_eq!(vm.state(), &BannerState::Hidden);
    assert_eq!(vm.message(), "");
}

#[test]
fn dismissed_version_stays_hidden_but_newer_version_shows() {
    let mut vm = UpdateVm::new();
    vm.apply(&UpdateEvent::Available(info("0.4.0")));
    vm.dismiss();
    vm.apply(&UpdateEvent::Available(info("0.4.0")));
    assert_eq!(vm.state(), &BannerState::Hidden);
    vm.apply(&UpdateEvent::Available(info("0.4.1")));
    assert!(matches!(vm.state(), BannerState::Available(i) if i.version == "0.4.1"));
}

#[test]
fn progress_is_clamped_to_100() {
    let mut vm = UpdateVm::new();
    vm.apply(&UpdateEvent::Downloading { percent: 50 });
    assert_eq!(vm.state(), &BannerState::Downloading { percent: 50 });
    assert!(vm.message().contains("50%"));
    vm.apply(&UpdateEvent::Downloading { percent: 250 });
    assert_eq!(vm.state(), &BannerState::Downloading { percent: 100 });
}

#[test]
fn ready_to_restart_replaces_progress() {
    let mut vm = UpdateVm::new();
    vm.apply(&UpdateEvent::Downloading { percent: 100 });
    vm.apply(&UpdateEvent::ReadyToRestart);
    assert_eq!(vm.state(), &BannerState::ReadyToRestart);
    assert!(vm.message().contains("Restart"));
}

#[test]
fn failure_shows_message_and_does_not_panic() {
    let mut vm = UpdateVm::new();
    vm.apply(&UpdateEvent::Failed("network down".into()));
    assert_eq!(vm.state(), &BannerState::Failed("network down".into()));
    assert_eq!(vm.message(), "Update failed: network down");
}

#[test]
fn startup_check_follows_setting() {
    assert!(should_check_on_start(true));
    assert!(!should_check_on_start(false));
}

fn batch_started() -> DownloadEvent {
    DownloadEvent::BatchStarted { total: 2 }
}

fn batch_finished() -> DownloadEvent {
    DownloadEvent::BatchFinished {
        completed: 2,
        skipped: 0,
        failed: 0,
        cancelled: false,
    }
}

#[test]
fn update_blocked_with_hint_while_downloads_run() {
    let mut vm = UpdateVm::new();
    assert_eq!(vm.action(), None);
    vm.apply(&UpdateEvent::Available(info("0.4.0")));
    assert_eq!(vm.action(), Some(UpdateAction::InstallNow));
    assert_eq!(vm.hint(), "");
    vm.apply_download(&batch_started());
    assert_eq!(vm.action(), Some(UpdateAction::Blocked));
    assert_eq!(vm.hint(), "Downloads are running.");
    vm.apply_download(&batch_finished());
    assert_eq!(vm.action(), Some(UpdateAction::InstallNow));
    // queued items alone also block
    vm.apply_queue(&QueueEvent::Changed {
        pending: 3,
        update_queued: false,
    });
    assert_eq!(vm.action(), Some(UpdateAction::Blocked));
}

#[test]
fn queue_update_is_only_offered_while_blocked() {
    let mut vm = UpdateVm::new();
    vm.apply(&UpdateEvent::Available(info("0.4.0")));
    assert!(!vm.request_queue());
    vm.apply_download(&batch_started());
    assert!(vm.request_queue());
    vm.apply_queue(&QueueEvent::Changed {
        pending: 2,
        update_queued: true,
    });
    assert_eq!(vm.action(), Some(UpdateAction::Queued));
    assert!(!vm.request_queue());
}

#[test]
fn barrier_reached_returns_queued_update_once() {
    let mut vm = UpdateVm::new();
    vm.apply(&UpdateEvent::Available(info("0.4.0")));
    vm.apply_download(&batch_started());
    vm.request_queue();
    vm.apply_queue(&QueueEvent::Changed {
        pending: 1,
        update_queued: true,
    });
    // "Later" hides the banner but the queued update still installs
    vm.dismiss();
    let got = vm.apply_queue(&QueueEvent::UpdateBarrierReached);
    assert_eq!(got.map(|i| i.version), Some("0.4.0".to_string()));
    assert_eq!(vm.apply_queue(&QueueEvent::UpdateBarrierReached), None);
}

#[test]
fn cancel_all_drops_the_queued_update() {
    let mut vm = UpdateVm::new();
    vm.apply(&UpdateEvent::Available(info("0.4.0")));
    vm.apply_download(&batch_started());
    vm.request_queue();
    vm.apply_queue(&QueueEvent::Changed {
        pending: 1,
        update_queued: true,
    });
    vm.apply_queue(&QueueEvent::Changed {
        pending: 0,
        update_queued: false,
    });
    vm.apply_download(&batch_finished());
    assert_eq!(vm.apply_queue(&QueueEvent::UpdateBarrierReached), None);
    assert_eq!(vm.action(), Some(UpdateAction::InstallNow));
}

#[test]
fn barrier_without_remembered_update_rechecks_and_installs_found_update() {
    // Fresh VM = app restarted with a persisted barrier: nothing remembered.
    let mut vm = UpdateVm::new();
    assert_eq!(vm.apply_queue(&QueueEvent::UpdateBarrierReached), None);
    assert!(vm.take_recheck());
    assert!(!vm.take_recheck(), "only once");
    assert!(vm.take_install_ready().is_none());
    vm.apply(&UpdateEvent::Available(info("0.5.0")));
    assert_eq!(vm.take_install_ready().map(|i| i.version), Some("0.5.0".to_string()));
    assert!(vm.take_install_ready().is_none());
}

#[test]
fn recheck_that_finds_nothing_installs_nothing() {
    let mut vm = UpdateVm::new();
    vm.apply_queue(&QueueEvent::UpdateBarrierReached);
    assert!(vm.take_recheck());
    vm.apply(&UpdateEvent::UpToDate);
    vm.apply(&UpdateEvent::Available(info("0.5.0")));
    assert!(vm.take_install_ready().is_none());
}

#[test]
fn manual_check_reports_up_to_date_and_failure_but_startup_check_stays_silent() {
    let mut vm = UpdateVm::new();
    vm.apply(&UpdateEvent::UpToDate);
    assert_eq!(vm.take_manual_outcome(), None, "startup check: no toast");

    vm.begin_manual_check();
    vm.apply(&UpdateEvent::UpToDate);
    assert_eq!(
        vm.take_manual_outcome(),
        Some(ManualOutcome {
            is_error: false,
            message: "romhop is up to date".into()
        })
    );
    assert_eq!(vm.take_manual_outcome(), None, "reported once");

    vm.begin_manual_check();
    vm.apply(&UpdateEvent::Failed("offline".into()));
    let out = vm.take_manual_outcome().unwrap();
    assert!(out.is_error && out.message.contains("offline"));
}

#[test]
fn manual_check_shows_banner_again_after_later_and_needs_no_toast() {
    let mut vm = UpdateVm::new();
    vm.apply(&UpdateEvent::Available(info("0.4.0")));
    vm.dismiss();
    vm.begin_manual_check();
    vm.apply(&UpdateEvent::Available(info("0.4.0")));
    assert!(matches!(vm.state(), BannerState::Available(_)));
    assert_eq!(vm.take_manual_outcome(), None);
}

#[test]
fn every_state_has_its_text_and_buttons() {
    let mut vm = UpdateVm::new();
    assert!(vm.buttons().is_empty());
    vm.apply(&UpdateEvent::Available(info("1.3.0")));
    assert_eq!(
        (vm.message().as_str(), vm.buttons()),
        ("v1.3.0 available", vec![B::Update, B::Later])
    );
    vm.apply_download(&batch_started());
    assert_eq!(vm.buttons(), vec![B::QueueUpdate, B::Later]);
    vm.request_queue();
    vm.apply_queue(&QueueEvent::Changed {
        pending: 1,
        update_queued: true,
    });
    assert_eq!(vm.message(), "v1.3.0 installs after the downloads");
    assert_eq!((vm.hint(), vm.buttons()), ("", vec![B::Later]));
    vm.apply(&UpdateEvent::Downloading { percent: 42 });
    assert_eq!(vm.message(), "Downloading update\u{2026} 42%");
    assert!(vm.buttons().is_empty());
    vm.apply(&UpdateEvent::ReadyToRestart);
    assert_eq!(vm.message(), "Restart to finish the update");
    assert_eq!(vm.buttons(), vec![B::RestartNow, B::Later]);
    vm.apply(&UpdateEvent::Failed("could not reach github.com".into()));
    assert_eq!(vm.buttons(), vec![B::TryAgain, B::Later]);
    assert_eq!(B::QueueUpdate.label(), "Queue update");
    vm.dismiss();
    assert_eq!(vm.state(), &BannerState::Hidden);
}

#[test]
fn try_again_repeats_the_step_that_failed() {
    let mut vm = UpdateVm::new();
    assert_eq!(vm.retry(), None);
    vm.apply(&UpdateEvent::Failed("offline".into()));
    assert_eq!(vm.retry(), Some(Retry::Check));

    vm.apply(&UpdateEvent::Available(info("1.3.0")));
    vm.begin_install(&info("1.3.0"));
    assert_eq!(vm.state(), &BannerState::Downloading { percent: 0 }, "no second click");
    vm.apply(&UpdateEvent::Failed("disk full".into()));
    assert_eq!(vm.retry(), Some(Retry::Install(info("1.3.0"))));

    // A later failed check is a check again.
    vm.apply(&UpdateEvent::UpToDate);
    vm.apply(&UpdateEvent::Failed("offline".into()));
    assert_eq!(vm.retry(), Some(Retry::Check));
}

/// An update queued behind downloads restarts by itself once staged.
fn queued_to_barrier() -> UpdateVm {
    let mut vm = UpdateVm::new();
    vm.apply(&UpdateEvent::Available(info("0.4.0")));
    vm.apply_download(&batch_started());
    vm.request_queue();
    assert!(vm.apply_queue(&QueueEvent::UpdateBarrierReached).is_some());
    vm
}

#[test]
fn barrier_install_restarts_once_staged_even_after_a_retry() {
    let mut vm = queued_to_barrier();
    assert!(!vm.take_restart(), "not staged yet");
    vm.apply(&UpdateEvent::Failed("offline".into()));
    vm.apply(&UpdateEvent::ReadyToRestart);
    assert!(vm.take_restart());
    assert!(!vm.take_restart(), "only once");
}

#[test]
fn barrier_recheck_restarts_too_but_a_clicked_update_does_not() {
    let mut vm = UpdateVm::new();
    vm.apply_queue(&QueueEvent::UpdateBarrierReached);
    vm.take_recheck();
    vm.apply(&UpdateEvent::Available(info("0.5.0")));
    vm.apply(&UpdateEvent::ReadyToRestart);
    assert!(vm.take_restart());

    let mut vm = UpdateVm::new();
    vm.apply(&UpdateEvent::Available(info("0.5.0")));
    vm.begin_install(&info("0.5.0"));
    vm.apply(&UpdateEvent::ReadyToRestart);
    assert!(!vm.take_restart());
}

#[test]
fn later_after_a_failed_barrier_install_cancels_the_restart() {
    let mut vm = queued_to_barrier();
    vm.apply(&UpdateEvent::Failed("offline".into()));
    vm.dismiss();
    vm.apply(&UpdateEvent::ReadyToRestart);
    assert!(!vm.take_restart());
}
