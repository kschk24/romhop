//! The download queue and what works through it: [`DownloadManager`] is one long-lived object per app.
//!
//! Locks MUST be taken in this order: `files` → `saving` → `inner` → `outbox`.
//! No lock is held while the listener runs.
//! `inner` MUST NOT be held over network or disk work, except that `run` deletes the partial file of
//! a cancelled game under it, so the file is gone when the game leaves the state.
mod commands;
mod queue_file;
mod run;
mod speed;
mod state;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use crate::cancel::CancelToken;
use crate::config::Settings;
use crate::connect::LoginMissing;
use crate::download::RateLimitSource;
use crate::library_cache;
use crate::model::{Overrides, Rom};
use crate::romm_client::RommClient;

pub use queue_file::QueueFile;
pub use speed::{KEPT as SPEED_SAMPLES, SpeedHistory};
pub use state::{
    Current, DownloadsState, EntryId, Finished, Halt, Outcome, Phase, Problem, QueueEntry, QueuedGame, Remaining,
    RunCounts, SpeedView,
};

/// What the manager needs from outside.
pub struct ManagerDeps {
    pub queue_path: PathBuf,
    pub mapping_cache_path: PathBuf,
    pub library_cache_path: PathBuf,
    /// Asked anew for each game, so changed settings apply to the next one.
    /// Only `run` calls it: reading the token may take long.
    pub connect: Box<dyn Fn() -> Result<(Settings, RommClient), LoginMissing> + Send + Sync>,
    /// The current settings, without the token.
    pub settings: Box<dyn Fn() -> Settings + Send + Sync>,
    pub rate_limit: RateLimitSource,
    /// Time since a fixed point. It MUST NOT go back.
    pub clock: Arc<dyn Fn() -> Duration + Send + Sync>,
}

#[derive(Debug, Clone)]
// One event per settled game: boxing the rom would only add noise for callers.
#[allow(clippy::large_enum_variant)]
pub enum ManagerEvent {
    Changed(Arc<DownloadsState>),
    /// A game is done with, one way or the other. Not sent for a cancelled one.
    GameSettled {
        rom: Rom,
        outcome: Outcome,
    },
    /// The queue reached the update row and removed it: the caller installs the update now.
    UpdateReached,
    /// The queue of an earlier start holds `count` games.
    Restored {
        count: usize,
    },
}

type Listener = Arc<dyn Fn(ManagerEvent) + Send + Sync>;

/// Bytes done and total of a partial file.
type Partial = (u64, Option<u64>);

/// Where a partial file goes, see [`partial_target`](crate::download::partial_target).
type Target = (String, String);

/// What was found on disk for a queued game.
struct Measured {
    /// `saved_settings` then: after a save it is looked at again, and shown until then.
    at: u64,
    there: Option<(Partial, Target)>,
}

/// What of the settings decides where partial files are.
type Folders = (PathBuf, Overrides);

/// The game `run` works on. It stays the first queue entry until it is settled.
struct Running {
    game: Arc<QueuedGame>,
    done: u64,
    total: Option<u64>,
    phase: Phase,
    /// A later start continues from `done`.
    resumes: bool,
    cancel: CancelToken,
    pause: CancelToken,
    /// Added again after its cancel: queued once more when that is through.
    again: bool,
    /// The game of "Move to top", which this one stops for, or which follows it when it is being unpacked.
    switch_to: Option<EntryId>,
    /// The file it downloads into, once the settings it runs with are known.
    target: Option<Target>,
}

struct Inner {
    entries: Vec<QueueEntry>,
    running: Option<Running>,
    paused: bool,
    /// The update row was reached and the caller is at it.
    installing: bool,
    /// Why the queue stopped by itself. Not saved: after a restart it tries again.
    problem: Option<Problem>,
    /// The RomM address that made [`Problem::OtherServer`].
    address: String,
    /// When to ping next while RomM is not reachable.
    next_ping: Duration,
    /// Since when RomM is not reachable; kept until it answered or bytes arrived.
    outage: Option<Duration>,
    /// Count the reports, so one that arrives while a game is failing still counts for it.
    saved_settings: u64,
    restored_connections: u64,
    /// The partial files of queued games, by rom id, as far as `run` has looked: `None` = it has none.
    partials: HashMap<i64, Measured>,
    /// A queued game may be missing in `partials`.
    unmeasured: bool,
    /// How often games were dropped, with their partial files: what was measured across that is stale.
    drops: u64,
    folders: Folders,
    /// Newest first.
    finished: Vec<Finished>,
    counts: RunCounts,
    speed: SpeedHistory,
    /// The lists of the last snapshot, so progress does not copy them.
    waiting_list: Option<Arc<[QueueEntry]>>,
    finished_list: Option<Arc<[Finished]>>,
    partials_list: Option<Arc<HashMap<i64, Partial>>>,
    /// Games of an old queue that the server list did not have; they fail when their turn comes.
    unlisted: HashSet<i64>,
    restored: usize,
}

#[derive(Default)]
struct Outbox {
    events: VecDeque<ManagerEvent>,
    delivering: bool,
}

/// Frees the delivery again if the listener panics, so later events still arrive.
struct Delivery<'a>(&'a Mutex<Outbox>);

impl Drop for Delivery<'_> {
    fn drop(&mut self) {
        // A normal end has given it up already, and another call may hold it by now.
        if std::thread::panicking() {
            lock(self.0).delivering = false;
        }
    }
}

/// Owns the queue file, the run loop, the state and the speed history. Commands come from any thread and return
/// at once; [`run`](Self::run) does the work.
pub struct DownloadManager {
    deps: ManagerDeps,
    inner: Mutex<Inner>,
    /// Signalled by every command.
    wake: Condvar,
    /// Held while the queue file is written, so writes reach the disk in the order of the changes.
    saving: Mutex<()>,
    /// Held while partial files are deleted, so no download starts on one of them.
    files: Mutex<()>,
    listener: Mutex<Option<Listener>>,
    outbox: Mutex<Outbox>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// No address is set.
fn blank(server: &str) -> bool {
    server.trim().is_empty()
}

/// A game queued while no address was set (blank) belongs to whatever the address is now.
fn same_server(game: &str, current: &str) -> bool {
    blank(game) || game.trim_end_matches('/') == current.trim_end_matches('/')
}

fn folders(settings: &Settings) -> Folders {
    (settings.roms_root.clone(), settings.platform_overrides.clone())
}

/// The partial file of `rom`, if its download can be continued, with the file it is.
fn found_partial(rom: &Rom, settings: &Settings) -> Option<(Partial, Target)> {
    let overrides = &settings.platform_overrides;
    crate::download::partial_size(rom, settings).zip(crate::download::partial_target(rom, overrides))
}

/// The queue of the last start, without doubles.
fn load_queue(deps: &ManagerDeps) -> QueueFile {
    let server = (deps.settings)().romm_url;
    // Only the list format of the betas needs the library, and that file is large.
    let beta = std::fs::read(&deps.queue_path).is_ok_and(|b| b.trim_ascii_start().starts_with(b"["));
    let library = beta
        .then(|| library_cache::load(&deps.library_cache_path, &server))
        .flatten();
    let mut queue = QueueFile::load(&deps.queue_path, &server, library.as_deref());
    let mut seen = HashSet::new();
    queue.entries.retain(|entry| seen.insert(entry.id()));
    for entry in &mut queue.entries {
        if let QueueEntry::Game(game) = entry {
            game.needs_lookup |= game.rom.fs_name.is_empty() || game.rom.platform_slug.is_empty();
        }
    }
    queue
}

impl DownloadManager {
    pub fn new(deps: ManagerDeps) -> Self {
        let queue = load_queue(&deps);
        let restored = queue.entries.iter().filter(|e| e.id() != EntryId::Update).count();
        let speed = SpeedHistory::new((deps.clock)());
        let empty = queue.entries.is_empty();
        Self {
            inner: Mutex::new(Inner {
                entries: queue.entries,
                running: None,
                // An empty queue has nothing to hold back.
                paused: queue.paused && !empty,
                installing: false,
                problem: None,
                address: String::new(),
                next_ping: Duration::ZERO,
                outage: None,
                saved_settings: 0,
                restored_connections: 0,
                partials: HashMap::new(),
                unmeasured: true,
                drops: 0,
                folders: folders(&(deps.settings)()),
                finished: Vec::new(),
                counts: RunCounts::default(),
                speed,
                waiting_list: None,
                finished_list: None,
                partials_list: None,
                unlisted: HashSet::new(),
                restored,
            }),
            deps,
            wake: Condvar::new(),
            saving: Mutex::default(),
            files: Mutex::default(),
            listener: Mutex::default(),
            outbox: Mutex::default(),
        }
    }

    pub fn set_listener(&self, listener: Box<dyn Fn(ManagerEvent) + Send + Sync>) {
        *lock(&self.listener) = Some(Arc::from(listener));
    }

    pub fn state(&self) -> Arc<DownloadsState> {
        let now = (self.deps.clock)();
        lock(&self.inner).snapshot(now)
    }

    /// Queue `event` for the listener. Called under the state lock, so events keep the order of the changes.
    fn post(&self, event: ManagerEvent) {
        lock(&self.outbox).events.push_back(event);
    }

    fn post_changed(&self, inner: &mut Inner) {
        let state = inner.snapshot((self.deps.clock)());
        self.post(ManagerEvent::Changed(state));
    }

    /// Hand the posted events to the listener, one at a time and in order. If a call is at it already, it takes
    /// these too, so the listener may call commands.
    fn deliver(&self) {
        if std::mem::replace(&mut lock(&self.outbox).delivering, true) {
            return;
        }
        let _delivery = Delivery(&self.outbox);
        loop {
            let event = {
                let mut outbox = lock(&self.outbox);
                match outbox.events.pop_front() {
                    Some(event) => event,
                    None => {
                        outbox.delivering = false;
                        return;
                    }
                }
            };
            let listener = lock(&self.listener).clone();
            if let Some(listener) = listener {
                listener(event);
            }
        }
    }

    /// Write the queue as it is now. A failure only costs what the next start would find.
    fn save(&self) {
        let _saving = lock(&self.saving);
        let queue = {
            let inner = lock(&self.inner);
            QueueFile {
                paused: inner.paused,
                entries: inner.entries.clone(),
            }
        };
        if let Err(e) = queue.save(&self.deps.queue_path) {
            log::warn!("download queue not saved: {e}");
        }
    }

    /// Delete the partial files of games that left the queue, except those a game in `kept` downloads into.
    fn discard(&self, settings: &Settings, roms: &[Rom], kept: &[Rom]) {
        let target = |rom| crate::download::partial_target(rom, &settings.platform_overrides);
        let kept: HashSet<_> = kept.iter().filter_map(target).collect();
        for rom in roms {
            if target(rom).is_some_and(|t| kept.contains(&t)) {
                continue;
            }
            if let Err(e) = crate::download::discard_partial(rom, settings) {
                log::warn!("partial file of rom {} not deleted: {e}", rom.id);
            }
        }
    }
}

impl Inner {
    /// The queued games but `id`; the running one is among them.
    fn other_games(&self, id: i64) -> Vec<Rom> {
        self.entries
            .iter()
            .filter_map(|e| match e {
                QueueEntry::Game(g) if g.rom.id != id => Some(g.rom.clone()),
                _ => None,
            })
            .collect()
    }

    /// The card's game belongs to the address `server`: nothing is wrong with it. `run` finds the problem
    /// again when it reaches a game of another one.
    fn clear_other_server(&mut self, server: &str) -> bool {
        let belongs = !blank(server)
            && matches!(self.entries.first(), Some(QueueEntry::Game(g)) if same_server(&g.server, server));
        belongs && self.problem.take_if(|p| *p == Problem::OtherServer).is_some()
    }

    fn queue_changed(&mut self) {
        self.waiting_list = None;
        // Nothing left that a stop could apply to.
        if self.entries.is_empty() {
            self.paused = false;
            self.problem = None;
        }
        self.unmeasured = true;
        if !self.partials.is_empty() {
            let queued: HashSet<EntryId> = self.entries.iter().map(QueueEntry::id).collect();
            self.partials.retain(|id, _| queued.contains(&EntryId::Game(*id)));
            self.partials_list = None;
        }
        let other = |e: &QueueEntry| matches!(e, QueueEntry::Game(g) if !same_server(&g.server, &self.address));
        if self.problem == Some(Problem::OtherServer) && !self.entries.iter().any(other) {
            self.problem = None;
        }
    }

    /// The queue is paused or stopped on its front entry, which the card shows then.
    fn halted(&self) -> bool {
        !self.installing && (self.paused || self.problem.is_some())
    }

    fn halt(&self) -> Halt {
        match &self.problem {
            _ if self.installing => Halt::InstallingUpdate,
            _ if self.paused => Halt::Paused,
            Some(problem) => Halt::Problem(problem.clone()),
            None => Halt::None,
        }
    }

    /// The queued games whose partial files nobody looked for yet. The running one reports its own, and of a
    /// game that is still to be looked up the file name is not known.
    fn unmeasured_games(&self) -> Vec<Rom> {
        let running = self.running.as_ref().map(|r| r.game.rom.id);
        self.entries
            .iter()
            .filter_map(|e| match e {
                QueueEntry::Game(g) if !g.needs_lookup => Some(&g.rom),
                _ => None,
            })
            .filter(|rom| running != Some(rom.id))
            .filter(|rom| self.partials.get(&rom.id).is_none_or(|m| m.at != self.saved_settings))
            .cloned()
            .collect()
    }

    fn settle_row(&mut self, finished: Finished) {
        self.finished.insert(0, finished);
        self.finished_list = None;
    }

    fn position(&self, id: EntryId) -> Option<usize> {
        self.entries.iter().position(|e| e.id() == id)
    }

    /// Entries in front of this index belong to the card and do not move.
    fn fixed(&self) -> usize {
        usize::from(self.running.is_some())
    }

    /// The game that takes the card for "Move to top": the first one waiting, as long as the asked one is
    /// still queued. That is the asked one, or what was moved above it since.
    fn chosen(&self) -> Option<i64> {
        let running = self.running.as_ref()?;
        if !matches!(
            running.phase,
            Phase::Switching | Phase::Pausing | Phase::Finishing | Phase::Cancelling
        ) {
            return None;
        }
        self.position(running.switch_to?)?;
        match self.entries.get(1)? {
            QueueEntry::Game(game) => Some(game.rom.id),
            QueueEntry::Update { .. } => None,
        }
    }

    fn snapshot(&mut self, now: Duration) -> Arc<DownloadsState> {
        self.speed.advance(now);
        let fixed = self.fixed();
        let waiting = self
            .waiting_list
            .get_or_insert_with(|| self.entries[fixed..].into())
            .clone();
        let finished = self
            .finished_list
            .get_or_insert_with(|| self.finished.as_slice().into())
            .clone();
        let current = self.running.as_ref().map(|r| Current {
            game: r.game.clone(),
            done: r.done,
            total: r.total,
            phase: r.phase,
            resumes: r.resumes,
        });
        let partials = self
            .partials_list
            .get_or_insert_with(|| {
                // One file, one game shows it: the running one, else the first in the queue.
                let running = self.running.as_ref().and_then(|r| r.target.as_ref());
                let mut shown: HashSet<&Target> = running.into_iter().collect();
                let there = self.entries[fixed..].iter().filter_map(|entry| {
                    let EntryId::Game(id) = entry.id() else {
                        return None;
                    };
                    let (partial, target) = self.partials.get(&id)?.there.as_ref()?;
                    shown.insert(target).then_some((id, *partial))
                });
                Arc::new(there.collect())
            })
            .clone();
        let remaining = self.speed.remaining(
            current.as_ref().map(|c| (c.done, c.total)),
            waiting.iter().filter_map(|e| match e {
                QueueEntry::Game(game) => Some(match partials.get(&game.rom.id) {
                    Some(&(done, total)) => total.map(|t| t.saturating_sub(done)),
                    None => game.rom.fs_size_bytes,
                }),
                QueueEntry::Update { .. } => None,
            }),
        );
        let chosen = self.chosen();
        Arc::new(DownloadsState {
            current,
            chosen,
            waiting,
            finished,
            halt: self.halt(),
            run: self.counts,
            speed: self.speed.view(),
            remaining,
            partials,
        })
    }
}
