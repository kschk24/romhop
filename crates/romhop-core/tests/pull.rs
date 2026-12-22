use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use romhop_core::config::default_settings;
use romhop_core::mapping_cache::RomEntry;
use romhop_core::pull::{PullItem, PullKind, PullOptions, pull_games, resolve_target};
use romhop_core::romm_client::RommClient;
use tiny_http::{Response, Server};

fn item(kind: PullKind, name: &str, emulator: Option<&str>) -> PullItem {
    PullItem {
        kind,
        rom_id: 1,
        file_name: name.into(),
        emulator: emulator.map(Into::into),
        remote_updated: None,
        data: vec![],
    }
}

#[test]
fn resolve_target_layout_rules() {
    let tmp = tempfile::tempdir().unwrap();
    let saves = tmp.path().join("saves");
    let states = tmp.path().join("states");
    // flat by default; sort flag per kind; empty emulator stays flat
    let save = item(PullKind::Save, "Sonic.srm", Some("genesis"));
    assert_eq!(
        resolve_target(&save, &saves, &states, false, true),
        saves.join("Sonic.srm")
    );
    assert_eq!(
        resolve_target(&save, &saves, &states, true, false),
        saves.join("genesis/Sonic.srm")
    );
    let state = item(PullKind::State, "Sonic.state1", Some("genesis"));
    assert_eq!(
        resolve_target(&state, &saves, &states, true, false),
        states.join("Sonic.state1")
    );
    assert_eq!(
        resolve_target(&state, &saves, &states, false, true),
        states.join("genesis/Sonic.state1")
    );
    let no_core = item(PullKind::Save, "Sonic.srm", Some(""));
    assert_eq!(
        resolve_target(&no_core, &saves, &states, true, true),
        saves.join("Sonic.srm")
    );
    // existing file anywhere under the dir wins, glob metachars literal
    std::fs::create_dir_all(saves.join("old/deep")).unwrap();
    std::fs::write(saves.join("old/deep/Game [!].srm"), b"x").unwrap();
    std::fs::write(saves.join("old/deep/Game b.srm"), b"x").unwrap();
    let existing = item(PullKind::Save, "Game [!].srm", Some("genesis"));
    assert_eq!(
        resolve_target(&existing, &saves, &states, true, true),
        saves.join("old/deep/Game [!].srm")
    );
    let other = item(PullKind::Save, "Game [b].srm", None);
    assert_eq!(
        resolve_target(&other, &saves, &states, false, false),
        saves.join("Game [b].srm")
    );
}

/// Fake RomM: saves list for rom 1 has a save, a legacy `.state1` and an orphan; states list has one state.
fn fake_romm() -> String {
    let server = Arc::new(Server::http("127.0.0.1:0").unwrap());
    let url = format!("http://{}", server.server_addr().to_ip().unwrap());
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let path = req.url().to_string();
            let json = |body: &str| {
                Response::from_string(body.to_string())
                    .with_header(tiny_http::Header::from_bytes("Content-Type", "application/json").unwrap())
            };
            let resp = match path.as_str() {
                p if p.starts_with("/api/saves?") => json(
                    r#"[
                    {"id":1,"file_name":"Sonic.srm","emulator":"genesis","updated_at":"2026-06-01T10:00:00"},
                    {"id":2,"file_name":"Sonic.state1","emulator":"genesis","updated_at":null},
                    {"id":3,"file_name":"Gone.srm","emulator":null,"updated_at":null}]"#,
                )
                .boxed(),
                p if p.starts_with("/api/states?") => json(
                    r#"[
                    {"id":4,"file_name":"Sonic.state2","emulator":"genesis","updated_at":null}]"#,
                )
                .boxed(),
                "/api/saves/1/content" => Response::from_data(b"REMOTE".to_vec()).boxed(),
                "/api/saves/2/content" => Response::from_data(b"LEGACY".to_vec()).boxed(),
                "/api/states/4/content" => Response::from_data(b"STATE".to_vec()).boxed(),
                _ => Response::from_string("nope").with_status_code(404).boxed(),
            };
            let _ = req.respond(resp);
        }
    });
    url
}

fn entry() -> RomEntry {
    RomEntry {
        rom_id: 1,
        system: "genesis".into(),
        game_name: "Sonic".into(),
        candidate_basenames: BTreeSet::from(["Sonic".to_string()]),
    }
}

fn settings(tmp: &std::path::Path) -> romhop_core::config::Settings {
    let mut s = default_settings();
    s.saves_dir = tmp.join("saves");
    s.states_dir = tmp.join("states");
    s.sort_saves_by_core = false;
    s.sort_states_by_core = false;
    s
}

#[test]
fn pull_games_writes_routes_and_counts_orphans() {
    let tmp = tempfile::tempdir().unwrap();
    let client = RommClient::new(&fake_romm(), "tok");
    let s = settings(tmp.path());
    let written = RefCell::new(Vec::<PathBuf>::new());
    let mut opts = PullOptions {
        on_written: Some(Box::new(|p| written.borrow_mut().push(p.to_path_buf()))),
        ..Default::default()
    };
    let sum = pull_games(&client, &[entry()], &s, &mut opts).unwrap();
    assert_eq!(
        (sum.written, sum.missing, sum.skipped, sum.kept, sum.failed),
        (3, 1, 0, 0, 0)
    );
    assert_eq!(std::fs::read(s.saves_dir.join("Sonic.srm")).unwrap(), b"REMOTE");
    // `.state*` from /api/saves lands in states_dir
    assert_eq!(std::fs::read(s.states_dir.join("Sonic.state1")).unwrap(), b"LEGACY");
    assert_eq!(std::fs::read(s.states_dir.join("Sonic.state2")).unwrap(), b"STATE");
    assert_eq!(written.borrow().len(), 3);
    // second run: identical -> skipped
    let sum = pull_games(&client, &[entry()], &s, &mut PullOptions::default()).unwrap();
    assert_eq!((sum.written, sum.skipped, sum.missing), (0, 3, 1));
}

#[test]
fn pull_games_conflicts_and_write_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let client = RommClient::new(&fake_romm(), "tok");
    let s = settings(tmp.path());
    std::fs::create_dir_all(&s.saves_dir).unwrap();
    let local = s.saves_dir.join("Sonic.srm");
    std::fs::write(&local, b"LOCAL").unwrap();
    // no callback -> keep local
    let sum = pull_games(&client, &[entry()], &s, &mut PullOptions::default()).unwrap();
    assert_eq!(sum.kept, 1);
    assert_eq!(std::fs::read(&local).unwrap(), b"LOCAL");
    // callback says keep, and sees the item
    let seen = RefCell::new(Vec::new());
    let mut opts = PullOptions {
        on_conflict: Some(Box::new(|i, p, _| {
            seen.borrow_mut().push((i.file_name.clone(), p.to_path_buf()));
            false
        })),
        ..Default::default()
    };
    assert_eq!(pull_games(&client, &[entry()], &s, &mut opts).unwrap().kept, 1);
    assert_eq!(seen.borrow()[0].0, "Sonic.srm");
    // callback true -> remote taken
    let mut opts = PullOptions {
        on_conflict: Some(Box::new(|_, _, _| true)),
        ..Default::default()
    };
    assert_eq!(pull_games(&client, &[entry()], &s, &mut opts).unwrap().written, 1);
    assert_eq!(std::fs::read(&local).unwrap(), b"REMOTE");
    // take_remote overrides without callback
    std::fs::write(&local, b"LOCAL").unwrap();
    let mut opts = PullOptions {
        take_remote: true,
        ..Default::default()
    };
    assert_eq!(pull_games(&client, &[entry()], &s, &mut opts).unwrap().written, 1);
    // write failure -> failed + on_error, run continues
    let tmp2 = tempfile::tempdir().unwrap();
    let mut s2 = settings(tmp2.path());
    std::fs::write(tmp2.path().join("blocker"), b"").unwrap();
    s2.saves_dir = tmp2.path().join("blocker"); // a file, not a dir
    let errs = RefCell::new(0);
    let mut opts = PullOptions {
        on_error: Some(Box::new(|_, _| *errs.borrow_mut() += 1)),
        ..Default::default()
    };
    let sum = pull_games(&client, &[entry()], &s2, &mut opts).unwrap();
    assert_eq!((sum.failed, sum.written, sum.missing), (1, 2, 1));
    assert_eq!(*errs.borrow(), 1);
}

/// Saves list mixing unsafe file names / emulators with one good row; every content request succeeds.
fn hostile_romm() -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.server_addr().to_ip().unwrap());
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let path = req.url().to_string();
            let body = match path.as_str() {
                p if p.starts_with("/api/saves?") => {
                    r#"[
                    {"id":1,"file_name":"../escape.srm","emulator":null,"updated_at":null},
                    {"id":2,"file_name":"..","emulator":null,"updated_at":null},
                    {"id":3,"file_name":"a.srm","emulator":"..","updated_at":null},
                    {"id":4,"file_name":"b.srm","emulator":"/abs","updated_at":null},
                    {"id":5,"file_name":"good.srm","emulator":"","updated_at":null}]"#
                }
                p if p.starts_with("/api/states?") => "[]",
                _ => "DATA",
            };
            let _ = req.respond(Response::from_string(body));
        }
    });
    url
}

#[test]
fn pull_games_skips_unsafe_server_names() {
    let tmp = tempfile::tempdir().unwrap();
    let client = RommClient::new(&hostile_romm(), "tok");
    let mut s = settings(tmp.path());
    s.sort_saves_by_core = true;
    let reported = RefCell::new(Vec::<PathBuf>::new());
    let mut opts = PullOptions {
        on_error: Some(Box::new(|p, _| reported.borrow_mut().push(p.to_path_buf()))),
        ..Default::default()
    };
    let sum = pull_games(&client, &[entry()], &s, &mut opts).unwrap();
    assert_eq!((sum.failed, sum.written), (4, 1));
    assert_eq!(reported.borrow().len(), 4);
    assert!(s.saves_dir.join("good.srm").exists());
    let top: Vec<_> = std::fs::read_dir(tmp.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(top, ["saves"]);
}
