//! A RomM stand-in that answers when told to, and a manager in a temp dir.
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use romhop_core::config::{Settings, default_settings};
use romhop_core::connect::LoginMissing;
use romhop_core::download::fixed_limit;
use romhop_core::download_manager::{DownloadManager, DownloadsState, EntryId, ManagerDeps, ManagerEvent, QueueFile};
use romhop_core::romm_client::RommClient;
use romhop_core::{CancelToken, Rom};

/// Size of every game; several read chunks, so a stop between them is seen.
pub const BODY: usize = 400_000;
/// Where a stalled answer stops.
pub const STALL: usize = 100_000;
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Default)]
pub struct Behaviour {
    /// Every connection is closed without an answer.
    pub down: bool,
    pub ping_status: Option<u16>,
    pub status: HashMap<i64, u16>,
    /// Content requests that wait before the answer.
    pub hold: HashSet<i64>,
    /// Content answers that stop after `STALL` bytes.
    pub stall: HashSet<i64>,
    /// Content answers without a Content-Length: the closing connection ends them.
    pub no_length: HashSet<i64>,
    /// Content answers carry no ETag, so nothing can be continued.
    pub no_etag: bool,
    /// Pings wait before the answer.
    pub hold_pings: bool,
    /// Stalled answers that then end without the rest.
    pub cut: HashSet<i64>,
    /// What `/api/roms` lists.
    pub list: Vec<Rom>,
    /// Listings wait before the answer, which holds what was listed when they were asked.
    pub hold_lists: bool,
    pub pings: usize,
    /// How often the manager has read its clock, and what that was at the last ping, before its answer.
    pub clock_reads: Arc<AtomicUsize>,
    pub reads_at_ping: usize,
    pub lists: usize,
    /// (rom id, Range header) of each content request.
    pub requests: Vec<(i64, Option<String>)>,
}

impl Behaviour {
    fn pinged(&mut self) {
        self.pings += 1;
        self.reads_at_ping = self.clock_reads.load(Ordering::SeqCst);
    }
}

#[derive(Clone)]
pub struct Server {
    pub url: String,
    behaviour: Arc<(Mutex<Behaviour>, Condvar)>,
}

impl Server {
    pub fn start() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Server {
            url: format!("http://{}", listener.local_addr().unwrap()),
            behaviour: Arc::default(),
        };
        let accepting = server.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let one = accepting.clone();
                std::thread::spawn(move || one.answer(stream));
            }
        });
        server
    }

    pub fn set<T>(&self, change: impl FnOnce(&mut Behaviour) -> T) -> T {
        let out = change(&mut self.behaviour.0.lock().unwrap());
        self.behaviour.1.notify_all();
        out
    }

    pub fn release(&self, id: i64) {
        self.set(|b| {
            b.hold.remove(&id);
            b.stall.remove(&id);
        });
    }

    pub fn requested(&self) -> Vec<i64> {
        self.set(|b| b.requests.iter().map(|r| r.0).collect())
    }

    fn wait_while(&self, waiting: impl Fn(&Behaviour) -> bool) {
        let mut b = self.behaviour.0.lock().unwrap();
        while waiting(&b) {
            b = self.behaviour.1.wait(b).unwrap();
        }
    }

    fn answer(&self, mut stream: TcpStream) {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut head = Vec::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            if line == "\r\n" {
                break;
            }
            head.push(line.trim_end().to_owned());
        }
        let path = head[0].split(' ').nth(1).unwrap().to_owned();
        let header = |name: &str| {
            head.iter().find_map(|l| {
                let (key, value) = l.split_once(": ")?;
                key.eq_ignore_ascii_case(name).then(|| value.to_owned())
            })
        };
        if self.set(|b| b.down) {
            if path.starts_with("/api/roms?limit=1&") {
                self.set(Behaviour::pinged);
            }
            return;
        }
        let content = path
            .strip_prefix("/api/roms/")
            .and_then(|r| r.split('/').next())
            .and_then(|n| n.parse::<i64>().ok());
        let Some(id) = content else {
            let (status, body) = if path.starts_with("/api/roms?limit=1&") {
                self.set(Behaviour::pinged);
                self.wait_while(|b| b.hold_pings);
                let status = self.set(|b| b.ping_status.unwrap_or(200));
                (status, b"{}".to_vec())
            } else {
                let list = self.set(|b| {
                    b.lists += 1;
                    b.list.clone()
                });
                self.wait_while(|b| b.hold_lists);
                let total = list.len();
                (
                    200,
                    serde_json::to_vec(&serde_json::json!({"items": list, "total": total})).unwrap(),
                )
            };
            send_head(&mut stream, status, Some(body.len()), "");
            let _ = stream.write_all(&body);
            return;
        };
        let range = header("Range");
        self.set(|b| b.requests.push((id, range.clone())));
        self.wait_while(|b| b.hold.contains(&id));
        if self.set(|b| b.down) {
            return;
        }
        if let Some(status) = self.set(|b| b.status.get(&id).copied()) {
            send_head(&mut stream, status, Some(0), "");
            return;
        }
        let body = vec![id as u8; BODY];
        let from = range
            .and_then(|r| r.strip_prefix("bytes=")?.strip_suffix('-')?.parse::<usize>().ok())
            .unwrap_or(0);
        let (status, extra) = if from > 0 {
            (206, format!("Content-Range: bytes {from}-{}/{BODY}\r\n", BODY - 1))
        } else {
            (200, String::new())
        };
        let length = (!self.set(|b| b.no_length.contains(&id))).then_some(BODY - from);
        let etag = if self.set(|b| b.no_etag) { "" } else { "ETag: \"e\"\r\n" };
        send_head(&mut stream, status, length, &format!("{etag}{extra}"));
        let rest = &body[from..];
        let first = rest.len().min(STALL);
        let _ = stream.write_all(&rest[..first]);
        let _ = stream.flush();
        self.wait_while(|b| b.stall.contains(&id));
        if self.set(|b| b.cut.contains(&id)) {
            return;
        }
        let _ = stream.write_all(&rest[first..]);
    }
}

fn send_head(stream: &mut TcpStream, status: u16, len: Option<usize>, extra: &str) {
    let length = len.map(|len| format!("Content-Length: {len}\r\n")).unwrap_or_default();
    let _ = write!(
        stream,
        "HTTP/1.1 {status} X\r\n{length}Connection: close\r\n{extra}\r\n"
    );
}

pub fn rom(id: i64) -> Rom {
    Rom {
        id,
        name: format!("G{id}"),
        platform_slug: "gb".into(),
        fs_name: format!("G{id}.gb"),
        fs_name_no_ext: format!("G{id}"),
        fs_size_bytes: Some(BODY as u64),
        ..Default::default()
    }
}

pub fn roms(ids: &[i64]) -> Vec<Rom> {
    ids.iter().map(|id| rom(*id)).collect()
}

pub fn game(id: i64) -> EntryId {
    EntryId::Game(id)
}

pub fn waiting(state: &DownloadsState) -> Vec<EntryId> {
    state.waiting.iter().map(|e| e.id()).collect()
}

pub fn current(state: &DownloadsState) -> Option<i64> {
    state.current.as_ref().map(|c| c.game.rom.id)
}

pub fn finished(state: &DownloadsState) -> Vec<i64> {
    state.finished.iter().map(|f| f.game.rom.id).collect()
}

type Listener = Box<dyn Fn(&DownloadManager, &ManagerEvent) + Send>;

/// How the `connect` dependency behaves.
#[derive(Default)]
pub struct Login {
    pub missing: Option<LoginMissing>,
    /// Calls wait until this is off again.
    pub blocked: bool,
    pub calls: usize,
}

#[derive(Clone, Default)]
pub struct Connect(Arc<(Mutex<Login>, Condvar)>);

impl Connect {
    pub fn set<T>(&self, change: impl FnOnce(&mut Login) -> T) -> T {
        let out = change(&mut self.0.0.lock().unwrap());
        self.0.1.notify_all();
        out
    }

    /// One call: blocks if told to, then says what is missing.
    fn call(&self) -> Option<LoginMissing> {
        let mut login = self.0.0.lock().unwrap();
        login.calls += 1;
        while login.blocked {
            login = self.0.1.wait(login).unwrap();
        }
        login.missing
    }
}

pub struct Env {
    pub dir: tempfile::TempDir,
    pub server: Server,
    pub connect: Connect,
    /// What both `settings` and `connect` read, as in the app.
    pub settings: Arc<Mutex<Settings>>,
    pub clock: Arc<Mutex<Duration>>,
    pub events: Arc<Mutex<Vec<ManagerEvent>>>,
    /// Runs inside the listener.
    pub on_event: Arc<Mutex<Option<Listener>>>,
    pub manager: Arc<DownloadManager>,
    running: Option<(CancelToken, JoinHandle<()>)>,
}

impl Env {
    pub fn new() -> Env {
        Env::with(|_, _| {})
    }

    /// `prepare` sees the folder and the server's address before the manager loads them.
    pub fn with(prepare: impl FnOnce(&std::path::Path, &str)) -> Env {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("roms")).unwrap();
        let server = Server::start();
        prepare(dir.path(), &server.url);
        let mut settings = default_settings();
        settings.roms_root = dir.path().join("roms");
        settings.romm_url = server.url.clone();
        let settings = Arc::new(Mutex::new(settings));
        let clock = Arc::new(Mutex::new(Duration::ZERO));
        let events: Arc<Mutex<Vec<ManagerEvent>>> = Arc::default();
        let on_event: Arc<Mutex<Option<Listener>>> = Arc::default();
        let connect = Connect::default();
        let reads = server.set(|b| b.clock_reads.clone());
        let manager = manager(&dir, &connect, &settings, &clock, &reads, &events, &on_event);
        Env {
            connect,
            dir,
            server,
            settings,
            clock,
            events,
            on_event,
            manager,
            running: None,
        }
    }

    pub fn start(&mut self) {
        let cancel = CancelToken::new();
        let (manager, token) = (self.manager.clone(), cancel.clone());
        self.running = Some((cancel, std::thread::spawn(move || manager.run(&token))));
    }

    /// Ask `run` to return, without waiting for it.
    pub fn quit(&self) {
        if let Some((cancel, _)) = &self.running {
            cancel.cancel();
        }
    }

    pub fn stop(&mut self) {
        self.quit();
        if let Some((_, thread)) = self.running.take() {
            let started = Instant::now();
            while !thread.is_finished() {
                assert!(started.elapsed() < PATIENCE, "run did not return");
                std::thread::sleep(Duration::from_millis(5));
            }
            thread.join().unwrap();
        }
    }

    /// A new manager on the same files, as after a restart of the app.
    pub fn restart(&mut self) {
        self.stop();
        self.events.lock().unwrap().clear();
        self.manager = manager(
            &self.dir,
            &self.connect,
            &self.settings,
            &self.clock,
            &self.server.set(|b| b.clock_reads.clone()),
            &self.events,
            &self.on_event,
        );
    }

    /// The RomM address in the settings, as a user saving it.
    pub fn set_address(&self, url: &str) {
        self.settings.lock().unwrap().romm_url = url.to_owned();
    }

    pub fn advance(&self, secs: u64) {
        *self.clock.lock().unwrap() += Duration::from_secs(secs);
    }

    pub fn until(&self, what: &str, condition: impl Fn(&Env) -> bool) {
        let started = Instant::now();
        while !condition(self) {
            assert!(
                started.elapsed() < PATIENCE,
                "never happened: {what}; state {:#?}; requests {:?}",
                self.manager.state(),
                self.server.requested(),
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn until_state(&self, what: &str, condition: impl Fn(&DownloadsState) -> bool) -> Arc<DownloadsState> {
        self.until(what, |env| condition(&env.manager.state()));
        self.manager.state()
    }

    /// Nothing runs and nothing waits.
    pub fn until_done(&self) -> Arc<DownloadsState> {
        self.until_state("queue done", |s| s.current.is_none() && s.waiting.is_empty())
    }

    pub fn until_requested(&self, id: i64) {
        self.until("content request", |env| env.server.requested().contains(&id));
    }

    /// The running game has bytes and waits for the rest.
    pub fn until_stalled(&self) {
        self.until_state("first bytes", |s| {
            s.current.as_ref().is_some_and(|c| c.done == STALL as u64)
        });
    }

    pub fn queue_path(&self) -> PathBuf {
        self.dir.path().join("download_queue.json")
    }

    pub fn saved(&self) -> QueueFile {
        QueueFile::load(&self.queue_path(), &self.server.url, None)
    }

    pub fn saved_ids(&self) -> Vec<EntryId> {
        self.saved().entries.iter().map(|e| e.id()).collect()
    }

    pub fn part(&self, id: i64) -> PathBuf {
        self.dir.path().join(format!("roms/gb/G{id}.gb.part"))
    }

    pub fn file(&self, id: i64) -> PathBuf {
        self.dir.path().join(format!("roms/gb/G{id}.gb"))
    }

    pub fn put_partial(&self, id: i64, bytes: usize) {
        std::fs::create_dir_all(self.dir.path().join("roms/gb")).unwrap();
        std::fs::write(self.part(id), vec![id as u8; bytes]).unwrap();
        let mut sidecar = self.part(id).into_os_string();
        sidecar.push(".json");
        std::fs::write(sidecar, format!(r#"{{"size":{BODY},"validator":"\"e\""}}"#)).unwrap();
    }

    pub fn changes(&self) -> usize {
        let events = self.events.lock().unwrap();
        events.iter().filter(|e| matches!(e, ManagerEvent::Changed(_))).count()
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        self.connect.set(|l| l.blocked = false);
        self.server.set(|b| {
            b.hold.clear();
            b.stall.clear();
            b.hold_pings = false;
            b.hold_lists = false;
        });
        self.quit();
        if let Some((_, thread)) = self.running.take()
            && !std::thread::panicking()
        {
            thread.join().unwrap();
        }
    }
}

fn manager(
    dir: &tempfile::TempDir,
    connect: &Connect,
    settings: &Arc<Mutex<Settings>>,
    clock: &Arc<Mutex<Duration>>,
    reads: &Arc<AtomicUsize>,
    events: &Arc<Mutex<Vec<ManagerEvent>>>,
    on_event: &Arc<Mutex<Option<Listener>>>,
) -> Arc<DownloadManager> {
    let (connect, connecting, stored, clock) = (connect.clone(), settings.clone(), settings.clone(), clock.clone());
    let reads = reads.clone();
    let manager = Arc::new(DownloadManager::new(ManagerDeps {
        queue_path: dir.path().join("download_queue.json"),
        mapping_cache_path: dir.path().join("mapping.json"),
        library_cache_path: dir.path().join("library.json"),
        connect: Box::new(move || {
            if let Some(missing) = connect.call() {
                return Err(missing);
            }
            let current = connecting.lock().unwrap().clone();
            if current.romm_url.trim().is_empty() {
                return Err(LoginMissing::Url);
            }
            let client = RommClient::new(&current.romm_url, "tok");
            Ok((current, client))
        }),
        settings: Box::new(move || stored.lock().unwrap().clone()),
        rate_limit: fixed_limit(0),
        clock: Arc::new(move || {
            reads.fetch_add(1, Ordering::SeqCst);
            *clock.lock().unwrap()
        }),
    }));
    let (events, on_event, weak) = (events.clone(), on_event.clone(), Arc::downgrade(&manager));
    manager.set_listener(Box::new(move |event| {
        events.lock().unwrap().push(event.clone());
        let listener = on_event.lock().unwrap_or_else(|e| e.into_inner());
        if let (Some(listener), Some(manager)) = (listener.as_ref(), weak.upgrade()) {
            listener(&manager, &event);
        }
    }));
    manager
}
