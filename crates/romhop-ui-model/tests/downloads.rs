//! The Downloads screen (spec §3.7 and §4.2): header, top card and rows.
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use romhop_ui_model::fakes::{downloads_state, queued_game};
use romhop_ui_model::vm::downloads::CardAction::{self, *};
use romhop_ui_model::vm::downloads::{Art, Card, DownloadsVm, about, edge_speed, graph_points, pointed_row, reveal};
use romhop_ui_model::vm::motion::{Motion, Placed, QueueCause, Shift, Transition};
use romhop_ui_model::{
    Current, DownloadsState, EntryId, Error, Finished, Halt, LoginMissing, Outcome, Phase, Problem, QueueEntry, Rom,
    RomsRootIssue, human_progress,
};

fn rom(id: i64) -> Rom {
    Rom {
        id,
        name: format!("Game {id}"),
        platform_slug: "ps2".into(),
        platform_name: Some("PlayStation 2".into()),
        fs_size_bytes: Some(13 << 20),
        ..Rom::default()
    }
}

fn entry(id: i64) -> QueueEntry {
    QueueEntry::Game(queued_game(rom(id)))
}

fn update(version: Option<&str>) -> QueueEntry {
    QueueEntry::Update {
        version: version.map(Into::into),
    }
}

/// Game 1 at 1.3 of 2.1 GB, or nothing running.
fn state(phase: Option<Phase>, waiting: Vec<QueueEntry>, halt: Halt) -> DownloadsState {
    let mut state = downloads_state();
    state.current = phase.map(|phase| Current {
        game: Arc::new(queued_game(rom(1))),
        done: 13 << 30,
        total: Some(21 << 30),
        phase,
        resumes: true,
    });
    state.remaining.games =
        usize::from(state.current.is_some()) + waiting.iter().filter(|e| matches!(e, QueueEntry::Game(_))).count();
    state.waiting = waiting.into();
    state.halt = halt;
    state
}

/// (rom id, done, total)
fn partials(of: &[(i64, u64, u64)]) -> Arc<HashMap<i64, (u64, Option<u64>)>> {
    Arc::new(of.iter().map(|&(id, done, total)| (id, (done, Some(total)))).collect())
}

fn vm(state: DownloadsState) -> DownloadsVm {
    let mut vm = DownloadsVm::new();
    vm.apply(&Arc::new(state));
    vm
}

fn card(state: DownloadsState) -> Card {
    vm(state).card().expect("a card").clone()
}

fn buttons(card: &Card) -> Vec<(CardAction, &str, bool)> {
    card.buttons.iter().map(|b| (b.action, b.label, b.enabled)).collect()
}

fn texts(vm: &DownloadsVm) -> Vec<String> {
    vm.waiting_rows().iter().map(|r| r.text.clone()).collect()
}

#[test]
fn about_rounds_down_to_whole_minutes() {
    let secs = |s| about(Duration::from_secs(s));
    assert_eq!(secs(59), "less than a minute");
    assert_eq!(secs(20 * 60), "about 20 min");
    assert_eq!(secs(80 * 60), "about 1 h 20 min");
    assert_eq!(secs(120 * 60), "about 2 h");
}

#[test]
fn header_numbers() {
    let mut s = state(Some(Phase::Downloading), (2..=6).map(entry).collect(), Halt::None);
    s.remaining.bytes = 49 << 30;
    s.remaining.bytes /= 10;
    s.remaining.total_time = Some(Duration::from_secs(20 * 60));
    assert_eq!(vm(s.clone()).header(), "6 games left \u{b7} 4.9 GB \u{b7} about 20 min");
    s.remaining.exact = false;
    assert_eq!(vm(s).header(), "6 games left \u{b7} more than 4.9 GB");
    assert_eq!(vm(downloads_state()).header(), "");
}

#[test]
fn card_while_downloading() {
    let mut s = state(Some(Phase::Downloading), vec![entry(2), entry(3)], Halt::None);
    s.remaining.current_time = Some(Duration::from_secs(180));
    let v = vm(s);
    let card = v.card().unwrap();
    assert_eq!(
        (card.title.as_deref(), card.platform.as_str()),
        (Some("Game 1"), "PlayStation 2")
    );
    assert_eq!(card.bar, Some(Some(13. / 21.)));
    assert_eq!(card.line.as_deref(), Some("61% \u{b7} 13.0 of 21.0 GB"));
    assert_eq!(card.time_text(false).as_deref(), Some("about 3 min left"));
    assert_eq!(card.time_text(true).as_deref(), Some("about 3 min"));
    assert_eq!(buttons(card), [(Pause, "Pause", true), (Cancel(1), "Cancel", true)]);
    // The first row too: it leads onto the card.
    let rows = v.waiting_rows();
    assert_eq!(rows.iter().map(|r| r.to_top).collect::<Vec<_>>(), [true, true]);
    assert_eq!(
        (rows[0].platform.as_str(), rows[0].size.as_str()),
        ("PlayStation 2", "13.0 MB")
    );
}

#[test]
fn card_of_unknown_size() {
    let mut s = state(Some(Phase::Downloading), vec![], Halt::None);
    let current = s.current.as_mut().unwrap();
    current.total = None;
    s.remaining.current_time = Some(Duration::from_secs(180));
    let card = card(s);
    assert_eq!(card.bar, Some(None));
    assert_eq!(card.line.as_deref(), Some("13.0 GB"));
    assert_eq!(card.time_text(false), None);
}

#[test]
fn card_in_the_other_phases() {
    for (phase, line, bar, pause, cancel) in [
        (Phase::Connecting, "Connecting\u{2026}", 0., true, true),
        (Phase::Finishing, "Finishing\u{2026}", 1., true, false),
        (Phase::Pausing, "Pausing\u{2026}", 13. / 21., false, false),
        (Phase::Cancelling, "Cancelling\u{2026}", 13. / 21., false, false),
        // Without a chosen game the switch is off, and this one asks again.
        (Phase::Switching, "Connecting\u{2026}", 13. / 21., true, true),
    ] {
        let card = card(state(Some(phase), vec![], Halt::None));
        assert_eq!((card.line.as_deref(), card.bar), (Some(line), Some(Some(bar))));
        assert_eq!(buttons(&card), [(Pause, "Pause", pause), (Cancel(1), "Cancel", cancel)]);
    }
}

#[test]
fn paused_card_shows_the_front_game_which_is_not_repeated() {
    let mut s = state(None, vec![entry(1), entry(2)], Halt::Paused);
    s.partials = partials(&[(1, 1, 4)]);
    let v = vm(s);
    let card = v.card().unwrap();
    assert_eq!((card.line.as_deref(), card.bar), (Some("Paused"), Some(Some(0.25))));
    assert_eq!(buttons(card), [(Resume, "Resume", true), (Cancel(1), "Cancel", true)]);
    assert_eq!(texts(&v), ["Game 2"]);
    assert!(v.waiting_rows()[0].to_top);
}

#[test]
fn a_paused_update_at_the_front_has_no_cancel() {
    let update_line = |version, games: Vec<QueueEntry>| {
        let mut waiting = vec![update(version)];
        waiting.extend(games);
        let card = card(state(None, waiting, Halt::Paused));
        assert_eq!(card.art, Art::Update);
        assert_eq!(buttons(&card), [(Resume, "Resume", true)]);
        assert_eq!(card.line.as_deref(), Some("Paused"));
        card.note.unwrap()
    };
    assert_eq!(
        update_line(Some("1.3.0"), vec![entry(2)]),
        "romhop v1.3.0 installs here and restarts. Later games continue after that."
    );
    assert_eq!(
        update_line(Some("1.3.0"), vec![]),
        "romhop v1.3.0 installs here and restarts."
    );
    assert_eq!(
        update_line(None, vec![]),
        "The romhop update installs here and restarts."
    );
}

#[test]
fn update_row_with_and_without_games_behind() {
    let v = vm(state(
        Some(Phase::Downloading),
        vec![update(None), entry(2)],
        Halt::None,
    ));
    let row = &v.waiting_rows()[0];
    assert_eq!(
        row.text,
        "The romhop update installs here and restarts. Later games continue after that."
    );
    assert!(!row.to_top);
    let v = vm(state(
        Some(Phase::Downloading),
        vec![entry(2), update(Some("1.3.0"))],
        Halt::None,
    ));
    assert_eq!(v.waiting_rows()[1].text, "romhop v1.3.0 installs here and restarts.");
}

#[test]
fn stopped_cards() {
    let again = (TryAgain, "Try again", true);
    let settings = (OpenSettings, "Open Settings", true);
    for (problem, text, expected) in [
        (
            Problem::Unreachable,
            "Could not reach RomM. The queue continues when it is back.",
            vec![again],
        ),
        (
            Problem::TokenRejected,
            "RomM rejected the API token.",
            vec![again, settings],
        ),
        (
            Problem::LoginMissing(LoginMissing::Url),
            "RomM URL not set. Open Settings or run the setup wizard.",
            vec![again, settings],
        ),
        (
            Problem::RomsRoot(RomsRootIssue::NotSet),
            "ROMs folder not set. Open Settings and set the ROMs folder.",
            vec![again, settings],
        ),
        (
            Problem::DiskFull,
            "The disk is full. Free some space, then try again.",
            vec![again],
        ),
        (
            Problem::OtherServer,
            "These games were queued from another RomM address.",
            vec![(Continue, "Continue", true), (RemoveOtherServer, "Remove all", true)],
        ),
    ] {
        let v = vm(state(None, vec![entry(1), entry(2)], Halt::Problem(problem)));
        let card = v.card().unwrap();
        assert_eq!(card.problem.as_deref(), Some(text));
        assert_eq!(card.title.as_deref(), Some("Game 1"));
        assert_eq!(card.bar, None);
        assert_eq!(buttons(card), expected);
        assert_eq!(texts(&v), ["Game 2"]);
    }
}

#[test]
fn installing_card() {
    let v = vm(state(None, vec![entry(2)], Halt::InstallingUpdate));
    let card = v.card().unwrap();
    assert_eq!(card.title.as_deref(), Some("Installing the update\u{2026}"));
    assert!(card.buttons.is_empty());
    assert_eq!(texts(&v), ["Game 2"]);
}

#[test]
fn between_two_games_the_next_one_connects() {
    let card = card(state(None, vec![entry(1)], Halt::None));
    assert_eq!(card.line.as_deref(), Some("Connecting\u{2026}"));
    assert_eq!(buttons(&card), [(Pause, "Pause", true), (Cancel(1), "Cancel", false)]);
}

fn settled(id: i64, outcome: Outcome) -> Finished {
    Finished {
        game: Arc::new(queued_game(rom(id))),
        outcome,
        at: SystemTime::UNIX_EPOCH,
    }
}

#[test]
fn finished_rows_failed_first_then_newest_first() {
    let failed = || Outcome::Failed(Arc::new(Error::NotOnServer));
    let mut s = downloads_state();
    s.finished = [
        settled(4, Outcome::Downloaded),
        settled(3, failed()),
        settled(2, Outcome::AlreadyLocal),
        settled(1, failed()),
    ]
    .into();
    let v = vm(s);
    let rows = v.finished_rows();
    assert_eq!(rows.iter().map(|r| r.rom_id).collect::<Vec<_>>(), [3, 1, 4, 2]);
    assert_eq!(rows[0].info, "Not found on the server any more");
    assert_eq!(
        (rows[2].info.as_str(), rows[3].info.as_str()),
        ("13.0 MB", "Already local")
    );
    assert!(rows[0].time.is_none() && rows[2].time.as_ref().is_some_and(|t| t.len() == 5));
    assert_eq!(v.finished_counts(), "2 failed, 2 done");
    assert!(v.card().is_none() && !v.empty());
    assert!(vm(downloads_state()).empty());
}

#[test]
fn speed_texts() {
    let mut s = downloads_state();
    s.speed.now = 4 << 20;
    s.speed.average = 36 << 20;
    s.speed.average /= 10;
    s.speed.peak = 42 << 20;
    s.speed.peak /= 10;
    let v = vm(s);
    let wide = v.graph(false);
    assert_eq!(
        [wide.label, &wide.now, &wide.average, &wide.peak],
        ["Speed, last 5 minutes", "4.0 MB/s", "Average 3.6 MB/s", "Peak 4.2 MB/s"]
    );
    let narrow = v.graph(true);
    assert_eq!(
        [narrow.label, &narrow.average, &narrow.peak],
        ["Last 5 min", "Avg 3.6", "Peak 4.2"]
    );
    assert_eq!(wide.aria, "Speed, last 5 minutes: 4.0 MB/s");
    assert_eq!(narrow.aria, wide.aria);
    assert_eq!(vm(downloads_state()).graph(false).now, "0.0 MB/s");
}

#[test]
fn a_graph_without_speed_is_a_flat_line() {
    for samples in [&[][..], &[0, 0, 0]] {
        assert_eq!(graph_points(samples, 0, 380., 56.), [(0., 56.), (380., 56.)]);
    }
}

#[test]
fn the_peak_touches_the_top_and_a_short_history_starts_on_the_right() {
    // 300 samples span 299 px: one a px.
    assert_eq!(
        graph_points(&[0, 10, 5], 10, 299., 56.),
        [(297., 56.), (298., 0.), (299., 28.)]
    );
}

#[test]
fn platform_names_are_asked_once_and_replace_the_servers() {
    let mut v = vm(state(Some(Phase::Downloading), vec![entry(2)], Halt::None));
    assert_eq!(v.unnamed_platforms(), ["ps2"]);
    assert!(v.unnamed_platforms().is_empty());
    v.set_platform_names([("ps2".into(), "PS2".into())].into());
    assert_eq!(v.card().unwrap().platform, "PS2");
    assert_eq!(v.waiting_rows()[0].platform, "PS2");
}

#[test]
fn header_without_any_known_size_has_no_amount() {
    let mut s = state(Some(Phase::Downloading), (2..=6).map(entry).collect(), Halt::None);
    s.remaining.exact = false;
    s.remaining.bytes = 0;
    assert_eq!(vm(s).header(), "6 games left");
}

#[test]
fn progress_alone_does_not_rebuild_the_rows() {
    let mut s = state(Some(Phase::Downloading), vec![entry(2)], Halt::None);
    let mut v = DownloadsVm::new();
    assert!(v.apply(&Arc::new(s.clone())));
    let rows = v.waiting_rows().as_ptr();
    s.current.as_mut().unwrap().done += 1;
    assert!(!v.apply(&Arc::new(s.clone())));
    assert_eq!(v.waiting_rows().as_ptr(), rows);
    // Nothing runs any more: the front game moves to the card.
    s.current = None;
    s.halt = Halt::Paused;
    assert!(v.apply(&Arc::new(s)));
    assert!(v.waiting_rows().is_empty());
}

/// Three games waiting while another one downloads.
fn three() -> DownloadsVm {
    vm(state(
        Some(Phase::Downloading),
        (2..=4).map(entry).collect(),
        Halt::None,
    ))
}

fn game_id(id: i64) -> EntryId {
    EntryId::Game(id)
}

#[test]
fn a_drop_names_the_row_it_lands_before() {
    let vm = three();
    // On itself, and next to itself.
    assert_eq!(vm.drop_target(game_id(3), 1, false), None);
    assert_eq!(vm.drop_target(game_id(3), 1, true), None);
    assert_eq!(vm.drop_target(game_id(3), 0, true), None);
    assert_eq!(vm.drop_target(game_id(3), 2, false), None);
    // Above and below a row.
    assert_eq!(vm.drop_target(game_id(4), 0, false), Some(Some(game_id(2))));
    assert_eq!(vm.drop_target(game_id(4), 0, true), Some(Some(game_id(3))));
    // At the end, from below the last row too.
    assert_eq!(vm.drop_target(game_id(2), 2, true), Some(None));
    assert_eq!(vm.drop_target(game_id(2), 9, false), Some(None));
    // Left the queue, or became the card's game.
    assert_eq!(vm.drop_target(game_id(1), 2, true), None);
    assert_eq!(vm.drop_gap(game_id(9), 0, false), None);
}

#[test]
fn alt_up_and_down_step_over_one_row() {
    let vm = three();
    assert_eq!(vm.step_target(game_id(2), true), None);
    assert_eq!(vm.step_target(game_id(4), false), None);
    assert_eq!(vm.step_target(game_id(3), true), Some(Some(game_id(2))));
    assert_eq!(vm.step_target(game_id(2), false), Some(Some(game_id(4))));
    assert_eq!(vm.step_target(game_id(3), false), Some(None));
}

#[test]
fn focus_after_a_removal() {
    // The middle row went: the next one stands in its place. The last went: the one before.
    let left = |ids: &[i64]| {
        vm(state(
            Some(Phase::Downloading),
            ids.iter().copied().map(entry).collect(),
            Halt::None,
        ))
    };
    assert_eq!(left(&[2, 4]).focus_after_remove(1), Some(1));
    assert_eq!(left(&[2, 3]).focus_after_remove(2), Some(1));
    assert_eq!(three().focus_after_remove(0), Some(0));
    assert_eq!(left(&[]).focus_after_remove(0), None);
}

#[test]
fn only_a_drop_and_clicks_slide() {
    use QueueCause::*;
    let vm = three();
    let moved = |cause| vm.motion_after(cause, game_id(3), Some(2));
    for cause in [Drop, MoveToTop, Remove] {
        assert_eq!(moved(cause), Motion::Reorder);
    }
    assert_eq!(moved(Key), Motion::Instant);
    // The action changed nothing: whatever else the queue did comes at once.
    assert_eq!(vm.motion_after(Remove, game_id(3), Some(1)), Motion::Instant);
}

#[test]
fn the_edge_scrolls_faster_the_closer_the_pointer_is() {
    assert_eq!(edge_speed(40.), 0.);
    assert_eq!(edge_speed(20.), 300.);
    assert_eq!(edge_speed(0.), 600.);
    assert_eq!(edge_speed(300.), 0.);
}

#[test]
fn pointer_and_scroll_positions() {
    assert_eq!(pointed_row(-10., 40.), (0, false));
    assert_eq!(pointed_row(39., 40.), (0, false));
    assert_eq!(pointed_row(59., 40.), (0, false));
    assert_eq!(pointed_row(60., 40.), (0, true));
    assert_eq!(pointed_row(125., 40.), (2, false));
    // Visible: stays. Above or below: just into view.
    assert_eq!(reveal(100., 200., 120., 158.), 100.);
    assert_eq!(reveal(100., 200., 36., 82.), 36.);
    assert_eq!(reveal(100., 200., 396., 442.), 242.);
}

#[test]
fn the_drag_hint_needs_two_rows() {
    assert_eq!(three().drag_hint(), Some("Drag to change the order"));
    assert_eq!(vm(state(None, vec![entry(1), entry(2)], Halt::None)).drag_hint(), None);
}

#[test]
fn a_reorder_slides_the_rows_that_stay_and_adds_others_at_once() {
    let from = vec![Placed { id: 1, x: 0., y: 80. }];
    let moving = Transition::new(Motion::Reorder, from).unwrap();
    assert_eq!(moving.shift(1, (0., 40.), 0.).dy, 40.);
    assert_eq!(moving.shift(2, (0., 40.), 0.), Shift::NONE);
}

#[test]
fn pause_is_disabled_once_an_unpacking_game_has_taken_it() {
    let card = card(state(Some(Phase::Finishing), vec![], Halt::Paused));
    assert_eq!(buttons(&card), [(Pause, "Pause", false), (Cancel(1), "Cancel", false)]);
}

#[test]
fn move_to_top_is_on_every_game_row_and_not_on_the_update() {
    let rows = vec![entry(2), update(None), entry(3)];
    let ids = [EntryId::Game(2), EntryId::Update, EntryId::Game(3)];
    for (phase, halt) in [
        (Some(Phase::Downloading), Halt::None),
        (Some(Phase::Finishing), Halt::None),
        (None, Halt::Problem(Problem::DiskFull)),
        (None, Halt::InstallingUpdate),
    ] {
        let v = vm(state(phase, rows.clone(), halt.clone()));
        // A stopped queue has game 2 on the card.
        let second = !matches!(halt, Halt::Problem(_));
        assert_eq!(ids.map(|id| v.can_move_to_top(id)), [second, false, true], "{halt:?}");
    }
    let paused = vm(state(None, vec![entry(1), entry(2)], Halt::Paused));
    // Game 1 is on the card.
    assert!(!paused.can_move_to_top(EntryId::Game(1)));
    assert!(paused.can_move_to_top(EntryId::Game(2)));
}

#[test]
fn the_card_takes_no_drop_while_a_problem_or_the_update_holds_the_queue() {
    let mut s = state(None, vec![entry(1), entry(2)], Halt::Paused);
    let mut v = vm(s.clone());
    assert!(v.can_drop_on_card(EntryId::Game(2)));
    assert_eq!(v.drop_label(), "Drop to download first");
    // The same lists, another halt.
    for halt in [Halt::Problem(Problem::Unreachable), Halt::InstallingUpdate] {
        s.halt = halt;
        v.apply(&Arc::new(s.clone()));
        assert!(!v.can_drop_on_card(EntryId::Game(2)));
    }
    let running = vm(state(Some(Phase::Downloading), vec![entry(2)], Halt::None));
    assert!(running.can_drop_on_card(EntryId::Game(2)));
    assert_eq!(running.drop_label(), "Drop to download now");
}

/// Game 1 makes way for `chosen`, the first of `waiting`.
fn switch(phase: Phase, chosen: i64, waiting: &[i64], halt: Halt) -> DownloadsState {
    let mut s = state(Some(phase), waiting.iter().map(|&id| entry(id)).collect(), halt);
    s.chosen = Some(chosen);
    s
}

#[test]
fn during_a_switch_the_chosen_game_is_on_the_card() {
    let v = vm(switch(Phase::Switching, 2, &[2, 3], Halt::None));
    let card = v.card().unwrap();
    assert_eq!((card.game, card.title.as_deref()), (Some(2), Some("Game 2")));
    assert_eq!(
        (card.line.as_deref(), card.bar),
        (Some("Starting\u{2026}"), Some(Some(0.)))
    );
    assert_eq!(card.time_text(false), None);
    assert_eq!(buttons(card), [(Pause, "Pause", false), (Cancel(2), "Cancel", false)]);
    // The interrupted game is the first row, without anything to do with it.
    assert_eq!(texts(&v), ["Game 1", "Game 3"]);
    let rows = v.waiting_rows();
    assert!(rows[0].locked && !rows[0].to_top);
    // A second choice wins. "Clear queue" would drop the chosen game.
    assert!(!rows[1].locked && rows[1].to_top);
    assert!(v.can_move_to_top(EntryId::Game(3)) && !v.can_clear_queue());
    assert_eq!(v.waiting_cover(&rows[0]).map(|r| r.id), Some(1));
    assert_eq!(v.waiting_cover(&rows[1]).map(|r| r.id), Some(3));
    let id = EntryId::Game;
    assert!(v.switching());
    // Nothing lands above the interrupted game.
    assert_eq!(v.drop_gap(id(3), 0, false), Some(1));
    assert_eq!(v.step_target(id(3), true), None);
}

#[test]
fn a_second_switch_keeps_the_interrupted_game_first() {
    let v = vm(switch(Phase::Switching, 3, &[3, 2, 4], Halt::None));
    assert_eq!(v.card().unwrap().game, Some(3));
    assert_eq!(texts(&v), ["Game 1", "Game 2", "Game 4"]);
    assert_eq!(v.drop_target(EntryId::Game(4), 0, false), Some(Some(EntryId::Game(2))));
}

#[test]
fn a_switch_that_does_not_happen_shows_the_queue_as_it_is() {
    let mut v = vm(switch(Phase::Switching, 2, &[2, 3], Halt::None));
    // The chosen game was removed.
    v.apply(&Arc::new(state(Some(Phase::Switching), vec![entry(3)], Halt::None)));
    assert_eq!(v.card().unwrap().game, Some(1));
    assert_eq!(texts(&v), ["Game 3"]);
    assert!(!v.switching() && !v.waiting_rows()[0].locked);
    // A problem stopped the queue.
    let problem = Halt::Problem(Problem::DiskFull);
    v.apply(&Arc::new(state(None, vec![entry(1), entry(2)], problem)));
    assert_eq!(v.card().unwrap().game, Some(1));
    assert_eq!(texts(&v), ["Game 2"]);
}

#[test]
fn a_switch_on_a_paused_queue_reads_as_paused() {
    let v = vm(switch(Phase::Pausing, 2, &[2], Halt::Paused));
    let card = v.card().unwrap();
    assert_eq!((card.game, card.line.as_deref()), (Some(2), Some("Paused")));
    assert_eq!(buttons(card), [(Resume, "Resume", false), (Cancel(2), "Cancel", false)]);
}

#[test]
fn while_cancelling_the_chosen_row_starts_next() {
    let v = vm(switch(Phase::Cancelling, 3, &[3, 2], Halt::None));
    assert_eq!(v.card().unwrap().game, Some(1));
    assert_eq!(v.starts_next(), Some(3));
    assert!(!v.switching());
}

#[test]
fn while_unpacking_the_chosen_row_starts_next() {
    let v = vm(switch(Phase::Finishing, 3, &[3, 2], Halt::None));
    let card = v.card().unwrap();
    assert_eq!((card.game, card.line.as_deref()), (Some(1), Some("Finishing\u{2026}")));
    let rows = v.waiting_rows();
    assert_eq!(rows[0].note, Some("Starts next"));
    assert!(!rows[0].to_top && !rows[0].locked);
    assert_eq!((rows[1].note, rows[1].to_top), (None, true));
    assert_eq!(v.starts_next(), Some(3));
    assert!(!v.switching());
}

#[test]
fn only_move_to_top_swaps() {
    assert!(QueueCause::MoveToTop.swaps());
    for cause in [QueueCause::Drop, QueueCause::Remove, QueueCause::Key] {
        assert!(!cause.swaps());
    }
    let running = vm(state(Some(Phase::Downloading), vec![entry(2), entry(3)], Halt::None));
    assert!(running.can_clear_queue());
}

#[test]
fn a_partly_downloaded_row_shows_both_amounts_in_the_unit_of_the_total() {
    const MB: u64 = 1 << 20;
    let mut s = state(Some(Phase::Downloading), vec![entry(2), entry(3), entry(4)], Halt::None);
    s.partials = partials(&[(2, 24 * MB + MB / 4, 46 * MB), (3, 512, 2 << 30)]);
    let sizes = |v: &DownloadsVm| v.waiting_rows().iter().map(|r| r.size.clone()).collect::<Vec<_>>();
    let mut v = vm(s.clone());
    assert_eq!(sizes(&v), ["24.2/46.0 MB", "0.0/2.0 GB", "13.0 MB"]);
    // MUST NOT exceed the total; with nothing there the size alone, as before.
    let mut of = HashMap::from([(2, (50 * MB, Some(46 * MB))), (3, (0, None))]);
    of.insert(4, (100, Some(500)));
    s.partials = Arc::new(of);
    v.apply(&Arc::new(s));
    assert_eq!(sizes(&v), ["46.0/46.0 MB", "13.0 MB", "100/500 B"]);
}

#[test]
fn the_interrupted_row_shows_what_it_has_from_the_start() {
    let mut s = switch(Phase::Switching, 2, &[2, 3], Halt::None);
    let mut v = vm(s.clone());
    assert_eq!(v.waiting_rows()[0].size, "13.0/21.0 GB");
    // The old request goes on for a moment.
    s.current.as_mut().unwrap().done = 14 << 30;
    assert!(!v.apply(&Arc::new(s.clone())), "no row moved");
    assert_eq!(v.waiting_rows()[0].size, "14.0/21.0 GB");
    // A bundle starts over.
    s.current.as_mut().unwrap().resumes = false;
    v.apply(&Arc::new(s));
    assert_eq!(v.waiting_rows()[0].size, "13.0 MB");
}

#[test]
fn two_games_swap_back_only_if_the_chosen_one_really_had_the_card() {
    let mut switching = state(Some(Phase::Switching), vec![entry(2), entry(3)], Halt::None);
    switching.chosen = Some(2);
    // The switch has not happened: nothing is downloading, and cancelling the chosen game shows what is.
    let v = vm(switching);
    assert_eq!(v.downloading(), None);
    assert!(!v.swaps_back(2, v.downloading(), &[]));
    // The chosen game had the card when it was cancelled.
    let v = vm(state(Some(Phase::Downloading), vec![entry(3)], Halt::None));
    assert!(v.swaps_back(1, Some(1), &[]));
    assert!(!v.swaps_back(2, v.downloading(), &[]));
}

#[test]
fn an_older_finished_row_of_the_chosen_game_is_not_its_run() {
    let run = |secs| Finished {
        game: Arc::new(queued_game(rom(2))),
        outcome: Outcome::Downloaded,
        at: SystemTime::UNIX_EPOCH + Duration::from_secs(secs),
    };
    let mut before = state(Some(Phase::Switching), vec![entry(2), entry(3)], Halt::None);
    before.finished = vec![run(1)].into();
    let runs = vm(before.clone()).finished_runs(2);
    let mut after = state(Some(Phase::Downloading), vec![entry(3)], Halt::None);
    after.finished = before.finished.clone();
    assert!(!vm(after.clone()).swaps_back(2, None, &runs));
    after.finished = vec![run(2), run(1)].into();
    assert!(vm(after).swaps_back(2, None, &runs));
}

#[test]
fn what_is_there_is_rounded_down() {
    const MB: u64 = 1 << 20;
    assert_eq!(human_progress(46 * MB - 1, 46 * MB), "45.9/46.0 MB");
    assert_eq!(human_progress(46 * MB, 46 * MB), "46.0/46.0 MB");
    assert_eq!(human_progress(MB / 4, MB * 2), "0.2/2.0 MB");
}
