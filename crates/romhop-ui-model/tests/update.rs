//! Update banner rules (TASK-072.12), ported from Python tests/test_gui_update_flow.py.
use romhop_ui_model::events::UpdateEvent;
use romhop_ui_model::services::UpdateInfo;
use romhop_ui_model::vm::update::{BannerState, UpdateVm, should_check_on_start};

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
