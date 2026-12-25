use std::sync::Arc;

use romhop_ui_model::events::UpdateEvent;
use romhop_ui_model::fakes::{downloads_state, queued_game};
use romhop_ui_model::services::UpdateInfo;
use romhop_ui_model::vm::update::{
    BannerButton as B, BannerState, ManualOutcome, Retry, UpdateAction, UpdateVm, should_check_on_start,
};
use romhop_ui_model::{Current, DownloadsState, Halt, Phase, Problem, QueueEntry, Rom};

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

/// One game downloads, maybe with the update row behind it.
fn downloading(update_row: bool) -> DownloadsState {
    let mut state = waiting(update_row, Halt::None);
    state.current = Some(Current {
        game: Arc::new(queued_game(Rom::default())),
        done: 0,
        total: None,
        phase: Phase::Downloading,
        resumes: false,
    });
    state
}

/// Nothing downloads; a game waits, maybe with the update row behind it.
fn waiting(update_row: bool, halt: Halt) -> DownloadsState {
    let mut state = downloads_state();
    let mut entries = vec![QueueEntry::Game(queued_game(Rom::default()))];
    if update_row {
        entries.push(QueueEntry::Update { version: None });
    }
    state.waiting = entries.into();
    state.halt = halt;
    state
}

fn idle() -> DownloadsState {
    downloads_state()
}

fn available(version: &str) -> UpdateVm {
    let mut vm = UpdateVm::new();
    vm.apply(&UpdateEvent::Available(info(version)));
    vm
}

#[test]
fn update_blocked_with_hint_while_downloads_run() {
    let mut vm = UpdateVm::new();
    assert_eq!(vm.action(), None);
    vm.apply(&UpdateEvent::Available(info("0.4.0")));
    assert_eq!(vm.action(), Some(UpdateAction::InstallNow));
    assert_eq!(vm.hint(), "");
    vm.apply_downloads(&downloading(false));
    assert_eq!(vm.action(), Some(UpdateAction::Blocked));
    assert_eq!(vm.hint(), "Downloads are running.");
    vm.apply_downloads(&idle());
    assert_eq!(vm.action(), Some(UpdateAction::InstallNow));
    // The next game is about to start.
    vm.apply_downloads(&waiting(false, Halt::None));
    assert_eq!(vm.action(), Some(UpdateAction::Blocked));
}

#[test]
fn a_paused_or_stopped_queue_offers_the_update_now() {
    let mut vm = available("0.4.0");
    for halt in [Halt::Paused, Halt::Problem(Problem::Unreachable)] {
        for update_row in [false, true] {
            vm.apply_downloads(&waiting(update_row, halt.clone()));
            assert_eq!(vm.action(), Some(UpdateAction::InstallNow), "{halt:?} {update_row}");
            assert_eq!(vm.message(), "v0.4.0 available");
        }
    }
}

#[test]
fn queue_update_is_only_offered_while_blocked() {
    let mut vm = available("0.4.0");
    assert_eq!(vm.request_queue(), None);
    vm.apply_downloads(&downloading(false));
    assert_eq!(vm.request_queue().as_deref(), Some("0.4.0"));
    vm.apply_downloads(&downloading(true));
    assert_eq!(vm.action(), Some(UpdateAction::Queued));
    assert_eq!(vm.request_queue(), None);
}

#[test]
fn update_reached_returns_queued_update_once() {
    let mut vm = queued("0.4.0");
    // "Later" hides the banner but the queued update still installs
    vm.dismiss();
    assert_eq!(vm.update_reached().map(|i| i.version), Some("0.4.0".to_string()));
    vm.begin_install(&info("0.4.0"));
    assert_eq!(vm.update_reached(), None);
    assert!(!vm.take_recheck(), "it is on its way");
}

#[test]
fn a_removed_update_row_forgets_the_update() {
    let mut vm = queued("0.4.0");
    vm.apply_downloads(&idle());
    assert_eq!(vm.action(), Some(UpdateAction::InstallNow));
    assert_eq!(vm.update_reached(), None);
}

#[test]
fn reached_without_remembered_update_rechecks_and_installs_found_update() {
    // Fresh VM = app restarted with a persisted row: nothing remembered.
    let mut vm = UpdateVm::new();
    assert_eq!(vm.update_reached(), None);
    assert!(vm.take_recheck());
    assert!(!vm.take_recheck(), "only once");
    assert!(vm.take_install_ready().is_none());
    vm.apply(&UpdateEvent::Available(info("0.5.0")));
    assert_eq!(vm.take_install_ready().map(|i| i.version), Some("0.5.0".to_string()));
    assert!(vm.take_install_ready().is_none());
    assert!(!vm.take_continue());
}

#[test]
fn recheck_that_finds_nothing_installs_nothing_and_the_games_go_on() {
    for answer in [UpdateEvent::UpToDate, UpdateEvent::CheckFailed("offline".into())] {
        let mut vm = UpdateVm::new();
        vm.update_reached();
        assert!(vm.take_recheck());
        vm.apply(&answer);
        assert!(vm.take_continue());
        assert!(!vm.take_continue(), "once");
        vm.apply(&UpdateEvent::Available(info("0.5.0")));
        assert!(vm.take_install_ready().is_none());
    }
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
    vm.apply(&UpdateEvent::CheckFailed("offline".into()));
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
    vm.apply_downloads(&downloading(false));
    assert_eq!(vm.buttons(), vec![B::QueueUpdate, B::Later]);
    vm.request_queue();
    vm.apply_downloads(&downloading(true));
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
    vm.apply(&UpdateEvent::CheckFailed("offline".into()));
    assert_eq!(vm.retry(), Some(Retry::Check));

    vm.apply(&UpdateEvent::Available(info("1.3.0")));
    vm.begin_install(&info("1.3.0"));
    assert_eq!(vm.state(), &BannerState::Downloading { percent: 0 }, "no second click");
    vm.apply(&UpdateEvent::Failed("disk full".into()));
    assert_eq!(vm.retry(), Some(Retry::Install(info("1.3.0"))));

    // A later failed check is a check again.
    vm.apply(&UpdateEvent::UpToDate);
    vm.apply(&UpdateEvent::CheckFailed("offline".into()));
    assert_eq!(vm.retry(), Some(Retry::Check));
}

/// An update queued behind a download.
fn queued(version: &str) -> UpdateVm {
    let mut vm = available(version);
    vm.apply_downloads(&downloading(false));
    vm.request_queue();
    vm.apply_downloads(&downloading(true));
    vm
}

/// The queue reached the queued update, whose install runs.
fn reached() -> UpdateVm {
    let mut vm = queued("0.4.0");
    let info = vm.update_reached().expect("the queued update");
    vm.begin_install(&info);
    vm
}

#[test]
fn a_queued_install_restarts_once_staged() {
    let mut vm = reached();
    assert!(!vm.take_restart(), "not staged yet");
    vm.apply(&UpdateEvent::ReadyToRestart);
    assert!(vm.take_restart());
    assert!(!vm.take_restart(), "only once");
    assert!(!vm.take_continue());
}

#[test]
fn a_failed_queued_install_lets_the_games_go_on() {
    let mut vm = reached();
    vm.apply(&UpdateEvent::Failed("offline".into()));
    assert!(vm.take_continue());
    assert!(!vm.take_continue(), "once");
    // "Try again": games run again, so it waits for "Restart now".
    assert_eq!(vm.retry(), Some(Retry::Install(info("0.4.0"))));
    vm.begin_install(&info("0.4.0"));
    vm.apply(&UpdateEvent::ReadyToRestart);
    assert!(!vm.take_restart());
    assert_eq!(vm.buttons(), vec![B::RestartNow, B::Later]);
}

#[test]
fn a_failed_restart_lets_the_games_go_on() {
    let mut vm = reached();
    vm.apply(&UpdateEvent::ReadyToRestart);
    assert!(vm.take_restart());
    vm.apply(&UpdateEvent::Failed("installer".into()));
    assert!(vm.take_continue());
}

#[test]
fn an_install_started_by_hand_restarts_when_the_queue_reaches_its_row() {
    let mut vm = available("0.4.0");
    vm.begin_install(&info("0.4.0"));
    assert_eq!(vm.update_reached(), None);
    assert!(!vm.take_recheck());
    vm.apply(&UpdateEvent::ReadyToRestart);
    assert!(vm.take_restart());

    let mut vm = available("0.4.0");
    vm.apply(&UpdateEvent::ReadyToRestart);
    assert_eq!(vm.update_reached(), None);
    assert!(vm.take_restart());
}

#[test]
fn recheck_restarts_too_but_a_clicked_update_does_not() {
    let mut vm = UpdateVm::new();
    vm.update_reached();
    vm.take_recheck();
    vm.apply(&UpdateEvent::Available(info("0.5.0")));
    vm.apply(&UpdateEvent::ReadyToRestart);
    assert!(vm.take_restart());

    let mut vm = available("0.5.0");
    vm.begin_install(&info("0.5.0"));
    vm.apply(&UpdateEvent::ReadyToRestart);
    assert!(!vm.take_restart());
}

#[test]
fn later_while_the_queue_waits_lets_the_games_go_on() {
    let mut vm = queued("0.4.0");
    vm.update_reached();
    vm.apply(&UpdateEvent::Available(info("0.4.0")));
    vm.dismiss();
    assert!(vm.take_continue());
    vm.apply(&UpdateEvent::ReadyToRestart);
    assert!(!vm.take_restart());
}

#[test]
fn a_second_check_does_not_undo_a_running_install() {
    let mut vm = UpdateVm::new();
    let info = UpdateInfo {
        version: "1.3.0".into(),
        prerelease: false,
        notes_url: String::new(),
    };
    vm.apply(&UpdateEvent::Available(info.clone()));
    assert!(vm.update_reached().is_none(), "nothing was queued by hand");
    assert!(vm.take_recheck());
    vm.begin_install(&info);
    let late = [
        UpdateEvent::UpToDate,
        UpdateEvent::Available(info),
        UpdateEvent::CheckFailed("offline".into()),
    ];
    for answer in &late {
        vm.apply(answer);
        assert_eq!(vm.state(), &BannerState::Downloading { percent: 0 });
        assert!(!vm.take_continue(), "{answer:?}");
    }
    vm.apply(&UpdateEvent::ReadyToRestart);
    for answer in &late {
        vm.apply(answer);
        assert_eq!(vm.state(), &BannerState::ReadyToRestart);
    }
    assert!(vm.take_restart());
}

#[test]
fn later_during_the_queues_check_installs_nothing_found_afterwards() {
    let mut vm = UpdateVm::new();
    vm.update_reached();
    assert!(vm.take_recheck());
    vm.dismiss();
    vm.apply(&UpdateEvent::Available(info("0.5.0")));
    assert!(vm.take_install_ready().is_none());
}

/// Starting the installer can take many seconds. A second click then found nothing to install.
#[test]
fn restart_starts_once_and_offers_no_button_meanwhile() {
    let mut vm = available("0.4.0");
    assert!(!vm.begin_restart(), "nothing is staged");
    vm.begin_install(&info("0.4.0"));
    vm.apply(&UpdateEvent::ReadyToRestart);
    assert!(vm.begin_restart());
    assert!(!vm.begin_restart(), "once");
    assert!(vm.buttons().is_empty());
    assert_eq!(vm.message(), "Installing update\u{2026} romhop closes and opens again");

    // Neither a late check nor the queue changes that.
    vm.apply(&UpdateEvent::UpToDate);
    vm.apply(&UpdateEvent::Available(info("0.4.0")));
    assert_eq!(vm.update_reached(), None);
    assert!(!vm.take_recheck() && !vm.take_restart());
    assert_eq!(vm.state(), &BannerState::Restarting);

    vm.apply(&UpdateEvent::Failed("installer".into()));
    assert_eq!(vm.retry(), Some(Retry::Install(info("0.4.0"))));
    assert!(vm.take_continue());
}
