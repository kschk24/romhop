//! Real (core-backed) services against a local tiny_http RomM. Temp dirs only; the token store is in memory.
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use romhop_core::{CancelToken, Rom};
use romhop_ui_model::real::{MemoryTokens, RealPaths, TokenStore, services_with};
use romhop_ui_model::{
    ActivityKind, AppEvent, AppServices, DownloadsState, EventReceiver, Halt, LoginMissing, Problem, RomsRootIssue,
    channel,
};

const ROM_BYTES: &[u8] = b"GBROMDATA";

fn item(id: i64) -> String {
    format!(
        r#"{{"id":{id},"name":"Game {id}","platform_slug":"gb","platform_name":"Game Boy","fs_name":"Game {id}.gb","fs_name_no_ext":"Game {id}","files":[{{"file_name":"Game {id}.gb"}}],"has_multiple_files":false,"url_cover":"/cover/{id}"}}"#
    )
}

/// 150 roms (two pages). Token "good" is accepted, anything else gets 401.
fn fake_romm() -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    thread::spawn(move || {
        for req in server.incoming_requests() {
            let url = req.url().to_string();
            let authed = req
                .headers()
                .iter()
                .any(|h| h.field.equiv("Authorization") && h.value.as_str() == "Bearer good");
            if !authed {
                let _ = req.respond(tiny_http::Response::empty(401));
            } else if url.starts_with("/api/roms/1/content/") {
                let _ = req.respond(tiny_http::Response::from_data(ROM_BYTES.to_vec()));
            } else if url.starts_with("/api/roms/2/content/") {
                let _ = req.respond(tiny_http::Response::empty(404));
            } else if url.starts_with("/api/roms/1") && !url.contains('?') {
                let body = r#"{"summary":"Sum","first_release_date_string":"1989-07-31","genres":[{"name":"Puzzle"},"Casual"],"fs_size_bytes":9}"#;
                let _ = req.respond(tiny_http::Response::from_string(body));
            } else if url.starts_with("/api/roms") {
                let offset: usize = url
                    .split("offset=")
                    .nth(1)
                    .and_then(|s| s.split('&').next())
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                let items: Vec<String> = (offset..150.min(offset + 100)).map(|i| item(i as i64 + 1)).collect();
                let body = format!(r#"{{"items":[{}],"total":150}}"#, items.join(","));
                let _ = req.respond(tiny_http::Response::from_string(body));
            } else if url.starts_with("/api/platforms") {
                let _ = req.respond(tiny_http::Response::from_string("[]"));
            } else if url.starts_with("/cover/") {
                let _ = req.respond(tiny_http::Response::from_data(b"IMG".to_vec()));
            } else {
                let _ = req.respond(tiny_http::Response::empty(404));
            }
        }
    });
    base
}

struct Env {
    dir: tempfile::TempDir,
    paths: RealPaths,
    svc: AppServices,
}

fn env(token: Option<&str>) -> Env {
    let dir = tempfile::tempdir().unwrap();
    let paths = RealPaths {
        settings_path: dir.path().join("config/settings.ini"),
        mapping_cache_path: dir.path().join("data/mapping_cache.json"),
        platform_names_path: dir.path().join("data/platform_names.json"),
        cache_dir: dir.path().join("cache"),
        log_dir: Default::default(),
    };
    let svc = services_with(paths.clone(), Arc::new(MemoryTokens::new(token)));
    Env { dir, paths, svc }
}

fn configure(e: &Env, url: &str) {
    let mut s = e.svc.settings.load();
    s.romm_url = url.into();
    s.roms_root = e.dir.path().join("roms");
    s.saves_dir = e.dir.path().join("saves");
    s.states_dir = e.dir.path().join("states");
    std::fs::create_dir_all(&s.roms_root).unwrap();
    e.svc.settings.save(&s).unwrap();
}

#[test]
fn settings_roundtrip_keeps_token_out_of_the_ini() {
    let e = env(None);
    assert!(!e.svc.settings.has_token());
    configure(&e, "http://romm.example");
    let loaded_for_token = e.svc.settings.load();
    e.svc
        .settings
        .save_connection(&loaded_for_token, Some("secret-token"))
        .unwrap();
    assert!(e.svc.settings.has_token());
    let loaded = e.svc.settings.load();
    assert_eq!(loaded.romm_url, "http://romm.example");
    let ini = std::fs::read_to_string(&e.paths.settings_path).unwrap();
    assert!(ini.contains("http://romm.example"));
    assert!(!ini.contains("secret-token"));
}

/// A keyring that refuses every write.
struct BrokenTokens;

impl TokenStore for BrokenTokens {
    fn get(&self) -> Option<String> {
        None
    }
    fn set(&self, _token: &str) -> Result<(), romhop_core::Error> {
        Err(romhop_core::Error::TokenNotStored("locked".into()))
    }
}

#[test]
fn a_token_the_keyring_refuses_lasts_for_the_session_and_warns() {
    let base = fake_romm();
    let e = env(None);
    configure(&e, "http://old.example");
    let svc = services_with(e.paths.clone(), Arc::new(BrokenTokens));
    let mut s = svc.settings.load();
    s.romm_url = base.clone();
    let warning = svc
        .settings
        .save_connection(&s, Some("good"))
        .unwrap()
        .expect("a warning");
    assert!(warning.contains("locked"), "{warning}");
    assert_eq!(svc.settings.load().romm_url, base);
    assert!(svc.settings.has_token());
    // Empty token = the one of this session.
    svc.settings.test_connection(&base, "").unwrap();
    // Blank token: nothing to store, so nothing to warn about.
    assert_eq!(svc.settings.save_connection(&s, None).unwrap(), None);
}

#[test]
fn test_connection_ok_401_and_refused() {
    let base = fake_romm();
    let e = env(Some("good"));
    e.svc.settings.test_connection(&base, "good").unwrap();
    // Empty token = stored one.
    e.svc.settings.test_connection(&base, "").unwrap();
    let err = e.svc.settings.test_connection(&base, "bad").unwrap_err();
    assert!(err.0.contains("rejected the token"), "{err}");
    // Closed port: nothing listens there.
    let closed = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", l.local_addr().unwrap())
    };
    let err = e.svc.settings.test_connection(&closed, "good").unwrap_err();
    assert!(err.0.contains("Could not reach 127.0.0.1"), "{err}");
}

#[test]
fn library_lists_all_pages_and_caches_covers_and_names() {
    let base = fake_romm();
    let e = env(Some("good"));
    configure(&e, &base);
    let roms = e.svc.library.list_roms().unwrap();
    assert_eq!(roms.len(), 150);
    assert_eq!(e.svc.library.platform_name("gb"), "Game Boy");
    assert_eq!(e.svc.library.platform_name("zzz"), "zzz");

    let rom = &roms[0];
    assert_eq!(e.svc.library.cover_bytes(rom).unwrap().unwrap(), b"IMG");
    assert!(e.paths.cache_dir.join("covers/1.img").exists());
    let no_cover = Rom {
        url_cover: None,
        ..rom.clone()
    };
    assert_eq!(e.svc.library.cover_bytes(&no_cover).unwrap(), None);

    let d = e.svc.library.rom_detail(rom).unwrap();
    assert_eq!(d.summary.as_deref(), Some("Sum"));
    assert_eq!(d.release_year, Some(1989));
    assert_eq!(d.genres, ["Puzzle", "Casual"]);
    assert_eq!(d.size_bytes, Some(9));
    assert_eq!(d.romm_url, format!("{base}/rom/1"));
    assert_eq!(d.local_dir, None);
}

#[test]
fn library_without_token_says_so() {
    let e = env(None);
    configure(&e, "http://127.0.0.1:1");
    let err = e.svc.library.list_roms().unwrap_err();
    assert!(err.0.contains("No API token"), "{err}");
}

/// The download queue's thread, as the shell starts it, and every event it sent.
struct Running {
    quit: CancelToken,
    thread: Option<thread::JoinHandle<()>>,
    rx: EventReceiver,
    events: Vec<AppEvent>,
}

impl Running {
    fn start(svc: &AppServices) -> Self {
        let quit = CancelToken::new();
        let (sink, rx) = channel();
        let (downloads, cancel) = (svc.downloads.clone(), quit.clone());
        let thread = Some(thread::spawn(move || downloads.run(&sink, &cancel)));
        Self {
            quit,
            thread,
            rx,
            events: Vec::new(),
        }
    }

    fn until(&mut self, what: &str, done: impl Fn(&[AppEvent]) -> bool) {
        let started = Instant::now();
        loop {
            self.events.extend(self.rx.drain());
            if done(&self.events) {
                return;
            }
            assert!(started.elapsed() < Duration::from_secs(20), "{what}: {:?}", self.events);
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// The last queue state sent.
    fn until_state(&mut self, what: &str, done: impl Fn(&DownloadsState) -> bool) {
        self.until(what, |events| last_state(events).is_some_and(|s| done(&s)));
    }

    fn lines(&self) -> Vec<(ActivityKind, &str)> {
        self.events
            .iter()
            .filter_map(|e| match e {
                AppEvent::Activity(a) => Some((a.kind, a.message.as_str())),
                _ => None,
            })
            .collect()
    }

    fn local(&self) -> Vec<i64> {
        self.events
            .iter()
            .filter_map(|e| match e {
                AppEvent::GameLocal { rom_id } => Some(*rom_id),
                _ => None,
            })
            .collect()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.quit.cancel();
        if let Some(thread) = self.thread.take()
            && !thread::panicking()
        {
            thread.join().unwrap();
        }
    }
}

fn last_state(events: &[AppEvent]) -> Option<Arc<DownloadsState>> {
    events.iter().rev().find_map(|e| match e {
        AppEvent::Downloads(s) => Some(s.clone()),
        _ => None,
    })
}

fn idle(state: &DownloadsState) -> bool {
    state.current.is_none() && state.waiting.is_empty()
}

#[test]
fn a_download_writes_the_file_and_marks_the_game_downloaded() {
    let base = fake_romm();
    let e = env(Some("good"));
    configure(&e, &base);
    let roms = e.svc.library.list_roms().unwrap();
    let mut run = Running::start(&e.svc);
    e.svc.downloads.add(vec![roms[0].clone()]);
    run.until_state("done", |s| idle(s) && s.run.downloaded == 1);

    assert_eq!(run.local(), [1]);
    assert_eq!(run.lines(), [(ActivityKind::DownloadDone, "Downloaded Game 1")]);
    assert_eq!(
        std::fs::read(e.dir.path().join("roms/gb/Game 1.gb")).unwrap(),
        ROM_BYTES
    );
    assert!(e.svc.library.downloaded_ids(&roms).contains(&1));
    assert!(e.dir.path().join("data/download_queue.json").exists());
}

#[test]
fn an_already_local_game_is_mapped_and_a_failed_one_says_why() {
    let base = fake_romm();
    let e = env(Some("good"));
    configure(&e, &base);
    let roms = e.svc.library.list_roms().unwrap();
    // Game 1 is already in the ES-DE layout with different content than the server would send.
    let local = e.dir.path().join("roms/gb/Game 1.gb");
    std::fs::create_dir_all(local.parent().unwrap()).unwrap();
    std::fs::write(&local, b"MY OWN COPY").unwrap();

    let mut run = Running::start(&e.svc);
    // Game 2 has no content on this server.
    e.svc.downloads.add(vec![roms[0].clone(), roms[1].clone()]);
    run.until_state("done", |s| idle(s) && s.run.failed == 1);

    assert_eq!(run.local(), [1]);
    assert_eq!(
        run.lines(),
        [
            (
                ActivityKind::DownloadDone,
                "Already local: Game 1 \u{2014} mapped for save sync"
            ),
            (
                ActivityKind::Error,
                "Download of Game 2 failed: RomM has no downloadable files for 'Game 2' (id 2). It looks \
                 unscanned/missing on the server - try a rescan in RomM."
            ),
        ]
    );
    assert_eq!(
        std::fs::read(&local).unwrap(),
        b"MY OWN COPY",
        "must not be overwritten"
    );
    assert!(e.svc.library.downloaded_ids(&roms).contains(&1), "mapped for save sync");
}

#[test]
fn a_problem_stops_the_queue_and_keeps_the_games() {
    let base = fake_romm();
    let e = env(Some("good"));
    let mut s = e.svc.settings.load();
    s.romm_url = base;
    e.svc.settings.save(&s).unwrap();
    let mut run = Running::start(&e.svc);
    e.svc.downloads.add(vec![Rom {
        id: 1,
        name: "G".into(),
        platform_slug: "gb".into(),
        fs_name: "G.gb".into(),
        ..Rom::default()
    }]);
    let stopped = Halt::Problem(Problem::RomsRoot(RomsRootIssue::NotSet));
    run.until_state("stopped", |s| s.halt == stopped);
    assert_eq!(e.svc.downloads.state().waiting.len(), 1);
    assert!(run.local().is_empty() && run.lines().is_empty());
}

#[test]
fn a_missing_token_stops_the_queue_too() {
    let e = env(None);
    configure(&e, "http://127.0.0.1:1");
    let mut run = Running::start(&e.svc);
    e.svc.downloads.add(vec![Rom {
        id: 1,
        name: "G".into(),
        platform_slug: "gb".into(),
        fs_name: "G.gb".into(),
        ..Rom::default()
    }]);
    let stopped = Halt::Problem(Problem::LoginMissing(LoginMissing::Token));
    run.until_state("stopped", |s| s.halt == stopped);
}

#[test]
fn a_quit_queue_is_restored_and_runs_up_to_the_update_row() {
    let base = fake_romm();
    let e = env(Some("good"));
    configure(&e, &base);
    let roms = e.svc.library.list_roms().unwrap();
    e.svc.downloads.add(vec![roms[0].clone()]);
    e.svc.downloads.add_update(Some("1.3.0".into()));

    // The same files behind new services, as after quitting the app.
    let again = services_with(e.paths.clone(), Arc::new(MemoryTokens::new(Some("good"))));
    let mut run = Running::start(&again);
    run.until("update reached", |events| {
        events.iter().any(|ev| matches!(ev, AppEvent::UpdateReached))
    });
    assert!(
        run.events
            .iter()
            .any(|ev| matches!(ev, AppEvent::DownloadsRestored { count: 1 }))
    );
    assert_eq!(run.local(), [1]);
    run.until_state("installing", |s| s.halt == Halt::InstallingUpdate);
}

#[test]
fn scan_summarises_matches_and_unmatched() {
    let base = fake_romm();
    let e = env(Some("good"));
    configure(&e, &base);
    let root = e.svc.settings.load().roms_root;
    std::fs::create_dir_all(root.join("gb")).unwrap();
    std::fs::write(root.join("gb/Game 1.gb"), b"x").unwrap();
    std::fs::write(root.join("gb/Homebrew.gb"), b"x").unwrap();
    let s = e.svc.scan.scan().unwrap();
    assert_eq!(s.matched, 1);
    assert_eq!(s.unmatched.len(), 1);
    assert_eq!(s.unmatched[0].game_name, "Homebrew.gb");
    assert!(e.paths.mapping_cache_path.exists());
}

#[test]
fn upload_candidates_lists_unmatched_games() {
    let base = fake_romm();
    let e = env(Some("good"));
    configure(&e, &base);
    let root = e.svc.settings.load().roms_root;
    std::fs::create_dir_all(root.join("gb")).unwrap();
    std::fs::write(root.join("gb/Homebrew.gb"), b"x").unwrap();
    // Own thread + timeout: a deadlock MUST fail the test, not hang the suite.
    let (tx, done) = std::sync::mpsc::channel();
    let svc = e.svc.clone();
    thread::spawn(move || tx.send(svc.upload.candidates()));
    let found = done
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("candidates() did not return")
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].game_name, "Homebrew.gb");
    assert_eq!(found[0].platform_slug, "gb");
    assert_eq!(found[0].platform_name, "Game Boy");
}

#[test]
fn a_development_build_never_updates() {
    let e = env(None);
    assert_eq!(e.svc.update.check(true).unwrap(), None);
    assert!(e.svc.update.restart().is_err());
}

#[test]
fn upload_without_interrupted_session_is_clean() {
    let e = env(None);
    assert_eq!(e.svc.upload.interrupted_session(), None);
    std::fs::create_dir_all(e.paths.mapping_cache_path.parent().unwrap()).unwrap();
    std::fs::write(
        e.paths.mapping_cache_path.with_file_name("upload_session.json"),
        r#"{"in_progress":true,"active_uploads":[]}"#,
    )
    .unwrap();
    assert!(e.svc.upload.interrupted_session().unwrap().contains("interrupted"));
    assert_eq!(e.svc.upload.interrupted_session(), None);
}

#[test]
fn sync_without_dirs_stops_with_error_and_runs_until_cancel_with_dirs() {
    use romhop_ui_model::{SyncEvent, SyncState};
    let base = fake_romm();
    let e = env(Some("good"));
    configure(&e, &base);
    let (sink, rx) = channel();
    e.svc.sync.run(&sink, &CancelToken::new());
    assert!(
        rx.drain()
            .iter()
            .any(|ev| matches!(ev, AppEvent::Sync(SyncEvent::Stopped { error: Some(_) })))
    );

    let s = e.svc.settings.load();
    std::fs::create_dir_all(&s.saves_dir).unwrap();
    let cancel = CancelToken::new();
    let svc = e.svc.clone();
    let (sink, rx) = channel();
    let c2 = cancel.clone();
    let h = thread::spawn(move || svc.sync.run(&sink, &c2));
    thread::sleep(Duration::from_millis(500));
    cancel.cancel();
    h.join().unwrap();
    let evs = rx.drain();
    assert!(
        evs.iter()
            .any(|ev| matches!(ev, AppEvent::Sync(SyncEvent::State(SyncState::Watching))))
    );
    assert!(matches!(
        evs.last(),
        Some(AppEvent::Sync(SyncEvent::Stopped { error: None }))
    ));
}
