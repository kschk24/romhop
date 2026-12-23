//! The footer (spec §4.4): every row comes from the queue's state and the selection.
use std::sync::Arc;

use romhop_ui_model::fakes::{FakeDownloads, downloads_state, queued_game, sample_roms};
use romhop_ui_model::vm::download::FooterAction::{self, *};
use romhop_ui_model::vm::download::{DownloadVm, settled_line};
use romhop_ui_model::vm::layout;
use romhop_ui_model::{
    ActivityKind, AppEvent, CancelToken, Current, DownloadService, DownloadsState, Error, Halt, LoginMissing, Outcome,
    Phase, Problem, QueueEntry, Rom, RomsRootIssue, RunCounts, channel,
};

const WIDTHS: [f32; 2] = [1280., 820.];

fn rom(id: i64) -> Rom {
    Rom {
        id,
        name: "Star Ferry".into(),
        ..Rom::default()
    }
}

/// Game 1 at `done` of `total`.
fn current(done: u64, total: Option<u64>, phase: Phase) -> Current {
    Current {
        game: Arc::new(queued_game(rom(1))),
        done,
        total,
        phase,
        resumes: false,
    }
}

/// A queue with these games waiting; `games` counts the current one too.
fn state(current: Option<Current>, waiting: &[i64], halt: Halt) -> DownloadsState {
    let mut state = downloads_state();
    state.remaining.games = usize::from(current.is_some()) + waiting.len();
    state.current = current;
    state.waiting = waiting
        .iter()
        .map(|id| QueueEntry::Game(queued_game(rom(*id))))
        .collect();
    state.halt = halt;
    state.speed.now = 4 << 20;
    state
}

/// Six left, the first at 62 percent.
fn running(phase: Phase) -> DownloadsState {
    state(Some(current(62, Some(100), phase)), &[2, 3, 4, 5, 6], Halt::None)
}

fn finished(downloaded: usize, already_local: usize, failed: usize, cancelled: usize) -> DownloadsState {
    let mut state = downloads_state();
    state.run = RunCounts {
        downloaded,
        already_local,
        failed,
        cancelled,
    };
    state
}

fn vm(state: DownloadsState) -> DownloadVm {
    let mut vm = DownloadVm::new();
    vm.apply(Arc::new(state));
    vm
}

/// Games 7 to 9 are selected, 7 and 8 of them downloaded.
fn selecting(state: DownloadsState) -> DownloadVm {
    let mut vm = DownloadVm::new();
    vm.set_downloaded([7, 8]);
    vm.set_selected_ids(vec![7, 8, 9]);
    vm.apply(Arc::new(state));
    vm
}

type Shown = (
    Vec<(FooterAction, String, bool)>,
    Option<(String, bool)>,
    Vec<(FooterAction, String, bool)>,
);

fn shown(vm: &DownloadVm) -> Shown {
    let footer = vm.footer();
    let buttons = |b: Vec<romhop_ui_model::vm::download::FooterButton>| {
        b.into_iter().map(|b| (b.action, b.label, b.enabled)).collect()
    };
    (
        buttons(footer.before),
        footer.status.map(|s| (s.text, s.error)),
        buttons(footer.after),
    )
}

fn on(action: FooterAction, label: &str) -> (FooterAction, String, bool) {
    (action, label.into(), true)
}

fn off(action: FooterAction, label: &str) -> (FooterAction, String, bool) {
    (action, label.into(), false)
}

fn line(text: &str) -> Option<(String, bool)> {
    Some((text.into(), false))
}

fn alert(text: &str) -> Option<(String, bool)> {
    Some((text.into(), true))
}

fn selection() -> Vec<(FooterAction, String, bool)> {
    vec![on(Download, "Download (3)"), on(Remove, "Remove (2)")]
}

/// The numbers beside the label in a window `width` wide.
fn numbers(vm: &DownloadVm, width: f32) -> String {
    let content = layout::footer_right(width) - layout::SIDE;
    vm.numbers(vm.row_chars(content, layout::footer_compact(width)))
}

#[test]
fn running_row() {
    let vm = vm(running(Phase::Downloading));
    let progress = vm.footer().progress.unwrap();
    assert_eq!(progress.label, "6 left \u{b7} Star Ferry");
    assert_eq!(progress.fraction, Some(0.62));
    assert_eq!(shown(&vm), (vec![], None, vec![on(Cancel, "Cancel")]));
    assert_eq!(WIDTHS.map(|w| numbers(&vm, w)), ["62% \u{b7} 4.0 MB/s", "62%"]);
}

#[test]
fn running_row_with_games_selected_offers_them_instead_of_cancel() {
    let vm = selecting(running(Phase::Downloading));
    assert_eq!(shown(&vm), (vec![], None, vec![on(Download, "Download (3)")]));
    assert_eq!(WIDTHS.map(|w| numbers(&vm, w)), ["62% \u{b7} 4.0 MB/s", "62%"]);
}

#[test]
fn queued_games_are_not_offered_again() {
    let mut vm = vm(running(Phase::Downloading));
    vm.set_selected_ids(vec![1, 2, 7]);
    assert_eq!(vm.download_ids(), [7]);
    vm.set_selected_ids(vec![1, 2]);
    assert_eq!(shown(&vm).2[0], on(Cancel, "Cancel"));
}

#[test]
fn running_row_of_unknown_size_shows_bytes_and_a_moving_segment() {
    let vm = vm(state(
        Some(current(12 << 20, None, Phase::Downloading)),
        &[2, 3, 4, 5, 6],
        Halt::None,
    ));
    assert_eq!(vm.footer().progress.unwrap().fraction, None);
    assert_eq!(WIDTHS.map(|w| numbers(&vm, w)), ["12.0 MB \u{b7} 4.0 MB/s", "12.0 MB"]);
}

#[test]
fn running_row_in_the_other_phases() {
    let cancelling = vm(running(Phase::Cancelling));
    assert_eq!(shown(&cancelling).2[0], off(Cancel, "Cancelling\u{2026}"));

    let connecting = vm(state(Some(current(0, Some(100), Phase::Connecting)), &[], Halt::None));
    let progress = connecting.footer().progress.unwrap();
    assert_eq!((progress.label.as_str(), progress.fraction), ("Star Ferry", Some(0.)));
    assert_eq!(numbers(&connecting, 1280.), "");
    assert_eq!(shown(&connecting).2, [on(Cancel, "Cancel")]);

    // Unpacking: nothing to cancel any more, a pause waits for it.
    let finishing = vm(state(
        Some(current(100, Some(100), Phase::Finishing)),
        &[2],
        Halt::Paused,
    ));
    assert_eq!(finishing.footer().progress.unwrap().fraction, Some(1.));
    assert_eq!(shown(&finishing).2[0], off(Cancel, "Cancel"));

    // Between two games, and right after a start with a restored queue.
    let between = vm(state(None, &[1, 2], Halt::None));
    assert_eq!(between.footer().progress.unwrap().label, "Starting download\u{2026}");
    assert_eq!(shown(&between).2, [off(Cancel, "Cancel")]);
    assert!(between.is_running() && !between.is_downloading());
}

#[test]
fn paused_row() {
    for current in [None, Some(current(1, Some(2), Phase::Pausing))] {
        let waiting: &[i64] = if current.is_some() {
            &[2, 3, 4, 5, 6]
        } else {
            &[1, 2, 3, 4, 5, 6]
        };
        let vm = vm(state(current, waiting, Halt::Paused));
        assert!(!vm.is_running());
        assert_eq!(
            shown(&vm),
            (vec![], line("Paused \u{b7} 6 left"), vec![on(Resume, "Resume")])
        );
    }
}

#[test]
fn paused_row_with_games_selected() {
    let vm = selecting(state(None, &[1, 2, 3, 4, 5, 6], Halt::Paused));
    assert_eq!(shown(&vm), (selection(), line("Paused \u{b7} 6 left"), vec![]));
}

#[test]
fn a_paused_update_alone_can_be_resumed() {
    let mut state = state(None, &[], Halt::Paused);
    state.waiting = [QueueEntry::Update { version: None }].into();
    assert_eq!(shown(&vm(state)), (vec![], line("Paused"), vec![on(Resume, "Resume")]));
}

#[test]
fn stopped_rows() {
    for (problem, text) in [
        (Problem::Unreachable, "Could not reach RomM"),
        (Problem::TokenRejected, "RomM rejected the API token"),
        (Problem::LoginMissing(LoginMissing::Url), "RomM URL not set"),
        (Problem::LoginMissing(LoginMissing::Token), "No API token stored"),
        (Problem::RomsRoot(RomsRootIssue::NotSet), "ROMs folder cannot be used"),
        (Problem::DiskFull, "The disk is full"),
    ] {
        let vm = vm(state(None, &[1, 2], Halt::Problem(problem)));
        assert_eq!(shown(&vm), (vec![], alert(text), vec![on(TryAgain, "Try again")]));
    }
}

#[test]
fn stopped_by_another_server_has_no_try_again() {
    let vm = vm(state(None, &[1, 2], Halt::Problem(Problem::OtherServer)));
    assert_eq!(shown(&vm), (vec![], alert("Queued from another RomM address"), vec![]));
}

#[test]
fn stopped_row_with_games_selected() {
    let vm = selecting(state(None, &[1], Halt::Problem(Problem::Unreachable)));
    assert_eq!(shown(&vm), (selection(), alert("Could not reach RomM"), vec![]));
}

#[test]
fn finished_rows() {
    // Selected while the run went on: its result still shows.
    let selected = |state| {
        let mut vm = selecting(self::state(None, &[1], Halt::None));
        vm.apply(Arc::new(state));
        vm
    };
    let failed = selected(finished(4, 0, 1, 0));
    assert_eq!(shown(&failed), (selection(), alert("1 failed, 4 downloaded"), vec![]));
    for (run, text) in [
        (finished(4, 2, 0, 0), "4 downloaded, 2 already local"),
        (finished(0, 2, 0, 0), "0 downloaded, 2 already local"),
        (finished(2, 0, 0, 1), "2 downloaded"),
        (finished(0, 0, 0, 1), "Download cancelled"),
    ] {
        assert_eq!(shown(&selected(run)), (selection(), line(text), vec![]));
    }
}

#[test]
fn idle_rows() {
    let hint = line("Select games to download");
    assert_eq!(shown(&DownloadVm::new()), (vec![], hint.clone(), vec![]));
    assert_eq!(shown(&vm(downloads_state())), (vec![], hint, vec![]));
    assert_eq!(shown(&selecting(downloads_state())), (selection(), None, vec![]));
    let installing = vm(state(None, &[1], Halt::InstallingUpdate));
    assert_eq!(shown(&installing), (vec![], None, vec![]));
}

#[test]
fn the_result_goes_away_when_the_selection_changes_or_something_new_is_queued() {
    let mut vm = vm(finished(1, 0, 0, 0));
    vm.set_selected_ids(vec![]);
    assert_eq!(shown(&vm).1, line("1 downloaded"), "the same selection is no change");
    vm.set_selected_ids(vec![1]);
    assert_eq!(shown(&vm).1, None);

    vm.apply(Arc::new(state(None, &[1], Halt::None)));
    vm.apply(Arc::new(finished(2, 0, 0, 0)));
    assert_eq!(shown(&vm).1, line("2 downloaded"));
}

#[test]
fn downloaded_games_follow_the_library() {
    let mut vm = DownloadVm::new();
    vm.set_downloaded([2]);
    vm.set_selected_ids(vec![2, 3]);
    assert_eq!(vm.removable_ids(), [2]);
    vm.mark_downloaded(3);
    assert_eq!(vm.removable_ids(), [2, 3]);
    vm.mark_removed(&[2, 3]);
    assert!(vm.removable_ids().is_empty());
}

#[test]
fn a_restored_queue_is_announced_unless_it_is_paused() {
    let mut vm = vm(state(None, &[1], Halt::None));
    assert_eq!(vm.restored_message(1).as_deref(), Some("Resumed 1 queued download"));
    assert_eq!(vm.restored_message(4).as_deref(), Some("Resumed 4 queued downloads"));
    vm.apply(Arc::new(state(None, &[1], Halt::Paused)));
    assert_eq!(vm.restored_message(1), None);
}

#[test]
fn settled_games_have_their_activity_lines() {
    let said = |outcome: &Outcome| settled_line(&rom(1), outcome);
    assert_eq!(
        said(&Outcome::Downloaded),
        (ActivityKind::DownloadDone, "Downloaded Star Ferry".into())
    );
    assert_eq!(
        said(&Outcome::AlreadyLocal),
        (
            ActivityKind::DownloadDone,
            "Already local: Star Ferry \u{2014} mapped for save sync".into()
        )
    );
    assert_eq!(
        said(&Outcome::Failed(Arc::new(Error::NotOnServer))),
        (
            ActivityKind::Error,
            "Download of Star Ferry failed: Not found on the server any more".into()
        )
    );
}

#[test]
fn progress_survives_files_over_u32() {
    let big: u64 = 4_294_967_295;
    let half = vm(state(
        Some(current(big / 2, Some(big), Phase::Downloading)),
        &[],
        Halt::None,
    ));
    let fraction = half.footer().progress.unwrap().fraction.unwrap();
    assert!((0.49..0.51).contains(&fraction), "{fraction}");
    assert_eq!(half.numbers(200), "49% \u{b7} 4.0 MB/s");
    let full = vm(state(
        Some(current(u64::MAX, Some(u64::MAX), Phase::Downloading)),
        &[],
        Halt::None,
    ));
    assert_eq!(full.footer().progress.unwrap().fraction, Some(1.));
    assert_eq!(full.numbers(200), "100% \u{b7} 4.0 MB/s");
}

#[test]
fn a_failed_game_of_the_fake_queue_is_counted() {
    let svc = FakeDownloads::default();
    svc.fail_ids.lock().unwrap().insert(2);
    let (sink, rx) = channel();
    svc.run(&sink, &CancelToken::new());
    svc.add(sample_roms().into_iter().take(3).collect());
    let mut vm = DownloadVm::new();
    let mut errors = Vec::new();
    for event in rx.drain() {
        match event {
            AppEvent::Downloads(state) => vm.apply(state),
            AppEvent::Activity(a) if a.is_error() => errors.push(a.message),
            _ => {}
        }
    }
    assert_eq!(shown(&vm).1, alert("1 failed, 2 downloaded"));
    assert_eq!(
        errors,
        ["Download of Snes Game 2 failed: Could not reach RomM: connection refused"]
    );
}

#[test]
fn a_cancel_click_means_the_game_the_footer_shows() {
    assert_eq!(vm(running(Phase::Downloading)).card_game(), Some(1));
    assert_eq!(vm(state(None, &[2, 3], Halt::Paused)).card_game(), Some(2));
    assert_eq!(vm(state(None, &[2, 3], Halt::None)).card_game(), None);
    assert_eq!(vm(state(None, &[2], Halt::InstallingUpdate)).card_game(), None);
}

#[test]
fn the_downloads_button_names_what_it_does_and_shrinks_to_an_icon() {
    let at = |vm: &DownloadVm, width: f32| {
        vm.downloads_icon(
            layout::footer_right(width) - layout::SIDE,
            layout::footer_compact(width),
        )
    };
    let mut footer = vm(running(Phase::Downloading));
    assert_eq!(footer.downloads_label(), "Show downloads");
    footer.set_open(true);
    assert_eq!(footer.downloads_label(), "Hide downloads");
    assert_eq!(WIDTHS.map(|w| at(&footer, w)), [false, false]);
    let paused = selecting(state(None, &[1, 2, 3, 4, 5, 6], Halt::Paused));
    assert_eq!(WIDTHS.map(|w| at(&paused, w)), [false, true]);
}

#[test]
fn the_button_gives_way_before_a_reason_is_cut() {
    let narrow = layout::footer_right(820.) - layout::SIDE;
    // At 820 px the longer reasons leave no room for the label beside "Try again".
    for (problem, icon) in [
        (Problem::Unreachable, false),
        (Problem::TokenRejected, true),
        (Problem::LoginMissing(LoginMissing::Url), false),
        (Problem::RomsRoot(RomsRootIssue::NotSet), true),
        (Problem::DiskFull, false),
    ] {
        let vm = vm(state(None, &[1, 2], Halt::Problem(problem.clone())));
        assert_eq!(vm.downloads_icon(narrow, true), icon, "{problem:?}");
    }
}

#[test]
fn an_unpacking_game_is_at_100_percent() {
    // The library's size is not what was sent.
    let finishing = vm(state(Some(current(62, Some(100), Phase::Finishing)), &[], Halt::None));
    assert_eq!(numbers(&finishing, 1280.), "100% \u{b7} 4.0 MB/s");
}

#[test]
fn during_a_switch_the_footer_shows_the_chosen_game_and_cancels_nothing() {
    let mut s = running(Phase::Switching);
    let mut chosen = queued_game(rom(2));
    chosen.rom.name = "Frog Quest".into();
    s.waiting = [QueueEntry::Game(chosen)].into();
    s.remaining.games = 2;
    s.chosen = Some(2);
    let vm = vm(s);
    let progress = vm.footer().progress.unwrap();
    assert_eq!(progress.label, "2 left \u{b7} Frog Quest");
    assert_eq!(progress.fraction, Some(0.));
    assert_eq!(shown(&vm), (vec![], None, vec![off(Cancel, "Cancel")]));
    assert_eq!(numbers(&vm, WIDTHS[0]), "");
    assert_eq!(vm.card_game(), Some(2));
}
