//! A RomM stand-in that answers when told to, and a manager in a temp dir.
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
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
    /// Stalled answers that then end without the rest.
    pub cut: HashSet<i64>,
    /// What `/api/roms` lists.
    pub list: Vec<Rom>,
    pub pings: usize,
    pub lists: usize,
    /// (rom id, Range header) of each content request.
    pub requests: Vec<(i64, Option<String>)>,
}

#[derive(Clone)]
pub struct Server {
    pub url: String,
    behaviour: Arc<(Mutex<Behaviour>, Condvar)>,
}

impl Server {
    fn start() -> Server {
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
                self.set(|b| b.pings += 1);
            }
            return;
        }
        let content = path
            .strip_prefix("/api/roms/")
            .and_then(|r| r.split('/').next())
            .and_then(|n| n.parse::<i64>().ok());
        let Some(id) = content else {
            let (status, body) = if path.starts_with("/api/roms?limit=1&") {
                let status = self.set(|b| {
                    b.pings += 1;
                    b.ping_status.unwrap_or(200)
                });
                (status, b"{}".to_vec())
            } else {
                let list = self.set(|b| {
                    b.lists += 1;
                    b.list.clone()
                });
                let total = list.len();
                (
                    200,
                    serde_json::to_vec(&serde_json::json!({"items": list, "total": total})).unwrap(),
                )
            };
            send_head(&mut stream, status, body.len(), "");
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
            send_head(&mut stream, status, 0, "");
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
        send_head(&mut stream, status, BODY - from, &format!("ETag: \"e\"\r\n{extra}"));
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

fn send_head(stream: &mut TcpStream, status: u16, len: usize, extra: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Length: {len}\r\nConnection: close\r\n{extra}\r\n"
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
    pub settings: Arc<Mutex<Settings>>,
    /// The `romm_url` of the `settings` dependency.
    pub address: Arc<Mutex<String>>,
    pub clock: Arc<Mutex<Duration>>,
    pub events: Arc<Mutex<Vec<ManagerEvent>>>,
    /// Runs inside the listener.
    pub on_event: Arc<Mutex<Option<Listener>>>,
    pub manager: Arc<DownloadManager>,
    running: Option<(CancelToken, JoinHandle<()>)>,
}

impl Env {
    pub fn new() -> Env {
        Env::with(|_| {})
    }

    /// `prepare` sees the folders before the manager loads them.
    pub fn with(prepare: impl FnOnce(&std::path::Path)) -> Env {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("roms")).unwrap();
        prepare(dir.path());
        let server = Server::start();
        let mut settings = default_settings();
        settings.roms_root = dir.path().join("roms");
        settings.romm_url = server.url.clone();
        let settings = Arc::new(Mutex::new(settings));
        let address = Arc::new(Mutex::new(server.url.clone()));
        let clock = Arc::new(Mutex::new(Duration::ZERO));
        let events: Arc<Mutex<Vec<ManagerEvent>>> = Arc::default();
        let on_event: Arc<Mutex<Option<Listener>>> = Arc::default();
        let connect = Connect::default();
        let manager = manager(&dir, &server, &connect, &settings, &address, &clock, &events, &on_event);
        Env {
            connect,
            dir,
            server,
            settings,
            address,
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
            &self.server,
            &self.connect,
            &self.settings,
            &self.address,
            &self.clock,
            &self.events,
            &self.on_event,
        );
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
        });
        self.quit();
        if let Some((_, thread)) = self.running.take()
            && !std::thread::panicking()
        {
            thread.join().unwrap();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn manager(
    dir: &tempfile::TempDir,
    server: &Server,
    connect: &Connect,
    settings: &Arc<Mutex<Settings>>,
    address: &Arc<Mutex<String>>,
    clock: &Arc<Mutex<Duration>>,
    events: &Arc<Mutex<Vec<ManagerEvent>>>,
    on_event: &Arc<Mutex<Option<Listener>>>,
) -> Arc<DownloadManager> {
    let (url, settings, address, clock) = (server.url.clone(), settings.clone(), address.clone(), clock.clone());
    let (connect, stored) = (connect.clone(), settings.clone());
    let manager = Arc::new(DownloadManager::new(ManagerDeps {
        queue_path: dir.path().join("download_queue.json"),
        mapping_cache_path: dir.path().join("mapping.json"),
        library_cache_path: dir.path().join("library.json"),
        connect: Box::new(move || match connect.call() {
            Some(missing) => Err(missing),
            None => Ok((settings.lock().unwrap().clone(), RommClient::new(&url, "tok"))),
        }),
        settings: Box::new(move || {
            let mut current = stored.lock().unwrap().clone();
            current.romm_url = address.lock().unwrap().clone();
            current
        }),
        rate_limit: fixed_limit(0),
        clock: Arc::new(move || *clock.lock().unwrap()),
    }));
    let (events, on_event, weak) = (events.clone(), on_event.clone(), Arc::downgrade(&manager));
    manager.set_listener(Box::new(move |event| {
        events.lock().unwrap().push(event.clone());
        if let (Some(listener), Some(manager)) = (on_event.lock().unwrap().as_ref(), weak.upgrade()) {
            listener(&manager, &event);
        }
    }));
    manager
}
