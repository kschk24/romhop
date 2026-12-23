//! In-memory service impls for tests, the e2e test and the Xvfb smoke run. Public fields are the
//! knobs (set them before the call) and the records (read them after). No sleeping except
//! `FakeSync::run`, which polls its cancel token every 5 ms.
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use romhop_core::config::{Settings, default_settings};
use romhop_core::download_manager::{
    DownloadsState, EntryId, Finished, Halt, Outcome, Phase, QueueEntry, QueuedGame, Remaining, RunCounts, SpeedView,
};
use romhop_core::error::Error;
use romhop_core::{CancelToken, Rom};

use crate::events::{ActivityKind, AppEvent, EventSink, SyncEvent, SyncState, UpdateEvent, UploadEvent};
use crate::services::*;
use crate::vm::conflict::{ConflictChoice, PullConflict};
use crate::vm::download::settled_line;

const FAKE_ROOT: &str = "/tmp/romhop-fake";

/// Six roms on two platforms: ids 1-3 `snes` ("Super Nintendo"), ids 4-6 `gba` ("Game Boy Advance").
/// Names "Snes Game 1".."Snes Game 3", "Gba Game 4".."Gba Game 6"; `fs_name` = `<name>.zip`; no covers.
pub fn sample_roms() -> Vec<Rom> {
    (1..=6)
        .map(|id| {
            let (slug, label, platform) = if id <= 3 {
                ("snes", "Snes", "Super Nintendo")
            } else {
                ("gba", "Gba", "Game Boy Advance")
            };
            let name = format!("{label} Game {id}");
            Rom {
                id,
                name: name.clone(),
                platform_slug: slug.into(),
                fs_name: format!("{name}.zip"),
                fs_name_no_ext: name.clone(),
                file_names: vec![format!("{name}.zip")],
                platform_name: Some(platform.into()),
                ..Rom::default()
            }
        })
        .collect()
}

/// `Settings` that count as configured: `romm_url = "http://romm.test"`, roms/saves/states under `/tmp/romhop-fake`.
pub fn configured_settings() -> Settings {
    let mut s = default_settings();
    s.romm_url = "http://romm.test".into();
    s.roms_root = PathBuf::from(FAKE_ROOT).join("roms");
    s.saves_dir = PathBuf::from(FAKE_ROOT).join("saves");
    s.states_dir = PathBuf::from(FAKE_ROOT).join("states");
    s
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Default)]
pub struct FakeLibrary {
    pub roms: Mutex<Vec<Rom>>,
    pub downloaded: Mutex<BTreeSet<i64>>,
    /// What `cached_roms` returns.
    pub cached: Mutex<Option<Vec<Rom>>>,
    /// rom id -> cover bytes; absent = no cover.
    pub covers: Mutex<HashMap<i64, Vec<u8>>>,
    /// Summary of every game; absent = "About <name>".
    pub summary: Mutex<Option<String>>,
    /// When set, `list_roms`/`rom_detail` fail with it.
    pub fail: Mutex<Option<String>>,
    /// `(rom id, delete_saves)` of every `remove_local` call.
    pub removed: Mutex<Vec<(i64, bool)>>,
}

impl FakeLibrary {
    pub fn with_roms(roms: Vec<Rom>) -> Self {
        Self {
            roms: Mutex::new(roms),
            ..Self::default()
        }
    }
    fn check_fail(&self) -> ServiceResult<()> {
        match lock(&self.fail).clone() {
            Some(msg) => Err(ServiceError(msg)),
            None => Ok(()),
        }
    }
}

impl LibraryService for FakeLibrary {
    fn remove_local(&self, roms: &[Rom], delete_saves: bool) -> ServiceResult<RemoveSummary> {
        let mut d = lock(&self.downloaded);
        for r in roms {
            d.remove(&r.id);
            lock(&self.removed).push((r.id, delete_saves));
        }
        Ok(RemoveSummary {
            games_removed: roms.len(),
            files_removed: roms.len(),
            removed_ids: roms.iter().map(|r| r.id).collect(),
            ..RemoveSummary::default()
        })
    }
    fn list_roms(&self) -> ServiceResult<Vec<Rom>> {
        self.check_fail()?;
        Ok(lock(&self.roms).clone())
    }
    fn cached_roms(&self) -> Option<Vec<Rom>> {
        lock(&self.cached).clone()
    }
    fn downloaded_ids(&self, roms: &[Rom]) -> BTreeSet<i64> {
        let d = lock(&self.downloaded);
        roms.iter().map(|r| r.id).filter(|id| d.contains(id)).collect()
    }
    /// "snes" -> "Super Nintendo", "gba" -> "Game Boy Advance", else the slug.
    fn platform_name(&self, slug: &str) -> String {
        match slug {
            "snes" => "Super Nintendo".into(),
            "gba" => "Game Boy Advance".into(),
            other => other.into(),
        }
    }
    fn cover_bytes(&self, rom: &Rom) -> ServiceResult<Option<Vec<u8>>> {
        Ok(lock(&self.covers).get(&rom.id).cloned())
    }
    /// `romm_url = "http://romm.test/rom/<id>"`, `local_dir` = `/tmp/romhop-fake/roms/<slug>` when downloaded.
    fn rom_detail(&self, rom: &Rom) -> ServiceResult<RomDetail> {
        self.check_fail()?;
        let downloaded = lock(&self.downloaded).contains(&rom.id);
        Ok(RomDetail {
            summary: Some(
                lock(&self.summary)
                    .clone()
                    .unwrap_or_else(|| format!("About {}", rom.name)),
            ),
            release_year: Some(1994),
            genres: vec!["Action".into()],
            size_bytes: Some(4 * 1024 * 1024),
            romm_url: format!("http://romm.test/rom/{}", rom.id),
            local_dir: downloaded.then(|| PathBuf::from(FAKE_ROOT).join("roms").join(&rom.platform_slug)),
        })
    }
}

/// An empty, idle queue: what tests and screenshots build their states from.
pub fn downloads_state() -> DownloadsState {
    DownloadsState {
        current: None,
        chosen: None,
        waiting: Arc::from([]),
        finished: Arc::from([]),
        halt: Halt::None,
        run: RunCounts::default(),
        speed: SpeedView {
            samples: Arc::from([]),
            now: 0,
            average: 0,
            peak: 0,
        },
        remaining: Remaining {
            games: 0,
            bytes: 0,
            exact: true,
            total_time: None,
            current_time: None,
        },
        partial: None,
    }
}

pub fn queued_game(rom: Rom) -> QueuedGame {
    QueuedGame {
        server: "http://romm.test".into(),
        rom,
        needs_lookup: false,
    }
}

/// A queue that settles its games the moment they are added, unless `hold` is set.
pub struct FakeDownloads {
    /// Games stay waiting.
    pub hold: AtomicBool,
    /// These ids fail instead of finishing.
    pub fail_ids: Mutex<BTreeSet<i64>>,
    /// Ids of the settled games, in order.
    pub ran: Mutex<Vec<i64>>,
    /// Commands in the order they came, without `add`.
    pub calls: Mutex<Vec<&'static str>>,
    /// The cancel token `run` was given.
    pub quit: Mutex<Option<CancelToken>>,
    /// How often `run` was called.
    pub runs: AtomicUsize,
    state: Mutex<DownloadsState>,
    events: Mutex<Option<EventSink>>,
}

impl Default for FakeDownloads {
    fn default() -> Self {
        Self {
            hold: AtomicBool::new(false),
            fail_ids: Mutex::default(),
            ran: Mutex::default(),
            calls: Mutex::default(),
            quit: Mutex::default(),
            runs: AtomicUsize::new(0),
            state: Mutex::new(downloads_state()),
            events: Mutex::default(),
        }
    }
}

impl FakeDownloads {
    /// Show this queue, as it is.
    pub fn set_state(&self, state: DownloadsState) {
        self.set_state_quietly(state);
        self.changed();
    }

    /// Change the queue without an event, as the manager while a download stalls.
    pub fn set_state_quietly(&self, state: DownloadsState) {
        *lock(&self.state) = state;
    }

    fn emit(&self, event: AppEvent) {
        if let Some(events) = &*lock(&self.events) {
            events.emit(event);
        }
    }

    fn changed(&self) {
        let state = self.state();
        self.emit(AppEvent::Downloads(state));
    }

    /// Run `change`, count the games left, tell, and settle what may run.
    fn command(&self, name: &'static str, change: impl FnOnce(&mut DownloadsState)) {
        lock(&self.calls).push(name);
        self.change(change);
        self.settle();
    }

    fn change(&self, change: impl FnOnce(&mut DownloadsState)) {
        {
            let mut state = lock(&self.state);
            change(&mut state);
            // As the core does: the game that takes the card is the first one waiting, while the asked one stays.
            let asked = state.chosen.map(EntryId::Game);
            let queued = state.current.is_some() && state.waiting.iter().any(|e| Some(e.id()) == asked);
            state.chosen = match state.waiting.first().map(QueueEntry::id) {
                Some(EntryId::Game(first)) if queued => Some(first),
                _ => None,
            };
            state.remaining.games = usize::from(state.current.is_some())
                + state.waiting.iter().filter(|e| e.id() != EntryId::Update).count();
        }
        self.changed();
    }

    fn settle(&self) {
        while !self.hold.load(Ordering::SeqCst) {
            let state = self.state();
            if state.halt != Halt::None || state.current.is_some() {
                return;
            }
            match state.waiting.first().cloned() {
                None => return,
                Some(QueueEntry::Update { .. }) => {
                    self.change(|s| {
                        s.waiting = s.waiting[1..].into();
                        s.halt = Halt::InstallingUpdate;
                    });
                    self.emit(AppEvent::UpdateReached);
                }
                Some(QueueEntry::Game(game)) => {
                    let rom = game.rom.clone();
                    let outcome = if lock(&self.fail_ids).contains(&rom.id) {
                        Outcome::Failed(Arc::new(Error::Network("connection refused".into())))
                    } else {
                        Outcome::Downloaded
                    };
                    lock(&self.ran).push(rom.id);
                    if matches!(outcome, Outcome::Downloaded) {
                        self.emit(AppEvent::GameLocal { rom_id: rom.id });
                    }
                    let (kind, line) = settled_line(&rom, &outcome);
                    if let Some(events) = &*lock(&self.events) {
                        events.activity(kind, line);
                    }
                    self.change(|s| {
                        s.waiting = s.waiting[1..].into();
                        match outcome {
                            Outcome::Failed(_) => s.run.failed += 1,
                            _ => s.run.downloaded += 1,
                        }
                        let row = Finished {
                            game: Arc::new(game),
                            outcome,
                            at: SystemTime::UNIX_EPOCH,
                        };
                        s.finished = std::iter::once(row).chain(s.finished.iter().cloned()).collect();
                    });
                }
            }
        }
    }

    fn edit_waiting(&self, name: &'static str, edit: impl FnOnce(&mut Vec<QueueEntry>)) {
        self.command(name, |s| {
            let mut waiting = s.waiting.to_vec();
            edit(&mut waiting);
            s.waiting = waiting.into();
        });
    }
}

fn halted(state: &DownloadsState) -> bool {
    matches!(state.halt, Halt::Paused | Halt::Problem(_))
}

impl DownloadService for FakeDownloads {
    /// Returns at once: the commands do the work.
    fn run(&self, events: &EventSink, cancel: &CancelToken) {
        self.runs.fetch_add(1, Ordering::SeqCst);
        *lock(&self.quit) = Some(cancel.clone());
        *lock(&self.events) = Some(events.clone());
        self.changed();
        self.settle();
    }
    fn state(&self) -> Arc<DownloadsState> {
        Arc::new(lock(&self.state).clone())
    }
    fn add(&self, roms: Vec<Rom>) {
        self.change(|s| {
            let mut waiting = s.waiting.to_vec();
            if waiting.is_empty() && s.current.is_none() {
                s.run = RunCounts::default();
            }
            for rom in roms {
                let id = EntryId::Game(rom.id);
                let running = s.current.as_ref().is_some_and(|c| c.game.rom.id == rom.id);
                if !running && !waiting.iter().any(|e| e.id() == id) {
                    waiting.push(QueueEntry::Game(queued_game(rom)));
                }
            }
            s.waiting = waiting.into();
        });
        self.settle();
    }
    fn add_update(&self, version: Option<String>) {
        self.edit_waiting("add_update", |waiting| {
            if !waiting.iter().any(|e| e.id() == EntryId::Update) {
                waiting.push(QueueEntry::Update { version });
            }
        });
    }
    fn move_before(&self, entry: EntryId, before: Option<EntryId>) {
        self.edit_waiting("move_before", |waiting| {
            if let Some(from) = waiting.iter().position(|e| e.id() == entry) {
                let moved = waiting.remove(from);
                let to = before.and_then(|b| waiting.iter().position(|e| e.id() == b));
                waiting.insert(to.unwrap_or(waiting.len()), moved);
            }
        });
    }
    fn move_to_top(&self, entry: EntryId) {
        self.edit_waiting("move_to_top", |waiting| {
            if let Some(from) = waiting.iter().position(|e| e.id() == entry) {
                waiting[..=from].rotate_right(1);
            }
        });
    }
    fn download_now(&self, entry: EntryId) {
        self.command("download_now", |s| {
            let EntryId::Game(chosen) = entry else { return };
            if matches!(s.halt, Halt::Problem(_) | Halt::InstallingUpdate) {
                return;
            }
            let mut waiting = s.waiting.to_vec();
            let Some(from) = waiting.iter().position(|e| e.id() == entry) else {
                return;
            };
            waiting[..=from].rotate_right(1);
            s.waiting = waiting.into();
            s.halt = Halt::None;
            if let Some(current) = &mut s.current
                && !matches!(current.phase, Phase::Finishing | Phase::Cancelling)
            {
                current.phase = Phase::Switching;
                s.chosen = Some(chosen);
            } else if s.current.is_some() {
                s.chosen = Some(chosen);
            }
        });
    }
    fn remove(&self, entry: EntryId) {
        self.edit_waiting("remove", |waiting| waiting.retain(|e| e.id() != entry));
    }
    fn remove_waiting(&self) {
        let keep = usize::from(halted(&self.state()));
        self.edit_waiting("remove_waiting", |waiting| waiting.truncate(keep));
    }
    fn cancel_current(&self, rom_id: i64) {
        self.command("cancel_current", |s| {
            if s.current.as_ref().is_some_and(|c| c.game.rom.id == rom_id) {
                s.current = None;
                s.run.cancelled += 1;
            } else if s.current.is_none()
                && halted(s)
                && s.waiting.first().map(QueueEntry::id) == Some(EntryId::Game(rom_id))
            {
                s.waiting = s.waiting[1..].into();
                s.run.cancelled += 1;
            }
        });
    }
    fn pause(&self) {
        self.command("pause", |s| s.halt = Halt::Paused);
    }
    fn resume(&self) {
        self.command("resume", |s| s.halt = Halt::None);
    }
    fn retry(&self, rom_id: i64) {
        lock(&self.calls).push("retry");
        let failed = self.state().finished.iter().find(|f| f.game.rom.id == rom_id).cloned();
        if let Some(row) = failed {
            self.change(|s| s.finished = s.finished.iter().filter(|f| f.game.rom.id != rom_id).cloned().collect());
            self.add(vec![row.game.rom.clone()]);
        }
    }
    fn clear_finished(&self) {
        self.command("clear_finished", |s| s.finished = Arc::from([]));
    }
    fn retry_problem(&self) {
        self.command("retry_problem", |s| {
            if matches!(s.halt, Halt::Problem(_)) {
                s.halt = Halt::None;
            }
        });
    }
    fn connection_restored(&self) {
        self.command("connection_restored", |_| {});
    }
    fn settings_changed(&self) {
        self.command("settings_changed", |_| {});
    }
    fn accept_server(&self) {
        self.command("accept_server", |s| s.halt = Halt::None);
    }
    fn remove_other_server(&self) {
        self.command("remove_other_server", |s| {
            s.halt = Halt::None;
            s.waiting = Arc::from([]);
        });
    }
    fn continue_after_update(&self) {
        self.command("continue_after_update", |s| {
            if s.halt == Halt::InstallingUpdate {
                s.halt = Halt::None;
            }
        });
    }
}

pub struct FakeSettings {
    pub settings: Mutex<Settings>,
    pub token: Mutex<Option<String>>,
    /// `test_connection` succeeds only while true.
    pub ping_ok: Mutex<bool>,
    /// Number of `save` calls.
    pub saves: AtomicUsize,
    pub retroarch: Option<RetroarchDetect>,
    /// What `detect_roms_root` returns.
    pub esde_roms_root: Option<PathBuf>,
    /// "What's new" is waiting to be shown.
    pub whats_new: AtomicBool,
}

impl FakeSettings {
    pub fn new(settings: Settings, token: Option<&str>) -> Self {
        Self {
            settings: Mutex::new(settings),
            token: Mutex::new(token.map(str::to_owned)),
            ping_ok: Mutex::new(true),
            saves: AtomicUsize::new(0),
            retroarch: None,
            esde_roms_root: None,
            whats_new: AtomicBool::new(false),
        }
    }
}

impl SettingsService for FakeSettings {
    fn whats_new_due(&self) -> bool {
        self.whats_new.load(Ordering::SeqCst)
    }
    fn mark_whats_new_seen(&self) {
        self.whats_new.store(false, Ordering::SeqCst);
    }
    fn load(&self) -> Settings {
        lock(&self.settings).clone()
    }
    fn save(&self, settings: &Settings) -> ServiceResult<()> {
        *lock(&self.settings) = settings.clone();
        self.saves.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn has_token(&self) -> bool {
        lock(&self.token).as_deref().is_some_and(|t| !t.is_empty())
    }
    fn save_connection(&self, settings: &Settings, token: Option<&str>) -> ServiceResult<()> {
        if let Some(token) = token {
            *lock(&self.token) = Some(token.to_owned());
        }
        self.save(settings)
    }
    /// Fails with "Connection failed" unless `ping_ok`.
    fn test_connection(&self, _url: &str, _token: &str) -> ServiceResult<()> {
        if *lock(&self.ping_ok) {
            Ok(())
        } else {
            Err(ServiceError("Connection failed".into()))
        }
    }
    fn detect_retroarch(&self) -> Option<RetroarchDetect> {
        self.retroarch.clone()
    }
    fn detect_roms_root(&self) -> Option<PathBuf> {
        self.esde_roms_root.clone()
    }
    fn log_dir(&self) -> PathBuf {
        PathBuf::from("/fake/log")
    }
    fn export_logs(&self, _dest: &std::path::Path) -> ServiceResult<()> {
        Ok(())
    }
}

#[derive(Default)]
pub struct FakeSync {
    /// Number of `run` calls.
    pub runs: AtomicUsize,
}

impl SyncService for FakeSync {
    /// Emits `State(Watching)`, waits for `cancel`, emits `Stopped { error: None }`.
    fn run(&self, events: &EventSink, cancel: &CancelToken) {
        self.runs.fetch_add(1, Ordering::SeqCst);
        events.emit(AppEvent::Sync(SyncEvent::State(SyncState::Watching)));
        while !cancel.is_cancelled() {
            std::thread::sleep(Duration::from_millis(5));
        }
        events.emit(AppEvent::Sync(SyncEvent::Stopped { error: None }));
    }
}

#[derive(Default)]
pub struct FakePull {
    /// Asked one by one through `resolve` on every `pull`.
    pub conflicts: Vec<PullConflict>,
    /// Answers `resolve` returned, in order.
    pub answers: Mutex<Vec<ConflictChoice>>,
}

impl PullService for FakePull {
    /// `written` = answers that were `UseRemote`, `kept` = the rest.
    fn pull(
        &self,
        _rom_ids: &[i64],
        resolve: &(dyn Fn(&PullConflict) -> ConflictChoice + Sync),
        _events: &EventSink,
    ) -> ServiceResult<PullSummary> {
        let mut sum = PullSummary::default();
        for c in &self.conflicts {
            let choice = resolve(c);
            lock(&self.answers).push(choice);
            match choice {
                ConflictChoice::UseRemote => sum.written += 1,
                ConflictChoice::KeepLocal => sum.kept += 1,
            }
        }
        Ok(sum)
    }
}

#[derive(Default)]
pub struct FakeUpload {
    pub candidates: Vec<UploadCandidate>,
    /// Game names uploaded, in order.
    pub uploaded: Mutex<Vec<String>>,
    pub interrupted: Mutex<Option<String>>,
}

impl UploadService for FakeUpload {
    fn candidates(&self) -> ServiceResult<Vec<UploadCandidate>> {
        Ok(self.candidates.clone())
    }
    fn upload(&self, games: Vec<UploadCandidate>, events: &EventSink, cancel: &CancelToken) -> ServiceResult<()> {
        let total = games.len();
        events.emit(AppEvent::Upload(UploadEvent::BatchStarted { total }));
        let mut cancelled = false;
        for (i, g) in games.iter().enumerate() {
            if cancel.is_cancelled() {
                cancelled = true;
                break;
            }
            events.emit(AppEvent::Upload(UploadEvent::ItemStarted {
                index: i + 1,
                total,
                game_name: g.game_name.clone(),
            }));
            events.emit(AppEvent::Upload(UploadEvent::Progress {
                game_name: g.game_name.clone(),
                sent: 100,
                total: 100,
            }));
            let msg = format!("Uploaded {} (1 file(s))", g.game_name);
            events.emit(AppEvent::Upload(UploadEvent::Message {
                is_error: false,
                message: msg.clone(),
            }));
            events.activity(ActivityKind::UploadDone, msg);
            lock(&self.uploaded).push(g.game_name.clone());
        }
        events.emit(AppEvent::Upload(UploadEvent::BatchFinished { cancelled }));
        Ok(())
    }
    fn interrupted_session(&self) -> Option<String> {
        lock(&self.interrupted).clone()
    }
}

#[derive(Default)]
pub struct FakeScan {
    pub summary: ScanSummary,
    pub calls: AtomicUsize,
}

impl ScanService for FakeScan {
    fn scan(&self) -> ServiceResult<ScanSummary> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.summary.clone())
    }
}

#[derive(Default)]
pub struct FakeUpdate {
    pub available: Mutex<Option<UpdateInfo>>,
    pub installs: AtomicUsize,
    pub restarts: AtomicUsize,
    pub quit_applies: AtomicUsize,
}

impl UpdateService for FakeUpdate {
    /// Ignores prereleases unless `include_prereleases`.
    fn check(&self, include_prereleases: bool) -> ServiceResult<Option<UpdateInfo>> {
        Ok(lock(&self.available)
            .clone()
            .filter(|u| include_prereleases || !u.prerelease))
    }
    /// Emits `Downloading { 50 }`, `Downloading { 100 }`, `ReadyToRestart`.
    fn install(&self, _info: &UpdateInfo, events: &EventSink) -> ServiceResult<()> {
        self.installs.fetch_add(1, Ordering::SeqCst);
        for percent in [50, 100] {
            events.emit(AppEvent::Update(UpdateEvent::Downloading { percent }));
        }
        events.emit(AppEvent::Update(UpdateEvent::ReadyToRestart));
        Ok(())
    }
    fn restart(&self) -> ServiceResult<()> {
        self.restarts.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn apply_on_quit(&self) {
        self.quit_applies.fetch_add(1, Ordering::SeqCst);
    }
}

/// Concrete handles to the fakes behind an [`AppServices`], for assertions.
#[derive(Clone)]
pub struct Fakes {
    pub library: Arc<FakeLibrary>,
    pub downloads: Arc<FakeDownloads>,
    pub settings: Arc<FakeSettings>,
    pub sync: Arc<FakeSync>,
    pub pull: Arc<FakePull>,
    pub upload: Arc<FakeUpload>,
    pub scan: Arc<FakeScan>,
    pub update: Arc<FakeUpdate>,
}

impl Fakes {
    /// Library = `sample_roms()`, settings = `configured_settings()` with token "tok", ping ok,
    /// retroarch detected at `/tmp/romhop-fake/ra/{saves,states}`, one upload candidate per platform,
    /// scan summary 4 matched / ["Unknown Game"] unmatched.
    pub fn new() -> Self {
        Self::build(configured_settings(), Some("tok"))
    }
    /// Like `new` but unconfigured: default settings, no token (wizard auto-launches).
    pub fn unconfigured() -> Self {
        Self::build(default_settings(), None)
    }
    fn build(settings: Settings, token: Option<&str>) -> Self {
        let mut fs = FakeSettings::new(settings, token);
        let ra = PathBuf::from(FAKE_ROOT).join("ra");
        fs.retroarch = Some(RetroarchDetect {
            saves_dir: ra.join("saves"),
            states_dir: ra.join("states"),
        });
        let cand = |g: &str, slug: &str, name: &str| UploadCandidate {
            game_name: g.into(),
            platform_slug: slug.into(),
            platform_name: name.into(),
            already_uploaded: false,
        };
        Self {
            library: Arc::new(FakeLibrary::with_roms(sample_roms())),
            downloads: Arc::new(FakeDownloads::default()),
            settings: Arc::new(fs),
            sync: Arc::new(FakeSync::default()),
            pull: Arc::new(FakePull::default()),
            upload: Arc::new(FakeUpload {
                candidates: vec![
                    cand("Local Snes", "snes", "Super Nintendo"),
                    cand("Local Gba", "gba", "Game Boy Advance"),
                ],
                ..FakeUpload::default()
            }),
            scan: Arc::new(FakeScan {
                summary: ScanSummary {
                    matched: 4,
                    unmatched: vec![UnmatchedGame {
                        game_name: "Unknown Game".into(),
                        system: "snes".into(),
                        platform_slug: "snes".into(),
                    }],
                    collisions: 0,
                },
                calls: AtomicUsize::new(0),
            }),
            update: Arc::new(FakeUpdate::default()),
        }
    }
    pub fn services(&self) -> AppServices {
        AppServices {
            library: self.library.clone(),
            downloads: self.downloads.clone(),
            settings: self.settings.clone(),
            sync: self.sync.clone(),
            pull: self.pull.clone(),
            upload: self.upload.clone(),
            scan: self.scan.clone(),
            update: self.update.clone(),
        }
    }
}

impl Default for Fakes {
    fn default() -> Self {
        Self::new()
    }
}
