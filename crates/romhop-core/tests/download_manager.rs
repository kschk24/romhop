//! `DownloadManager` against a server that answers when told to.
mod manager_support;

#[cfg(unix)]
use std::io::Write;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use manager_support::*;
use notify::event::{ModifyKind, RenameMode};
use notify::{EventKind, RecursiveMode, Watcher};
use romhop_core::Error;
use romhop_core::connect::LoginMissing;
use romhop_core::download_manager::{
    DownloadManager, DownloadsState, EntryId, Halt, ManagerEvent, Outcome, Phase, Problem, QueueEntry,
};
use romhop_core::mapping_cache::MappingCache;

#[test]
fn a_move_during_a_download_changes_what_runs_next_not_what_runs() {
    let mut env = Env::new();
    env.server.set(|b| b.hold.insert(1));
    env.manager.add(roms(&[1, 2, 3]));
    env.start();
    env.until_requested(1);
    env.manager.move_before(game(3), Some(game(2)));
    env.manager.move_before(game(1), None);
    let state = env.manager.state();
    assert_eq!(current(&state), Some(1));
    assert_eq!(waiting(&state), [game(3), game(2)]);
    assert_eq!(env.saved_ids(), [game(1), game(3), game(2)]);
    // Before the running game means right behind it.
    env.manager.move_before(game(2), Some(game(1)));
    assert_eq!(waiting(&env.manager.state()), [game(2), game(3)]);
    env.manager.move_before(game(2), None);
    env.server.release(1);
    env.until_done();
    assert_eq!(env.server.requested(), [1, 3, 2]);
}

#[test]
fn games_added_during_a_download_join_the_run() {
    let mut env = Env::new();
    env.server.set(|b| b.hold.insert(1));
    env.manager.add(roms(&[1]));
    env.start();
    env.until_requested(1);
    env.manager.add(roms(&[2]));
    env.server.release(1);
    let state = env.until_done();
    assert_eq!(finished(&state), [2, 1], "newest first");
    assert_eq!(state.run.downloaded, 2);
    assert!(state.finished.iter().all(|f| matches!(f.outcome, Outcome::Downloaded)));
    assert!(env.file(1).exists() && env.file(2).exists());
    // Events come after the queue file is written.
    env.until("both games settled", |e| {
        let events = e.events.lock().unwrap();
        events
            .iter()
            .filter(|e| matches!(e, ManagerEvent::GameSettled { .. }))
            .count()
            == 2
    });
    assert_eq!(env.saved_ids(), []);

    // Work after the queue was empty is a new run.
    env.manager.add(roms(&[3]));
    let state = env.until_state("third done", |s| s.finished.len() == 3);
    assert_eq!(state.run.downloaded, 1);
    env.manager.clear_finished();
    assert!(env.manager.state().finished.is_empty());
    assert!(env.file(3).exists());
}

#[test]
fn moving_an_entry_that_left_the_queue_does_nothing() {
    let env = Env::new();
    env.manager.add(roms(&[1, 2]));
    env.manager.remove(game(1));
    let changes = env.changes();
    env.manager.move_to_top(game(1));
    env.manager.move_before(game(1), None);
    env.manager.move_before(game(2), Some(game(1)));
    env.manager.move_to_top(EntryId::Update);
    env.manager.remove(game(1));
    assert_eq!(waiting(&env.manager.state()), [game(2)]);
    assert_eq!(env.changes(), changes);
}

#[test]
fn adding_a_queued_or_running_game_does_not_double_it() {
    let mut env = Env::new();
    env.server.set(|b| b.hold.insert(1));
    env.manager.add(roms(&[1, 2, 2]));
    env.start();
    env.until_requested(1);
    env.manager.add(roms(&[2, 1]));
    let state = env.manager.state();
    assert_eq!((current(&state), waiting(&state)), (Some(1), vec![game(2)]));
}

#[test]
fn adding_a_failed_game_again_drops_its_failed_row() {
    let mut env = Env::new();
    env.server.set(|b| b.status.insert(1, 404));
    env.manager.add(roms(&[1]));
    env.start();
    env.until_state("failed", |s| s.finished.len() == 1);
    env.server.set(|b| {
        b.status.clear();
        b.hold.insert(1);
    });
    env.manager.add(roms(&[1]));
    let state = env.manager.state();
    assert!(state.finished.is_empty());
}

#[test]
fn try_again_puts_a_failed_game_at_the_end() {
    let mut env = Env::new();
    env.server.set(|b| {
        b.status.insert(1, 404);
        b.hold.insert(2);
    });
    env.manager.add(roms(&[1, 2, 3]));
    env.start();
    env.until_requested(2);
    env.manager.retry(2);
    env.manager.retry(1);
    let state = env.manager.state();
    assert!(state.finished.is_empty());
    assert_eq!(waiting(&state), [game(3), game(1)]);
}

#[test]
fn adding_500_games_saves_once() {
    let env = Env::new();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut watcher = notify::recommended_watcher(tx).unwrap();
    watcher.watch(env.dir.path(), RecursiveMode::NonRecursive).unwrap();
    let ids: Vec<i64> = (1..=500).collect();
    env.manager.add(roms(&ids));
    // Events arrive in order: all saves are counted once the sentinel shows up.
    std::fs::write(env.dir.path().join("sentinel"), "x").unwrap();
    let mut saves = 0;
    loop {
        let event = rx.recv_timeout(std::time::Duration::from_secs(20)).unwrap().unwrap();
        if event.paths.iter().any(|p| p.ends_with("sentinel")) {
            break;
        }
        let renamed_to = event.kind == EventKind::Modify(ModifyKind::Name(RenameMode::To));
        saves += usize::from(renamed_to && event.paths.iter().any(|p| p.ends_with("download_queue.json")));
    }
    assert_eq!(saves, 1);
    assert_eq!(env.changes(), 1);
    assert_eq!(env.saved_ids().len(), 500);
}

#[test]
fn remove_deletes_the_partial_file() {
    let env = Env::new();
    env.put_partial(2, 10);
    env.put_partial(3, 10);
    env.manager.add(roms(&[1, 2, 3]));
    env.manager.remove(game(2));
    assert!(!env.part(2).exists() && env.part(3).exists());
    assert_eq!(env.saved_ids(), [game(1), game(3)]);
    // The front game is the card's, not part of "Up next".
    env.put_partial(1, 10);
    env.manager.remove_waiting();
    assert!(!env.part(3).exists() && env.part(1).exists());
    assert_eq!(waiting(&env.manager.state()), [game(1)]);
    assert_eq!(env.saved_ids(), [game(1)]);
}

#[test]
fn remove_leaves_the_running_game_alone() {
    let mut env = Env::new();
    env.server.set(|b| b.stall.insert(1));
    env.manager.add(roms(&[1, 2]));
    env.start();
    env.until_stalled();
    env.manager.remove(game(1));
    env.manager.remove_waiting();
    let state = env.manager.state();
    assert_eq!((current(&state), waiting(&state)), (Some(1), vec![]));
    assert_eq!(state.run.cancelled, 0);
    env.server.release(1);
    assert_eq!(finished(&env.until_done()), [1]);
}

#[test]
fn cancel_goes_on_with_the_next_game() {
    let mut env = Env::new();
    env.server.set(|b| b.stall.insert(1));
    env.manager.add(roms(&[1, 2]));
    env.manager.add_update(None);
    env.start();
    env.until_stalled();
    env.manager.cancel_current(1);
    assert_eq!(env.manager.state().current.as_ref().unwrap().phase, Phase::Cancelling);
    env.server.release(1);
    env.until("update reached", |e| updates_reached(e) == 1);
    let state = env.manager.state();
    assert_eq!(state.halt, Halt::InstallingUpdate);
    assert_eq!(finished(&state), [2]);
    assert_eq!((state.run.cancelled, state.run.downloaded), (1, 1));
    assert!(!env.part(1).exists() && !env.file(1).exists());
}

#[test]
fn a_cancel_for_a_game_that_has_settled_leaves_the_next_one_alone() {
    let mut env = Env::new();
    env.server.set(|b| b.stall.insert(2));
    env.manager.add(roms(&[1, 2, 3]));
    // Nor the front game of a halted queue.
    env.manager.pause();
    env.manager.cancel_current(2);
    assert_eq!(waiting(&env.manager.state()), [game(1), game(2), game(3)]);
    env.manager.resume();
    env.start();
    env.until_state("second game", |s| {
        s.current.as_ref().is_some_and(|c| c.game.rom.id == 2 && c.done > 0)
    });
    env.manager.cancel_current(1);
    assert_eq!(env.manager.state().current.as_ref().unwrap().phase, Phase::Downloading);
    env.server.release(2);
    let state = env.until_done();
    assert_eq!((state.run.cancelled, state.run.downloaded), (0, 3));
}

#[test]
fn a_restored_queue_with_full_details_runs_without_listing() {
    let mut env = Env::new();
    env.manager.add(roms(&[1, 2]));
    env.restart();
    env.start();
    let state = env.until_done();
    assert_eq!(state.run.downloaded, 2);
    assert_eq!(env.server.set(|b| b.lists), 0);
}

#[test]
fn a_game_added_again_while_it_is_being_cancelled_runs_again() {
    let mut env = Env::new();
    env.server.set(|b| b.stall.insert(1));
    env.manager.add(roms(&[1, 2]));
    env.start();
    env.until_stalled();
    env.manager.cancel_current(1);
    env.manager.add(roms(&[1]));
    env.server.release(1);
    env.until_done();
    assert_eq!(env.server.requested(), [1, 2, 1]);
    assert!(env.file(1).exists());
}

#[test]
fn cancel_does_nothing_once_all_bytes_are_there() {
    let mut env = Env::new();
    let phases: Arc<Mutex<Vec<Phase>>> = Arc::default();
    let seen = phases.clone();
    *env.on_event.lock().unwrap() = Some(Box::new(move |manager, event| {
        if let ManagerEvent::Changed(state) = event
            && state.current.as_ref().is_some_and(|c| c.phase == Phase::Finishing)
        {
            manager.cancel_current(1);
            seen.lock()
                .unwrap()
                .push(manager.state().current.as_ref().unwrap().phase);
        }
    }));
    env.manager.add(roms(&[1]));
    env.start();
    let state = env.until_done();
    assert_eq!(finished(&state), [1]);
    assert_eq!(phases.lock().unwrap().first(), Some(&Phase::Finishing));
}

#[test]
fn progress_is_reported_at_most_every_100_ms() {
    let mut env = Env::new();
    env.manager.add(roms(&[1]));
    env.start();
    env.until_done();
    // The clock stands still: only the changes of phase get through.
    let events = env.events.lock().unwrap();
    let with_bytes = events
        .iter()
        .filter(|e| matches!(e, ManagerEvent::Changed(s) if s.current.as_ref().is_some_and(|c| c.done > 0)));
    assert_eq!(with_bytes.count(), 2);
}

#[test]
fn each_game_loads_and_saves_the_mapping_cache() {
    let mut env = Env::new();
    std::fs::create_dir_all(env.dir.path().join("roms/gb")).unwrap();
    std::fs::write(env.file(2), "local").unwrap();
    env.manager.add(roms(&[1]));
    env.start();
    env.until_done();
    // Written by someone else, say a scan, between two games.
    let path = env.dir.path().join("mapping.json");
    let mut cache = MappingCache::load(&path).unwrap();
    cache.add(romhop_core::mapping_cache::seed_entry(77, "gb", "Other", &[]));
    cache.save().unwrap();
    env.manager.add(roms(&[2]));
    let state = env.until_state("second", |s| s.finished.len() == 2);
    assert!(matches!(state.finished[0].outcome, Outcome::AlreadyLocal));
    assert_eq!((state.run.already_local, state.run.downloaded), (1, 0));
    let mut ids: Vec<i64> = MappingCache::load(&path)
        .unwrap()
        .entries()
        .iter()
        .map(|e| e.rom_id)
        .collect();
    ids.sort();
    assert_eq!(ids, [1, 2, 77]);
}

#[test]
fn a_restored_queue_drops_doubles_and_looks_up_missing_details() {
    let mut env = Env::with(|dir, url| {
        let old = r#"{"version":2,"paused":false,"items":[
            {"game":{"server":"URL","rom":{"id":1,"name":"G1"}}},
            {"game":{"server":"URL","rom":{"id":1,"name":"again"}}},
            {"game":{"server":"URL","rom":{"id":2,"name":"G2"}}},
            {"update":{"version":"1"}},
            {"update":{"version":"2"}}]}"#;
        std::fs::write(dir.join("download_queue.json"), old.replace("URL", url)).unwrap();
    });
    env.server.set(|b| b.list = vec![rom(1)]);
    let state = env.manager.state();
    assert_eq!(waiting(&state), [game(1), game(2), EntryId::Update]);
    env.start();
    let state = env.until_state("both settled", |s| s.finished.len() == 2);
    assert!(env.file(1).exists());
    assert!(matches!(&state.finished[0].outcome, Outcome::Failed(e) if matches!(**e, Error::NotOnServer)));
    assert_eq!(state.finished[0].game.rom.id, 2);
    assert_eq!(state.run.failed, 1);
    let events = env.events.lock().unwrap();
    assert!(
        matches!(events[0], ManagerEvent::Restored { count: 2 }),
        "{:?}",
        events[0]
    );
}

#[test]
fn a_beta_queue_takes_details_from_the_library_cache() {
    let env = Env::with(|dir, _| {
        std::fs::write(dir.join("download_queue.json"), r#"[{"Rom":{"rom_id":1,"name":"G1"}}]"#).unwrap();
    });
    romhop_core::library_cache::save(&env.dir.path().join("library.json"), &env.server.url, &roms(&[1])).unwrap();
    let mut env = env;
    env.restart();
    let state = env.manager.state();
    let romhop_core::download_manager::QueueEntry::Game(queued) = &state.waiting[0] else {
        panic!("{:?}", state.waiting)
    };
    assert!(!queued.needs_lookup);
    assert_eq!(queued.rom, rom(1));
}

#[test]
fn quitting_keeps_the_running_game_and_its_partial_file() {
    let mut env = Env::new();
    env.server.set(|b| b.stall.insert(1));
    env.manager.add(roms(&[1, 2]));
    env.start();
    env.until_stalled();
    env.quit();
    env.server.release(1);
    env.stop();
    assert_eq!(env.saved_ids(), [game(1), game(2)]);
    assert!(!env.saved().paused);
    assert!(env.part(1).exists());
    assert!(env.manager.state().finished.is_empty());
    assert_eq!(env.server.requested(), [1]);
}

#[test]
fn pause_and_resume_continue_with_a_range_request() {
    let mut env = Env::new();
    env.server.set(|b| b.stall.insert(1));
    env.manager.add(roms(&[1]));
    env.start();
    env.until_stalled();
    env.manager.pause();
    let state = env.manager.state();
    assert_eq!(state.halt, Halt::Paused);
    assert_eq!(state.current.as_ref().unwrap().phase, Phase::Pausing);
    assert!(state.partials.is_empty());
    env.server.release(1);
    let state = env.until_state("paused", |s| s.current.is_none());
    assert_eq!((state.halt.clone(), waiting(&state)), (Halt::Paused, vec![game(1)]));
    let kept = std::fs::metadata(env.part(1)).unwrap().len();
    assert!(kept > 0 && kept < BODY as u64);
    assert_eq!(state.partials[&1], (kept, Some(BODY as u64)));
    assert_eq!(state.remaining.bytes, BODY as u64 - kept);
    assert!(env.saved().paused);

    env.manager.resume();
    let state = env.until_done();
    assert_eq!(state.halt, Halt::None);
    assert!(state.partials.is_empty());
    assert_eq!(state.run.downloaded, 1);
    assert_eq!(
        env.server.set(|b| b.requests[1].1.clone()),
        Some(format!("bytes={kept}-"))
    );
    assert_eq!(std::fs::read(env.file(1)).unwrap(), vec![1u8; BODY]);
}

#[test]
fn paused_survives_a_new_manager_and_adding_does_not_resume() {
    let mut env = Env::new();
    env.put_partial(1, 1234);
    env.manager.add(roms(&[1]));
    env.manager.pause();
    env.restart();
    assert_eq!(env.manager.state().halt, Halt::Paused);
    env.manager.add(roms(&[2]));
    env.start();
    let state = env.until_state("partial measured", |s| !s.partials.is_empty());
    assert_eq!(state.partials[&1], (1234, Some(BODY as u64)));
    assert_eq!((state.halt.clone(), current(&state)), (Halt::Paused, None));
    assert_eq!(waiting(&state), [game(1), game(2)]);
    assert!(env.server.requested().is_empty());
}

#[test]
fn another_game_moved_to_the_top_runs_first_and_the_paused_one_still_resumes() {
    let mut env = Env::new();
    env.server.set(|b| b.stall.insert(1));
    env.manager.add(roms(&[1, 2]));
    env.start();
    env.until_stalled();
    env.manager.pause();
    env.server.release(1);
    env.until_state("paused", |s| s.current.is_none());
    env.manager.move_to_top(game(2));
    let state = env.until_state("new front", |s| s.waiting[0].id() == game(2));
    assert_eq!(waiting(&state), [game(2), game(1)]);
    assert!(env.part(1).exists());
    env.manager.resume();
    env.until_done();
    assert_eq!(env.server.requested(), [1, 2, 1]);
    assert!(
        env.server.set(|b| b.requests[2].1.is_some()),
        "continued, not restarted"
    );
}

#[test]
fn a_pause_that_breaks_the_connection_is_still_a_pause() {
    for before_the_answer in [false, true] {
        let mut env = Env::new();
        env.server.set(|b| {
            if before_the_answer {
                b.hold.insert(1);
            } else {
                b.stall.insert(1);
                b.cut.insert(1);
            }
        });
        env.manager.add(roms(&[1]));
        env.start();
        if before_the_answer {
            env.until_requested(1);
        } else {
            env.until_stalled();
        }
        env.manager.pause();
        env.server.set(|b| b.down = before_the_answer);
        env.server.release(1);
        let state = env.until_state("paused", |s| s.current.is_none());
        assert_eq!((state.halt.clone(), waiting(&state)), (Halt::Paused, vec![game(1)]));
        assert!(state.finished.is_empty());
    }
}

#[test]
fn a_cancel_that_breaks_the_connection_is_still_a_cancel() {
    let mut env = Env::new();
    env.server.set(|b| {
        b.stall.insert(1);
        b.cut.insert(1);
    });
    env.manager.add(roms(&[1]));
    env.start();
    env.until_stalled();
    env.manager.cancel_current(1);
    env.server.release(1);
    let state = env.until_done();
    assert!(state.finished.is_empty());
    assert_eq!(state.run.cancelled, 1);
    assert!(!env.part(1).exists(), "a broken connection would have kept it");
}

#[test]
fn pause_while_unpacking_lets_the_game_finish() {
    let mut env = Env::new();
    *env.on_event.lock().unwrap() = Some(Box::new(|manager, event| {
        if let ManagerEvent::Changed(state) = event
            && state.current.as_ref().is_some_and(|c| c.phase == Phase::Finishing)
            && state.halt == Halt::None
        {
            manager.pause();
        }
    }));
    env.manager.add(roms(&[1, 2]));
    env.start();
    let state = env.until_state("first done", |s| s.current.is_none() && s.finished.len() == 1);
    assert_eq!((state.halt.clone(), waiting(&state)), (Halt::Paused, vec![game(2)]));
    assert_eq!(env.server.requested(), [1]);
    // The same run after the pause: the counts go on.
    env.manager.resume();
    assert_eq!(env.until_done().run.downloaded, 2);
}

#[test]
fn cancel_while_paused_drops_the_front_game() {
    let mut env = Env::new();
    env.put_partial(1, 10);
    env.manager.add(roms(&[1, 2]));
    env.manager.pause();
    env.manager.cancel_current(1);
    let state = env.manager.state();
    assert_eq!((waiting(&state), state.run.cancelled), (vec![game(2)], 1));
    assert!(!env.part(1).exists());
    // An empty queue has nothing to hold back.
    env.manager.cancel_current(2);
    assert_eq!(env.manager.state().halt, Halt::None);
    assert!(!env.saved().paused);
    env.manager.pause();
    assert_eq!(env.manager.state().halt, Halt::None);
    // Not paused: nothing is the card's game while nothing runs.
    env.manager.add(roms(&[3]));
    env.manager.cancel_current(3);
    assert_eq!(waiting(&env.manager.state()), [game(3)]);
    env.start();
    env.until_done();
}

#[test]
fn resume_before_the_download_stopped_goes_on_with_it() {
    let mut env = Env::new();
    env.server.set(|b| b.stall.insert(1));
    env.manager.add(roms(&[1]));
    env.start();
    env.until_stalled();
    env.manager.pause();
    env.manager.resume();
    env.server.release(1);
    let state = env.until_done();
    assert_eq!((finished(&state), state.halt.clone()), (vec![1], Halt::None));
    assert_eq!(env.server.requested(), [1, 1]);
}

fn stopped_by(problem: Problem) -> impl Fn(&DownloadsState) -> bool {
    move |s| s.current.is_none() && s.halt == Halt::Problem(problem.clone())
}

#[test]
fn server_gone_keeps_every_game_and_goes_on_after_a_ping() {
    let mut env = Env::new();
    env.server.set(|b| b.down = true);
    env.manager.add(roms(&[1, 2]));
    env.start();
    let state = env.until_state("unreachable", stopped_by(Problem::Unreachable));
    assert_eq!(waiting(&state), [game(1), game(2)]);
    assert!(state.finished.is_empty());
    assert!(!env.saved().paused);
    assert_eq!(env.server.set(|b| b.pings), 1);

    env.advance(4);
    env.manager.add(roms(&[3])); // wakes `run`
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(env.server.set(|b| b.pings), 1);
    env.advance(1);
    env.until("second ping", |e| e.server.set(|b| b.pings) == 2);

    env.server.set(|b| b.down = false);
    // The next ping is timed from when the failed one returns, so one step of the clock can come too early.
    env.until("queue done", |e| {
        e.advance(5);
        let state = e.manager.state();
        state.current.is_none() && state.waiting.is_empty()
    });
    let state = env.manager.state();
    assert_eq!(
        (state.halt.clone(), state.run.downloaded, state.run.failed),
        (Halt::None, 3, 0)
    );
}

#[test]
fn a_connection_that_drops_keeps_the_partial_file_until_the_server_is_back() {
    let mut env = Env::new();
    env.server.set(|b| {
        b.stall.insert(1);
        b.cut.insert(1);
    });
    env.manager.add(roms(&[1]));
    env.start();
    env.until_stalled();
    env.server.set(|b| b.down = true);
    env.server.release(1);
    let state = env.until_state("unreachable", stopped_by(Problem::Unreachable));
    let kept = std::fs::metadata(env.part(1)).unwrap().len();
    assert_eq!(state.partials[&1], (kept, Some(BODY as u64)));
    env.server.set(|b| {
        b.down = false;
        b.cut.clear();
    });
    env.manager.connection_restored();
    env.until_done();
    assert_eq!(
        env.server.set(|b| b.requests[1].1.clone()),
        Some(format!("bytes={kept}-"))
    );
}

#[test]
fn a_502_with_a_failing_ping_stops_a_500_with_a_working_ping_fails_one_game() {
    let mut env = Env::new();
    env.server.set(|b| {
        b.status.insert(1, 502);
        b.ping_status = Some(503);
    });
    env.manager.add(roms(&[1, 2]));
    env.start();
    env.until_state("unreachable", stopped_by(Problem::Unreachable));
    env.server.set(|b| {
        b.status.insert(1, 500);
        b.ping_status = None;
    });
    env.manager.retry_problem();
    let state = env.until_done();
    assert_eq!((state.run.failed, state.run.downloaded), (1, 1));
}

#[test]
fn a_404_fails_one_game() {
    let mut env = Env::new();
    env.server.set(|b| b.status.insert(1, 404));
    env.manager.add(roms(&[1, 2]));
    env.start();
    let state = env.until_done();
    assert_eq!((state.halt.clone(), finished(&state)), (Halt::None, vec![2, 1]));
    assert!(matches!(&state.finished[1].outcome, Outcome::Failed(e) if matches!(**e, Error::Http { status: 404, .. })));
    assert_eq!(env.server.set(|b| b.pings), 0);
}

#[test]
fn token_folder_and_disk_problems_stop_the_queue() {
    for status in [401, 403] {
        let mut env = Env::new();
        env.server.set(|b| b.status.insert(1, status));
        env.manager.add(roms(&[1, 2]));
        env.start();
        let state = env.until_state("token", stopped_by(Problem::TokenRejected));
        assert_eq!((waiting(&state), state.finished.len()), (vec![game(1), game(2)], 0));
        env.manager.connection_restored();
        assert_eq!(env.manager.state().halt, Halt::Problem(Problem::TokenRejected));
        env.server.set(|b| b.status.clear());
        env.manager.settings_changed();
        env.until_done();
    }

    // Folder: known before the game starts.
    let mut env = Env::new();
    let good = env.settings.lock().unwrap().roms_root.clone();
    let file = env.dir.path().join("a-file");
    std::fs::write(&file, "x").unwrap();
    env.settings.lock().unwrap().roms_root = file.join("roms");
    env.manager.add(roms(&[1]));
    env.start();
    env.until_state("folder", |s| {
        matches!(s.halt, Halt::Problem(Problem::RomsRoot(_))) && s.current.is_none()
    });
    assert!(env.server.requested().is_empty());
    env.settings.lock().unwrap().roms_root = good;
    env.manager.settings_changed();
    env.until_done();
}

#[cfg(target_os = "linux")] // /dev/full
#[test]
fn a_full_disk_stops_the_queue_until_try_again() {
    let mut env = Env::new();
    std::fs::create_dir_all(env.dir.path().join("roms/gb")).unwrap();
    std::os::unix::fs::symlink("/dev/full", env.part(1)).unwrap();
    env.manager.add(roms(&[1]));
    env.start();
    env.until_state("disk", stopped_by(Problem::DiskFull));
    env.manager.settings_changed();
    env.manager.connection_restored();
    assert_eq!(env.manager.state().halt, Halt::Problem(Problem::DiskFull));
    std::fs::remove_file(env.part(1)).unwrap();
    env.manager.retry_problem();
    assert_eq!(finished(&env.until_done()), [1]);
}

#[test]
fn connection_restored_and_settings_changed_never_undo_a_pause() {
    let mut env = Env::new();
    env.server.set(|b| b.down = true);
    env.manager.add(roms(&[1]));
    env.start();
    env.until_state("unreachable", stopped_by(Problem::Unreachable));
    env.manager.pause();
    env.server.set(|b| b.down = false);
    env.advance(60);
    env.manager.add(roms(&[2]));
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(env.server.set(|b| b.pings), 1, "no ping while paused");
    env.manager.connection_restored();
    env.manager.settings_changed();
    env.manager.retry_problem();
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(env.manager.state().halt, Halt::Paused);
    assert!(env.server.requested().is_empty());
    env.manager.resume();
    env.until_done();
}

#[test]
fn settings_saved_while_a_request_fails_are_not_lost() {
    let mut env = Env::new();
    env.server.set(|b| {
        b.status.insert(1, 401);
        b.hold.insert(1);
    });
    env.manager.add(roms(&[1]));
    env.start();
    env.until_requested(1);
    env.manager.settings_changed();
    env.server.release(1);
    env.until_state("token", stopped_by(Problem::TokenRejected));
    assert_eq!(env.server.requested(), [1, 1], "tried again with the new settings");
}

#[test]
fn another_server_address_fetches_nothing_until_accepted() {
    let mut env = Env::new();
    let other = Server::start();
    env.manager.add(roms(&[1, 2]));
    env.set_address(&other.url);
    env.start();
    env.until_state("other server", stopped_by(Problem::OtherServer));
    env.manager.retry_problem();
    env.manager.settings_changed(); // still another address
    env.until_state("still other", stopped_by(Problem::OtherServer));
    assert!(other.requested().is_empty());
    assert_eq!(other.set(|b| b.pings + b.lists), 0);
    env.manager.accept_server();
    env.until_done();
    assert_eq!(other.requested(), [1, 2]);
    assert!(env.server.requested().is_empty());
}

#[test]
fn games_of_another_address_can_be_removed_or_the_address_put_back() {
    let mut env = Env::new();
    let other = Server::start();
    env.put_partial(1, 10);
    env.manager.add(roms(&[1]));
    env.set_address(&other.url);
    env.manager.add(roms(&[2]));
    env.start();
    env.until_state("other server", stopped_by(Problem::OtherServer));
    env.manager.remove_other_server();
    assert!(!env.part(1).exists());
    assert_eq!(finished(&env.until_done()), [2]);

    // Queued here, then the address changed and changed back.
    env.set_address(&env.server.url);
    env.stop();
    env.manager.add(roms(&[5]));
    env.set_address(&other.url);
    env.start();
    env.until_state("other server", stopped_by(Problem::OtherServer));
    // A trailing slash is the same address.
    env.set_address(&format!("{}/", env.server.url));
    env.manager.settings_changed();
    env.until_done();
    assert_eq!(env.server.requested(), [5]);
}

#[test]
fn an_unwritable_queue_file_does_not_block_commands() {
    let mut env = Env::with(|dir, _| std::fs::create_dir(dir.join("download_queue.json")).unwrap());
    env.manager.add(roms(&[1, 2]));
    env.manager.move_to_top(game(2));
    env.start();
    assert_eq!(finished(&env.until_done()), [1, 2]);
}

#[test]
fn a_problem_found_while_pausing_fails_no_game() {
    let mut env = Env::new();
    env.server.set(|b| {
        b.status.insert(1, 401);
        b.hold.insert(1);
    });
    env.manager.add(roms(&[1]));
    env.start();
    env.until_requested(1);
    env.manager.pause();
    env.server.release(1);
    let state = env.until_state("paused", |s| s.current.is_none());
    assert_eq!(
        (state.halt.clone(), waiting(&state), state.finished.len()),
        (Halt::Paused, vec![game(1)], 0)
    );
}

fn updates_reached(env: &Env) -> usize {
    let events = env.events.lock().unwrap();
    events
        .iter()
        .filter(|e| matches!(e, ManagerEvent::UpdateReached))
        .count()
}

#[test]
fn update_row_is_reached_removed_and_moved() {
    let mut env = Env::new();
    env.manager.add(roms(&[1]));
    env.manager.add_update(Some("1.3.0".into()));
    env.manager.add_update(None);
    env.manager.add(roms(&[2]));
    assert_eq!(waiting(&env.manager.state()), [game(1), EntryId::Update, game(2)]);
    assert!(matches!(&env.saved().entries[1], QueueEntry::Update { version: Some(v) } if v == "1.3.0"));
    env.manager.move_before(EntryId::Update, Some(game(1)));
    assert_eq!(waiting(&env.manager.state()), [EntryId::Update, game(1), game(2)]);
    env.manager.move_before(EntryId::Update, Some(game(2)));
    assert_eq!(env.saved_ids(), [game(1), EntryId::Update, game(2)]);
    env.manager.remove(EntryId::Update);
    assert_eq!(env.saved_ids(), [game(1), game(2)]);

    env.manager.add_update(None);
    env.start();
    env.until("update reached", |e| updates_reached(e) == 1);
    let state = env.manager.state();
    assert_eq!(state.halt, Halt::InstallingUpdate);
    assert_eq!((finished(&state), waiting(&state)), (vec![2, 1], vec![]));
    assert_eq!(env.saved_ids(), []);
}

#[test]
fn nothing_runs_while_installing() {
    let mut env = Env::new();
    env.manager.add_update(None);
    env.manager.add(roms(&[1, 2]));
    env.start();
    env.until_state("installing", |s| s.halt == Halt::InstallingUpdate);
    env.manager.add(roms(&[3]));
    env.manager.add_update(None);
    env.manager.cancel_current(1);
    env.manager.pause();
    env.manager.resume();
    std::thread::sleep(std::time::Duration::from_millis(100));
    let state = env.manager.state();
    assert_eq!(state.halt, Halt::InstallingUpdate);
    assert_eq!(waiting(&state), [game(1), game(2), game(3)]);
    assert!(env.server.requested().is_empty());
    // No card game here: "Clear queue" takes every row.
    env.manager.remove_waiting();
    assert!(env.manager.state().waiting.is_empty());
}

#[test]
fn continue_after_update_runs_the_rest() {
    let mut env = Env::new();
    env.manager.add_update(None);
    env.manager.add(roms(&[1]));
    env.manager.pause();
    env.start();
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(updates_reached(&env), 0, "a paused queue holds the update too");
    env.manager.resume();
    env.until_state("installing", |s| s.halt == Halt::InstallingUpdate);
    env.manager.continue_after_update();
    assert_eq!(finished(&env.until_done()), [1]);
    assert_eq!(updates_reached(&env), 1);
}

#[test]
fn commands_from_many_threads_leave_the_file_as_the_state_is() {
    let env = Env::new();
    std::thread::scope(|scope| {
        for t in 0..4 {
            let manager = &env.manager;
            scope.spawn(move || {
                for i in 0..25 {
                    let id = t * 100 + i;
                    manager.add(roms(&[id]));
                    manager.move_to_top(game(id));
                    if i % 3 == 0 {
                        manager.remove(game(id));
                    }
                }
            });
        }
    });
    assert_eq!(env.saved_ids(), waiting(&env.manager.state()));
    let events = env.events.lock().unwrap();
    let Some(ManagerEvent::Changed(last)) = events.last() else {
        panic!("no event")
    };
    assert_eq!(
        waiting(last),
        env.saved_ids(),
        "events arrive in the order of the changes"
    );
}

#[test]
fn a_looked_up_game_keeps_its_progress_when_paused() {
    let mut env = Env::new();
    std::fs::write(env.queue_path(), r#"[{"Rom":{"rom_id":1,"name":"G1"}}]"#).unwrap();
    env.restart();
    env.server.set(|b| {
        b.list = vec![rom(1)];
        b.stall.insert(1);
    });
    env.start();
    env.until_stalled();
    env.manager.pause();
    env.server.release(1);
    let state = env.until_state("paused", |s| s.current.is_none());
    let kept = std::fs::metadata(env.part(1)).unwrap().len();
    assert_eq!(state.partials[&1], (kept, Some(BODY as u64)));
}

#[test]
fn a_missing_login_stops_the_queue_and_keeps_every_game() {
    for missing in [LoginMissing::Url, LoginMissing::Token] {
        let mut env = Env::new();
        env.put_partial(1, 1234);
        env.connect.set(|l| l.missing = Some(missing));
        env.manager.add(roms(&[1, 2]));
        env.start();
        let stopped = stopped_by(Problem::LoginMissing(missing));
        let state = env.until_state("no login", |s| stopped(s) && !s.partials.is_empty());
        assert_eq!((waiting(&state), state.finished.len()), (vec![game(1), game(2)], 0));
        assert_eq!(state.partials[&1], (1234, Some(BODY as u64)));
        assert!(env.part(1).exists() && !env.saved().paused);
        env.manager.connection_restored();
        assert_eq!(env.manager.state().halt, Halt::Problem(missing_login(missing)));
        env.manager.retry_problem();
        env.until("tried again", |e| e.connect.set(|l| l.calls) == 2);
        env.until_state("no login again", &stopped);
        env.connect.set(|l| l.missing = None);
        env.manager.settings_changed();
        assert_eq!(env.until_done().run.downloaded, 2);
    }
}

fn missing_login(missing: LoginMissing) -> Problem {
    Problem::LoginMissing(missing)
}

#[test]
fn a_login_saved_while_connecting_fails_is_not_lost() {
    let mut env = Env::new();
    env.connect.set(|l| {
        l.missing = Some(LoginMissing::Token);
        l.blocked = true;
    });
    env.manager.add(roms(&[1]));
    env.start();
    env.until("connecting", |e| e.connect.set(|l| l.calls) == 1);
    env.manager.settings_changed();
    env.connect.set(|l| l.blocked = false);
    env.until_state("no login", stopped_by(Problem::LoginMissing(LoginMissing::Token)));
    assert_eq!(env.connect.set(|l| l.calls), 2, "tried again with the new settings");
}

#[test]
fn a_ping_that_cannot_log_in_stops_for_the_login() {
    let mut env = Env::new();
    env.server.set(|b| b.down = true);
    env.manager.add(roms(&[1]));
    env.start();
    env.until_state("unreachable", stopped_by(Problem::Unreachable));
    env.connect.set(|l| l.missing = Some(LoginMissing::Token));
    env.advance(60);
    env.until_state("no login", stopped_by(Problem::LoginMissing(LoginMissing::Token)));
}

#[test]
fn a_removed_games_partial_file_goes_without_a_login() {
    let env = Env::new();
    env.connect.set(|l| l.missing = Some(LoginMissing::Token));
    env.put_partial(2, 10);
    env.manager.add(roms(&[1, 2]));
    env.manager.remove(game(2));
    assert!(!env.part(2).exists());
    assert_eq!(env.connect.set(|l| l.calls), 0);
}

#[test]
fn commands_return_while_connect_blocks() {
    let mut env = Env::new();
    env.connect.set(|l| l.blocked = true);
    let returns = |env: &Env, commands: fn(&DownloadManager)| {
        let (done, returned) = std::sync::mpsc::channel();
        let manager = env.manager.clone();
        std::thread::spawn(move || {
            commands(&manager);
            done.send(()).unwrap();
        });
        returned
            .recv_timeout(std::time::Duration::from_secs(20))
            .expect("a command waits for connect");
    };
    // Paused: the card's game is dropped by the command itself.
    returns(&env, |m| {
        m.add(roms(&[1, 2, 3]));
        m.pause();
        m.cancel_current(1);
        m.remove(game(3));
        m.remove_waiting();
        m.resume();
        m.add(roms(&[4, 5]));
    });
    assert_eq!(env.connect.set(|l| l.calls), 0);
    env.start();
    env.until("connecting", |e| e.connect.set(|l| l.calls) == 1);
    returns(&env, |m| {
        m.add(roms(&[6, 7]));
        m.remove(game(4));
        m.remove_waiting();
        m.cancel_current(2);
    });
    assert_eq!(env.connect.set(|l| l.calls), 1);
    env.connect.set(|l| l.blocked = false);
    assert!(env.until_done().finished.is_empty());
}

#[test]
fn an_address_saved_while_connecting_fetches_nothing_from_the_new_server() {
    for told in [false, true] {
        let mut env = Env::new();
        let other = Server::start();
        env.connect.set(|l| l.blocked = true);
        env.manager.add(roms(&[1]));
        env.start();
        env.until("connecting", |e| e.connect.set(|l| l.calls) == 1);
        env.set_address(&other.url);
        if told {
            env.manager.settings_changed();
        }
        env.connect.set(|l| l.blocked = false);
        let state = env.until_state("other server", stopped_by(Problem::OtherServer));
        assert_eq!((waiting(&state), state.finished.len()), (vec![game(1)], 0));
        assert!(other.requested().is_empty() && env.server.requested().is_empty());
        assert_eq!(other.set(|b| b.pings + b.lists), 0);
    }
}

#[test]
fn a_blank_address_is_a_missing_login_and_loses_nothing() {
    let mut env = Env::new();
    env.put_partial(1, 10);
    env.manager.add(roms(&[1]));
    env.set_address("");
    env.start();
    let stopped = stopped_by(Problem::LoginMissing(LoginMissing::Url));
    env.until_state("no address", &stopped);
    env.manager.accept_server();
    env.manager.remove_other_server();
    assert!(env.part(1).exists());
    assert_eq!(env.saved_ids(), [game(1)]);
    assert!(matches!(&env.saved().entries[0], QueueEntry::Game(g) if g.server == env.server.url));
    assert_eq!(env.connect.set(|l| l.calls), 0);

    env.set_address(&env.server.url);
    env.manager.settings_changed();
    assert_eq!(finished(&env.until_done()), [1]);
}

#[test]
fn a_game_queued_without_an_address_takes_the_one_it_runs_with() {
    let mut env = Env::new();
    env.set_address("");
    env.manager.add(roms(&[1, 2]));
    let path = env.queue_path();
    let text = || std::fs::read_to_string(&path).unwrap();
    assert!(text().contains(r#""server": """#), "{}", text());
    env.set_address(&env.server.url);
    // Blank is not "another address".
    env.manager.remove_other_server();
    assert_eq!(env.saved_ids(), [game(1), game(2)]);
    env.server.set(|b| b.hold.insert(1));
    env.start();
    env.until_requested(1);
    let state = env.manager.state();
    assert_eq!(state.current.as_ref().unwrap().game.server, env.server.url);
    assert!(text().contains(&env.server.url), "filled in on disk: {}", text());
    env.server.release(1);
    assert_eq!(env.until_done().run.downloaded, 2);
}

type Seen = (Phase, Option<u64>);

#[test]
fn unpacking_is_recognized_without_a_known_size() {
    let mut env = Env::new();
    env.server.set(|b| b.no_length.insert(1));
    let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
    let phases = seen.clone();
    *env.on_event.lock().unwrap() = Some(Box::new(move |manager, event| {
        let ManagerEvent::Changed(state) = event else { return };
        let Some(current) = state.current.as_ref() else { return };
        if current.phase == Phase::Finishing && state.halt == Halt::None {
            manager.cancel_current(current.game.rom.id);
            manager.pause();
            let after = manager.state();
            let after = after.current.as_ref().unwrap();
            phases.lock().unwrap().push((after.phase, after.total));
        }
    }));
    env.manager.add(roms(&[1, 2]));
    env.start();
    let state = env.until_state("first done", |s| s.current.is_none() && s.finished.len() == 1);
    assert_eq!(seen.lock().unwrap().first(), Some(&(Phase::Finishing, None)));
    assert_eq!((state.halt.clone(), state.run.cancelled), (Halt::Paused, 0));
    assert!(env.file(1).exists());
}

#[test]
fn a_panicking_listener_does_not_silence_the_rest() {
    let env = Env::new();
    *env.on_event.lock().unwrap() = Some(Box::new(|_, _| panic!("listener")));
    let manager = env.manager.clone();
    assert!(std::thread::spawn(move || manager.add(roms(&[1]))).join().is_err());
    *env.on_event.lock().unwrap_or_else(|e| e.into_inner()) = None;
    env.manager.add(roms(&[2]));
    assert_eq!(env.changes(), 2);
}

#[test]
fn a_stop_measured_in_the_old_folder_is_measured_again() {
    let mut env = Env::new();
    env.server.set(|b| b.stall.insert(1));
    env.manager.add(roms(&[1]));
    env.start();
    env.until_stalled();
    env.manager.pause();
    let new = env.dir.path().join("new-roms");
    std::fs::create_dir_all(new.join("gb")).unwrap();
    std::fs::write(new.join("gb/G1.gb.part"), [1u8; 77]).unwrap();
    std::fs::write(
        new.join("gb/G1.gb.part.json"),
        format!(r#"{{"size":{BODY},"validator":"x"}}"#),
    )
    .unwrap();
    env.settings.lock().unwrap().roms_root = new;
    env.manager.settings_changed();
    env.server.release(1);
    env.until_state("measured", |s| s.partials.get(&1) == Some(&(77, Some(BODY as u64))));
}

#[test]
fn a_dropped_game_takes_its_measured_progress_with_it() {
    let mut env = Env::new();
    env.put_partial(1, 10);
    env.manager.add(roms(&[1, 2]));
    env.manager.pause();
    env.start();
    env.until_state("measured", |s| !s.partials.is_empty());
    env.stop(); // nothing measures any more
    env.manager.remove(game(1));
    env.manager.add(roms(&[1]));
    env.manager.move_to_top(game(1));
    assert!(env.manager.state().partials.is_empty());
}

#[test]
fn a_ping_answered_with_401_or_403_is_a_rejected_token() {
    for status in [401, 403] {
        // Right after a failed download.
        let mut env = Env::new();
        env.server.set(|b| {
            b.status.insert(1, 502);
            b.ping_status = Some(status);
        });
        env.manager.add(roms(&[1]));
        env.start();
        env.until_state("token", stopped_by(Problem::TokenRejected));

        // The one the queue sends by itself.
        let mut env = Env::new();
        env.server.set(|b| b.down = true);
        env.manager.add(roms(&[1]));
        env.start();
        env.until_state("unreachable", stopped_by(Problem::Unreachable));
        env.server.set(|b| {
            b.down = false;
            b.ping_status = Some(status);
        });
        env.advance(60);
        env.until_state("token after ping", stopped_by(Problem::TokenRejected));
        assert!(env.server.requested().is_empty());
    }
}

#[test]
fn one_listing_settles_every_looked_up_game() {
    let mut env = Env::new();
    let old = r#"[{"Rom":{"rom_id":1,"name":"A"}},{"Rom":{"rom_id":2,"name":"B"}},{"Rom":{"rom_id":3,"name":"C"}}]"#;
    std::fs::write(env.queue_path(), old).unwrap();
    env.restart();
    env.server.set(|b| b.list = vec![rom(3)]);
    env.start();
    let state = env.until_done();
    assert_eq!((state.run.failed, state.run.downloaded), (2, 1));
    assert_eq!(finished(&state), [3, 2, 1]);
    assert_eq!(env.server.set(|b| b.lists), 1);

    // "Try again" asks the server anew.
    env.server.set(|b| b.list = vec![rom(1), rom(3)]);
    env.manager.retry(1);
    let state = env.until_state("retried", |s| s.finished.len() == 3 && s.current.is_none());
    assert_eq!((finished(&state), state.run.downloaded), (vec![1, 3, 2], 1));
    assert_eq!(env.server.set(|b| b.lists), 2, "{state:?}");
}

/// The average speed, with the last second closed.
fn average(env: &Env) -> u64 {
    env.advance(1);
    env.manager.state().speed.average
}

#[test]
fn unpacking_is_not_download_time() {
    let mut env = Env::new();
    let clock = env.clock.clone();
    *env.on_event.lock().unwrap() = Some(Box::new(move |_, event| {
        if let ManagerEvent::Changed(state) = event
            && state.current.as_ref().is_some_and(|c| c.phase == Phase::Finishing)
        {
            *clock.lock().unwrap() += std::time::Duration::from_secs(10);
        }
    }));
    env.manager.add(roms(&[1]));
    env.start();
    env.until_done();
    assert_eq!(average(&env), BODY as u64);
}

#[test]
fn pinging_is_not_download_time() {
    let mut env = Env::new();
    env.server.set(|b| {
        b.stall.insert(1);
        b.cut.insert(1);
        b.hold_pings = true;
    });
    env.manager.add(roms(&[1]));
    env.start();
    env.until_stalled();
    env.server.release(1);
    env.until("ping", |e| e.server.set(|b| b.pings) == 1);
    env.advance(10);
    env.server.set(|b| b.hold_pings = false);
    env.until_done();
    assert_eq!(average(&env), STALL as u64);
}

/// A queue of the betas: ids and names only, so the server is asked for the rest.
fn beta_queue(env: &mut Env, ids: &[i64]) {
    let items: Vec<String> = ids
        .iter()
        .map(|id| format!(r#"{{"Rom":{{"rom_id":{id},"name":"G{id}"}}}}"#))
        .collect();
    std::fs::write(env.queue_path(), format!("[{}]", items.join(","))).unwrap();
    env.restart();
}

#[test]
fn a_looked_up_game_queued_without_an_address_takes_the_listed_one() {
    let mut env = Env::with(|dir, _| {
        let old = r#"{"version":2,"paused":false,"items":[
            {"game":{"server":"","rom":{"id":1,"name":"G1"}}},
            {"game":{"server":"","rom":{"id":2,"name":"G2"}}}]}"#;
        std::fs::write(dir.join("download_queue.json"), old).unwrap();
    });
    env.server.set(|b| {
        b.list = roms(&[1, 2]);
        b.hold.insert(1);
    });
    env.start();
    env.until_requested(1);
    let state = env.manager.state();
    let QueueEntry::Game(second) = &state.waiting[0] else {
        panic!("{:?}", state.waiting)
    };
    assert_eq!((second.needs_lookup, &second.server), (false, &env.server.url));
    assert!(matches!(&env.saved().entries[1], QueueEntry::Game(g) if g.server == env.server.url));
    env.server.release(1);
}

#[test]
fn a_listing_in_flight_while_settings_are_saved_marks_nothing_as_missing() {
    // Without game 1 in the old listing it is the running one that is missing, else a waiting one.
    for old in [&[][..], &[1]] {
        let mut env = Env::new();
        beta_queue(&mut env, &[1, 2]);
        env.server.set(|b| {
            b.list = roms(old);
            b.hold_lists = true;
        });
        env.start();
        env.until("listing", |e| e.server.set(|b| b.lists) == 1);
        env.manager.settings_changed();
        env.server.set(|b| {
            b.list = roms(&[1, 2]);
            b.hold_lists = false;
        });
        let state = env.until_done();
        assert_eq!((state.run.downloaded, state.run.failed), (2, 0), "{old:?}");
    }
}

// The mapping cache is a pipe: the run waits in it, after its last look at the cancel token.
#[cfg(unix)]
#[test]
fn a_cancelled_game_that_is_already_local_does_not_show_as_finished() {
    let mut env = Env::new();
    std::fs::create_dir_all(env.file(1).parent().unwrap()).unwrap();
    std::fs::write(env.file(1), "mine").unwrap();
    let cache = env.dir.path().join("mapping.json");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&cache)
            .status()
            .unwrap()
            .success()
    );
    env.manager.add(roms(&[1]));
    env.start();
    // Opens once the run reads.
    let mut pipe = std::fs::OpenOptions::new().write(true).open(&cache).unwrap();
    env.manager.cancel_current(1);
    // Read again when the entry is saved: by then a plain file is there.
    let plain = env.dir.path().join("plain.json");
    std::fs::write(&plain, "[]").unwrap();
    std::fs::rename(&plain, &cache).unwrap();
    pipe.write_all(b"[]").unwrap();
    drop(pipe);
    let state = env.until_done();
    assert!(state.finished.is_empty());
    assert_eq!((state.run.cancelled, state.run.already_local), (1, 0));
    assert_eq!(std::fs::read(env.file(1)).unwrap(), b"mine");
    let events = env.events.lock().unwrap();
    assert!(!events.iter().any(|e| matches!(e, ManagerEvent::GameSettled { .. })));
}

#[test]
fn a_game_moved_to_the_new_address_while_connecting_is_looked_up_there() {
    let mut env = Env::new();
    beta_queue(&mut env, &[1]);
    let other = Server::start();
    other.set(|b| b.list = roms(&[1]));
    env.connect.set(|l| l.blocked = true);
    env.start();
    env.until("connecting", |e| e.connect.set(|l| l.calls) == 1);
    env.set_address(&other.url);
    env.manager.settings_changed();
    env.manager.accept_server();
    env.connect.set(|l| l.blocked = false);
    let state = env.until_done();
    assert_eq!((state.run.downloaded, state.run.failed), (1, 0));
    assert_eq!(other.requested(), [1]);
}

#[test]
fn a_cache_entry_written_during_a_download_survives() {
    let mut env = Env::new();
    env.server.set(|b| b.stall.insert(1));
    env.manager.add(roms(&[1]));
    env.start();
    env.until_stalled();
    // Written by someone else, say a scan, while the game downloads.
    let path = env.dir.path().join("mapping.json");
    let mut cache = MappingCache::load(&path).unwrap();
    cache.add(romhop_core::mapping_cache::seed_entry(77, "gb", "Other", &[]));
    cache.save().unwrap();
    env.server.release(1);
    env.until_done();
    let mut ids: Vec<i64> = MappingCache::load(&path)
        .unwrap()
        .entries()
        .iter()
        .map(|e| e.rom_id)
        .collect();
    ids.sort();
    assert_eq!(ids, [1, 77]);
}

#[test]
fn removing_a_game_leaves_the_partial_file_another_one_shares() {
    let env = Env::new();
    env.put_partial(1, 10);
    // Another platform in the same folder with the same file name.
    let mut twin = rom(2);
    twin.fs_name = "G1.gb".into();
    env.manager.add(vec![rom(1), twin, rom(3)]);
    env.manager.remove(game(2));
    assert!(env.part(1).exists());
    env.manager.remove(game(1));
    assert!(!env.part(1).exists());
}

#[test]
fn a_file_name_too_long_for_its_sidecar_still_downloads() {
    let mut env = Env::new();
    let mut long = rom(1);
    long.fs_name = format!("{}.gb", "a".repeat(240));
    long.fs_name_no_ext = "a".repeat(240);
    let file = env.dir.path().join("roms/gb").join(&long.fs_name);
    env.manager.add(vec![long]);
    env.start();
    let state = env.until_done();
    assert!(
        matches!(state.finished[0].outcome, Outcome::Downloaded),
        "{:?}",
        state.finished[0].outcome
    );
    assert!(file.exists());
}

#[test]
fn a_game_found_on_disk_loses_its_old_partial_file() {
    let mut env = Env::new();
    env.put_partial(1, 10);
    std::fs::write(env.file(1), "mine").unwrap();
    env.manager.add(roms(&[1]));
    env.start();
    env.until_done();
    assert!(!env.part(1).exists());
}

/// Nothing to ping for yet: `run` was woken and did not.
fn no_ping_beyond(env: &Env, pings: usize) {
    env.manager.add(roms(&[99])); // wakes `run`
    std::thread::sleep(std::time::Duration::from_millis(100));
    env.manager.remove(game(99));
    assert_eq!(env.server.set(|b| b.pings), pings);
}

/// Waits for ping number `pings` and until the next one is set: the manager reads its clock for that, and once
/// more afterwards.
fn pinged(env: &Env, pings: usize) {
    env.until("ping and the next one set", |e| {
        e.server
            .set(|b| b.pings == pings && b.clock_reads.load(Ordering::SeqCst) >= b.reads_at_ping + 2)
    });
}

#[test]
fn pings_come_every_5_seconds_for_5_minutes_then_every_30() {
    let mut env = Env::new();
    env.server.set(|b| b.down = true);
    env.manager.add(roms(&[1]));
    env.start();
    env.until_state("unreachable", stopped_by(Problem::Unreachable));
    env.advance(5);
    pinged(&env, 2);
    env.advance(4);
    no_ping_beyond(&env, 2);
    env.advance(1);
    pinged(&env, 3);
    // Five minutes after the outage began.
    env.advance(290);
    pinged(&env, 4);
    env.advance(29);
    no_ping_beyond(&env, 4);
    env.advance(1);
    pinged(&env, 5);
    // "Try again" that fails again is the same outage.
    env.manager.retry_problem();
    pinged(&env, 6);
    env.until_state("unreachable again", stopped_by(Problem::Unreachable));
    env.advance(29);
    no_ping_beyond(&env, 6);
    env.advance(1);
    pinged(&env, 7);
}

#[test]
fn bytes_that_arrive_end_the_outage() {
    let mut env = Env::new();
    env.server.set(|b| b.down = true);
    env.manager.add(roms(&[1]));
    env.start();
    env.until_state("unreachable", stopped_by(Problem::Unreachable));
    env.advance(600);
    pinged(&env, 2);
    env.server.set(|b| {
        b.down = false;
        b.stall.insert(1);
        b.cut.insert(1);
    });
    env.manager.retry_problem();
    env.until_stalled();
    env.server.set(|b| b.down = true);
    env.server.release(1);
    env.until_state("unreachable again", stopped_by(Problem::Unreachable));
    let pings = env.server.set(|b| b.pings);
    env.advance(5);
    pinged(&env, pings + 1);
}

/// Game 1 stalls with its first bytes, games 2 and 3 wait.
fn three_with_the_first_stalled() -> Env {
    let mut env = Env::new();
    env.server.set(|b| b.stall.insert(1));
    env.manager.add(roms(&[1, 2, 3]));
    env.start();
    env.until_stalled();
    env
}

fn range_of(env: &Env, request: usize) -> Option<String> {
    env.server.set(|b| b.requests[request].1.clone())
}

#[test]
fn move_to_top_stops_the_running_game_which_resumes_right_after() {
    let env = three_with_the_first_stalled();
    env.server.set(|b| b.hold.insert(3));
    env.manager.move_to_top(game(3));
    let state = env.manager.state();
    assert_eq!(state.current.as_ref().unwrap().phase, Phase::Switching);
    assert_eq!((current(&state), waiting(&state)), (Some(1), vec![game(3), game(2)]));
    assert_eq!(state.chosen, Some(3));
    assert_eq!(env.saved_ids(), [game(1), game(3), game(2)]);
    assert!(!env.saved().paused);
    env.server.release(1);
    env.until_requested(3);
    let state = env.manager.state();
    assert_eq!((state.halt.clone(), current(&state)), (Halt::None, Some(3)));
    assert_eq!(waiting(&state), [game(1), game(2)]);
    assert_eq!(env.saved_ids(), [game(3), game(1), game(2)]);
    assert_eq!(state.chosen, None, "it is on its way");
    assert!(state.finished.is_empty());
    assert_eq!(state.run, Default::default());
    assert!(env.part(1).exists());
    env.server.release(3);
    assert_eq!(env.until_done().run.downloaded, 3);
    assert_eq!(env.server.requested(), [1, 3, 1, 2]);
    assert!(range_of(&env, 2).is_some(), "continued, not restarted");
}

#[test]
fn move_to_top_while_unpacking_runs_the_chosen_game_next() {
    let mut env = Env::new();
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let chosen = seen.clone();
    *env.on_event.lock().unwrap() = Some(Box::new(move |manager, event| {
        if let ManagerEvent::Changed(state) = event
            && state.current.as_ref().is_some_and(|c| c.phase == Phase::Finishing)
            && current(state) == Some(1)
        {
            chosen.lock().unwrap().push(state.chosen);
            manager.move_to_top(game(3));
        }
    }));
    env.manager.add(roms(&[1, 2, 3]));
    env.start();
    assert_eq!(env.until_done().run.downloaded, 3);
    assert_eq!(env.server.requested(), [1, 3, 2]);
    // Nothing was asked for at first; then the snapshot names the game while the other is unpacked.
    assert_eq!(seen.lock().unwrap()[..2], [None, Some(3)]);
}

#[test]
fn move_to_top_while_cancelling_announces_the_chosen_game() {
    let mut env = Env::new();
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let chosen = seen.clone();
    *env.on_event.lock().unwrap() = Some(Box::new(move |manager, event| {
        let cancelling = |s: &DownloadsState| s.current.as_ref().is_some_and(|c| c.phase == Phase::Cancelling);
        if let ManagerEvent::Changed(state) = event
            && cancelling(state)
            && chosen.lock().unwrap().is_empty()
        {
            manager.move_to_top(game(3));
            let state = manager.state();
            chosen.lock().unwrap().push((cancelling(&state), state.chosen));
        }
    }));
    env.server.set(|b| b.hold.insert(1));
    env.manager.add(roms(&[1, 2, 3]));
    env.start();
    env.until_requested(1);
    env.manager.cancel_current(1);
    env.server.release(1);
    env.until_done();
    assert_eq!(*seen.lock().unwrap(), [(true, Some(3))]);
    assert_eq!(env.server.requested(), [1, 3, 2]);
}

#[test]
fn the_chosen_game_is_the_one_that_will_take_the_card() {
    let env = three_with_the_first_stalled();
    env.manager.move_to_top(game(3));
    env.manager.move_before(game(2), Some(game(3)));
    assert_eq!(env.manager.state().chosen, Some(2), "moved above it");
    env.manager.pause();
    assert_eq!(env.manager.state().chosen, Some(2), "paused, it still takes the card");
    env.manager.remove(game(3));
    assert_eq!(env.manager.state().chosen, None, "the asked game left: no switch");
    env.server.release(1);
}

#[test]
fn move_to_top_while_paused_does_not_resume() {
    let env = three_with_the_first_stalled();
    env.manager.pause();
    env.server.release(1);
    env.until_state("paused", |s| s.current.is_none());
    env.manager.move_to_top(game(2));
    let state = env.manager.state();
    assert_eq!((state.halt.clone(), current(&state)), (Halt::Paused, None));
    assert_eq!(waiting(&state), [game(2), game(1), game(3)]);
    assert!(env.saved().paused);
    assert!(env.part(1).exists());
    env.manager.resume();
    env.until_done();
    assert_eq!(env.server.requested(), [1, 2, 1, 3]);
    assert!(range_of(&env, 2).is_some(), "continued, not restarted");
}

#[test]
fn a_game_chosen_while_a_pause_is_on_its_way_ends_up_on_the_card_paused() {
    let env = three_with_the_first_stalled();
    env.manager.pause();
    env.manager.move_to_top(game(3));
    let state = env.manager.state();
    assert_eq!(state.current.as_ref().unwrap().phase, Phase::Pausing);
    assert_eq!((state.halt.clone(), state.chosen), (Halt::Paused, Some(3)));
    env.server.release(1);
    let state = env.until_state("paused", |s| s.current.is_none());
    assert_eq!(state.halt, Halt::Paused);
    assert_eq!(waiting(&state), [game(3), game(1), game(2)]);
    assert_eq!(env.server.requested(), [1]);
}

#[test]
fn the_later_of_two_move_to_tops_wins() {
    let env = three_with_the_first_stalled();
    env.manager.move_to_top(game(2));
    env.manager.move_to_top(game(3));
    env.server.release(1);
    env.until_done();
    assert_eq!(env.server.requested(), [1, 3, 1, 2]);
}

#[test]
fn a_pause_during_the_switch_stays_paused_on_the_chosen_game() {
    let env = three_with_the_first_stalled();
    env.manager.move_to_top(game(3));
    env.manager.pause();
    assert_eq!(env.manager.state().current.as_ref().unwrap().phase, Phase::Pausing);
    env.server.release(1);
    let state = env.until_state("paused", |s| s.current.is_none());
    assert_eq!(state.halt, Halt::Paused);
    assert_eq!(waiting(&state), [game(3), game(1), game(2)]);
    assert_eq!(env.server.requested(), [1]);
}

#[test]
fn quitting_during_the_switch_keeps_both_games() {
    let mut env = three_with_the_first_stalled();
    env.manager.move_to_top(game(3));
    env.quit();
    env.server.release(1);
    env.stop();
    assert_eq!(env.saved_ids(), [game(3), game(1), game(2)]);
    assert!(env.part(1).exists());
}

#[test]
fn a_chosen_game_removed_during_the_switch_leaves_the_order_as_it_is() {
    let env = three_with_the_first_stalled();
    env.manager.move_to_top(game(3));
    env.manager.remove(game(3));
    env.server.release(1);
    assert_eq!(env.until_done().run.downloaded, 2);
    assert_eq!(env.server.requested(), [1, 1, 2]);
}

#[test]
fn cancel_still_works_during_the_switch() {
    let env = three_with_the_first_stalled();
    env.manager.move_to_top(game(3));
    env.manager.cancel_current(1);
    env.server.release(1);
    let state = env.until_done();
    assert_eq!((state.run.cancelled, state.run.downloaded), (1, 2));
    assert_eq!(env.server.requested(), [1, 3, 2]);
}

#[test]
fn move_to_top_does_nothing_for_the_update_and_the_running_game() {
    let env = three_with_the_first_stalled();
    env.manager.add_update(None);
    let changes = env.changes();
    env.manager.move_to_top(EntryId::Update);
    env.manager.move_to_top(game(1));
    env.manager.move_to_top(game(9));
    assert_eq!(env.changes(), changes);
    env.server.release(1);
    env.until_state("update", |s| s.halt == Halt::InstallingUpdate);
    env.manager.add(roms(&[4, 5]));
    env.manager.move_to_top(game(5));
    let state = env.manager.state();
    assert_eq!((state.halt.clone(), current(&state)), (Halt::InstallingUpdate, None));
    assert_eq!(waiting(&state), [game(5), game(4)]);
}

#[test]
fn move_to_top_does_not_resume_a_stopped_queue() {
    let mut env = Env::new();
    env.server.set(|b| b.down = true);
    env.manager.add(roms(&[1, 2]));
    env.start();
    env.until_state("unreachable", stopped_by(Problem::Unreachable));
    env.manager.move_to_top(game(2));
    let state = env.manager.state();
    assert!(stopped_by(Problem::Unreachable)(&state));
    assert_eq!(waiting(&state), [game(2), game(1)]);
}

#[test]
fn an_answer_from_romm_ends_the_outage() {
    let mut env = Env::new();
    env.server.set(|b| b.down = true);
    env.manager.add(roms(&[1, 2]));
    env.start();
    env.until_state("unreachable", stopped_by(Problem::Unreachable));
    env.advance(600);
    pinged(&env, 2);
    // Game 1 is answered with a 404, then the server is gone again.
    env.server.set(|b| {
        b.down = false;
        b.status.insert(1, 404);
        b.status.insert(2, 502);
        b.ping_status = Some(503);
    });
    env.manager.retry_problem();
    env.until_state("unreachable again", |s| {
        s.finished.len() == 1 && stopped_by(Problem::Unreachable)(s)
    });
    let pings = env.server.set(|b| b.pings);
    pinged(&env, pings);
    env.advance(5);
    pinged(&env, pings + 1);
}

/// Games 1 and 2 share a file name in one folder, as two platforms can.
fn twins() -> Vec<romhop_core::Rom> {
    let mut twin = rom(2);
    twin.fs_name = "G1.gb".into();
    vec![rom(1), twin]
}

#[test]
fn removing_a_waiting_game_leaves_the_running_games_partial_file() {
    let mut env = Env::new();
    env.server.set(|b| b.stall.insert(1));
    env.manager.add(twins());
    env.start();
    env.until_stalled();
    env.manager.remove(game(2));
    assert!(env.part(1).exists());
    env.server.release(1);
    env.until_done();
}

#[test]
fn cancelling_a_game_leaves_the_partial_file_a_waiting_one_shares() {
    let mut env = Env::new();
    env.put_partial(1, 10);
    env.connect.set(|l| l.blocked = true);
    env.server.set(|b| b.hold.insert(2));
    env.manager.add(twins());
    env.start();
    env.until("connecting", |e| e.connect.set(|l| l.calls) == 1);
    env.manager.cancel_current(1);
    env.connect.set(|l| l.blocked = false);
    env.until_state("second game", |s| current(s) == Some(2));
    assert!(env.part(1).exists());
}

#[test]
fn a_switch_whose_request_breaks_is_still_a_switch() {
    let env = three_with_the_first_stalled();
    env.server.set(|b| {
        b.cut.insert(1);
        b.hold.insert(3);
    });
    env.manager.move_to_top(game(3));
    env.server.release(1);
    env.until_requested(3);
    let state = env.manager.state();
    assert_eq!(
        (state.halt.clone(), waiting(&state)),
        (Halt::None, vec![game(1), game(2)])
    );
    assert!(state.finished.is_empty());
    env.server.set(|b| b.cut.clear());
    env.server.release(3);
    assert_eq!(env.until_done().run.downloaded, 3);
    assert_eq!(env.server.requested(), [1, 3, 1, 2]);
}

#[test]
fn every_waiting_game_reports_what_is_there() {
    let mut env = Env::new();
    env.manager.add(roms(&(1..=500).collect::<Vec<_>>()));
    env.manager.pause();
    env.put_partial(2, 1234);
    env.put_partial(400, 77);
    env.restart();
    let before = env.changes();
    env.start();
    let state = env.until_state("measured", |s| !s.partials.is_empty());
    assert_eq!(state.partials.len(), 2);
    assert_eq!(state.partials[&2], (1234, Some(BODY as u64)));
    assert_eq!(state.partials[&400], (77, Some(BODY as u64)));
    // One report for all of them.
    env.stop();
    assert_eq!(env.changes(), before + 1);
    // What is there is not left to download.
    assert_eq!(state.remaining.bytes, 500 * BODY as u64 - 1234 - 77);
}

#[test]
fn a_change_of_settings_measures_the_waiting_games_again() {
    let mut env = Env::new();
    env.manager.add(roms(&[1, 2]));
    env.manager.pause();
    env.put_partial(2, 10);
    env.start();
    env.until_state("measured", |s| s.partials.contains_key(&2));
    env.settings.lock().unwrap().roms_root = env.dir.path().to_owned();
    env.manager.settings_changed();
    env.until_state("gone", |s| s.partials.is_empty());
}

#[test]
fn a_switch_keeps_reporting_what_the_interrupted_game_has() {
    let env = three_with_the_first_stalled();
    assert!(env.manager.state().current.as_ref().unwrap().resumes);
    env.server.set(|b| b.hold.insert(3));
    env.manager.move_to_top(game(3));
    env.server.release(1);
    env.until_requested(3);
    let state = env.manager.state();
    let (done, total) = state.partials[&1];
    assert!(done >= STALL as u64 && done < BODY as u64, "{done}");
    assert_eq!(total, Some(BODY as u64));
    assert_eq!(state.remaining.bytes, 3 * BODY as u64 - done);
    env.server.set(|b| b.stall.insert(1));
    env.server.release(3);
    let state = env.until_state("resumed", |s| current(s) == Some(1));
    let running = state.current.as_ref().unwrap();
    assert!(running.resumes && running.done >= done, "{}", running.done);
    assert!(!state.partials.contains_key(&1));
    env.server.release(1);
}

#[test]
fn a_game_added_during_a_download_reports_its_partial_file() {
    let mut env = Env::new();
    env.server.set(|b| b.hold.insert(1));
    env.manager.add(roms(&[1]));
    env.start();
    env.until_requested(1);
    env.put_partial(2, 10);
    env.manager.add(roms(&[2]));
    env.server.set(|b| b.stall.insert(1));
    env.server.set(|b| b.hold.remove(&1));
    let state = env.until_state("measured", |s| s.partials.contains_key(&2));
    assert_eq!(current(&state), Some(1));
    env.server.release(1);
}

/// The queue's measuring writes nothing into the ROMs folder, which may be slow or on the network.
#[cfg(unix)]
#[test]
fn measuring_leaves_the_roms_folder_alone() {
    let mut env = Env::new();
    env.manager.add(roms(&[1, 2]));
    env.manager.pause();
    env.put_partial(2, 10);
    let root = std::fs::File::open(env.dir.path().join("roms")).unwrap();
    root.set_modified(std::time::SystemTime::UNIX_EPOCH).unwrap();
    env.start();
    env.until_state("measured", |s| s.partials.contains_key(&2));
    assert_eq!(
        root.metadata().unwrap().modified().unwrap(),
        std::time::SystemTime::UNIX_EPOCH
    );
}

#[test]
fn a_move_to_the_card_drops_the_other_address_problem_of_a_paused_queue_too() {
    for paused in [false, true] {
        let mut env = Env::new();
        let other = Server::start();
        env.manager.add(roms(&[1]));
        env.set_address(&other.url);
        env.manager.add(roms(&[2]));
        env.start();
        env.until_state("other server", stopped_by(Problem::OtherServer));
        if paused {
            env.manager.pause();
        }
        env.manager.move_to_top(game(2));
        let halt = env.manager.state().halt.clone();
        if paused {
            assert_eq!(halt, Halt::Paused);
            env.manager.resume();
        }
        // Game 2 runs, then the queue reaches the game of the other address again.
        env.until_state("other again", |s| {
            finished(s) == [2] && s.halt == Halt::Problem(Problem::OtherServer)
        });
        assert_eq!(other.requested(), [2]);
        assert!(env.server.requested().is_empty());
    }
}

#[test]
fn two_games_with_one_file_show_its_progress_once() {
    let mut env = Env::new();
    let mut twin = rom(2);
    twin.fs_name = "G1.gb".into();
    env.manager.add(vec![rom(1), twin, rom(3)]);
    env.manager.pause();
    env.put_partial(1, 10);
    env.start();
    let state = env.until_state("measured", |s| !s.partials.is_empty());
    assert_eq!(state.partials.keys().copied().collect::<Vec<_>>(), [1]);
    assert_eq!(state.remaining.bytes, 3 * BODY as u64 - 10);
    env.manager.move_before(game(2), Some(game(1)));
    assert_eq!(env.manager.state().partials.keys().copied().collect::<Vec<_>>(), [2]);
}

#[test]
fn a_save_keeps_the_measured_amounts_of_the_same_folders() {
    let mut env = Env::new();
    env.manager.add(roms(&[1, 2]));
    env.manager.pause();
    env.put_partial(2, 10);
    env.start();
    env.until_state("measured", |s| s.partials.contains_key(&2));
    env.put_partial(2, 20);
    env.manager.settings_changed();
    assert!(env.manager.state().partials.contains_key(&2), "not lost meanwhile");
    env.until_state("measured again", |s| s.partials.get(&2).is_some_and(|p| p.0 == 20));
    std::fs::remove_file(env.part(2)).unwrap();
    env.manager.settings_changed();
    env.until_state("gone", |s| s.partials.is_empty());
}

#[test]
fn a_game_that_cannot_be_continued_shows_no_progress() {
    // A bundle of several files, and a file the server gives no version of.
    for bundle in [true, false] {
        let mut env = Env::new();
        env.server.set(|b| {
            b.no_etag = !bundle;
            b.stall.insert(1);
        });
        let mut first = rom(1);
        first.has_multiple_files = bundle;
        env.manager.add(vec![first, rom(2)]);
        env.start();
        env.until_stalled();
        assert!(!env.manager.state().current.as_ref().unwrap().resumes);
        env.server.set(|b| b.hold.insert(2));
        env.manager.move_to_top(game(2));
        env.server.release(1);
        env.until_requested(2);
        assert!(env.manager.state().partials.is_empty(), "bundle: {bundle}");
        env.server.release(2);
    }
}

#[test]
fn resume_after_a_pause_on_its_way_and_a_move_to_top_starts_the_chosen_game() {
    let env = three_with_the_first_stalled();
    env.server.set(|b| b.hold.insert(3));
    env.manager.pause();
    env.manager.move_to_top(game(3));
    env.manager.resume();
    env.server.release(1);
    env.until_requested(3);
    let state = env.manager.state();
    assert_eq!((current(&state), state.halt.clone()), (Some(3), Halt::None));
    env.server.release(3);
}
