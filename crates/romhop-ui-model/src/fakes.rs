//! In-memory service impls for tests, the e2e test and the Xvfb smoke run. Public fields are the
//! knobs (set them before the call) and the records (read them after). No sleeping except
//! `FakeSync::run`, which polls its cancel token every 5 ms.
use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;

use romhop_core::config::Settings;
use romhop_core::{CancelToken, Rom};

use crate::events::EventSink;
use crate::services::*;
use crate::vm::conflict::{ConflictChoice, PullConflict};

/// Six roms on two platforms: ids 1-3 `snes` ("Super Nintendo"), ids 4-6 `gba` ("Game Boy Advance").
/// Names "Snes Game 1".."Snes Game 3", "Gba Game 4".."Gba Game 6"; `fs_name` = `<name>.zip`; no covers.
pub fn sample_roms() -> Vec<Rom> {
    todo!("seam: sample_roms")
}

/// `Settings` that count as configured: `romm_url = "http://romm.test"`, roms/saves/states under `/tmp/romhop-fake`.
pub fn configured_settings() -> Settings {
    todo!("seam: configured_settings")
}

#[derive(Default)]
pub struct FakeLibrary {
    pub roms: Mutex<Vec<Rom>>,
    pub downloaded: Mutex<BTreeSet<i64>>,
    /// rom id -> cover bytes; absent = no cover.
    pub covers: Mutex<HashMap<i64, Vec<u8>>>,
    /// When set, `list_roms`/`rom_detail` fail with it.
    pub fail: Mutex<Option<String>>,
}

impl FakeLibrary {
    pub fn with_roms(roms: Vec<Rom>) -> Self {
        todo!("seam: FakeLibrary::with_roms {}", roms.len())
    }
}

impl LibraryService for FakeLibrary {
    fn list_roms(&self) -> ServiceResult<Vec<Rom>> {
        todo!("seam: FakeLibrary::list_roms")
    }
    fn downloaded_ids(&self, roms: &[Rom]) -> BTreeSet<i64> {
        todo!("seam: downloaded_ids {}", roms.len())
    }
    /// "snes" -> "Super Nintendo", "gba" -> "Game Boy Advance", else the slug.
    fn platform_name(&self, slug: &str) -> String {
        todo!("seam: platform_name {slug}")
    }
    fn cover_bytes(&self, rom: &Rom) -> ServiceResult<Option<Vec<u8>>> {
        todo!("seam: cover_bytes {}", rom.id)
    }
    /// `romm_url = "http://romm.test/rom/<id>"`, `local_dir` = `/tmp/romhop-fake/roms/<slug>` when downloaded.
    fn rom_detail(&self, rom: &Rom) -> ServiceResult<RomDetail> {
        todo!("seam: rom_detail {}", rom.id)
    }
}

/// Every item reports two `Progress` events (half, full) of `item_bytes` at 1 MiB/s.
pub struct FakeDownloads {
    pub item_bytes: u64,
    /// These ids emit `ItemFailed` instead of finishing.
    pub fail_ids: Mutex<BTreeSet<i64>>,
    /// Rom ids of every `download` call.
    pub calls: Mutex<Vec<Vec<i64>>>,
}

impl Default for FakeDownloads {
    fn default() -> Self {
        todo!("seam: FakeDownloads::default (item_bytes 2 MiB)")
    }
}

impl DownloadService for FakeDownloads {
    /// Checks `cancel` before each item; once set, emits `BatchFinished { cancelled: true }`.
    fn download(&self, roms: Vec<Rom>, events: &EventSink, cancel: &CancelToken) -> DownloadSummary {
        todo!("seam: FakeDownloads::download {} {events:?} {cancel:?}", roms.len())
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
}

impl FakeSettings {
    pub fn new(settings: Settings, token: Option<&str>) -> Self {
        todo!("seam: FakeSettings::new {settings:?} {token:?}")
    }
}

impl SettingsService for FakeSettings {
    fn load(&self) -> Settings {
        todo!("seam: load")
    }
    fn save(&self, settings: &Settings) -> ServiceResult<()> {
        todo!("seam: save {settings:?}")
    }
    fn has_token(&self) -> bool {
        todo!("seam: has_token")
    }
    fn set_token(&self, token: &str) -> ServiceResult<()> {
        todo!("seam: set_token {token}")
    }
    /// Fails with "Connection failed" unless `ping_ok`.
    fn test_connection(&self, url: &str, token: &str) -> ServiceResult<()> {
        todo!("seam: test_connection {url} {token}")
    }
    fn detect_retroarch(&self) -> Option<RetroarchDetect> {
        todo!("seam: detect_retroarch")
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
        todo!("seam: FakeSync::run {events:?} {cancel:?}")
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
        rom_ids: &[i64],
        resolve: &(dyn Fn(&PullConflict) -> ConflictChoice + Sync),
        events: &EventSink,
    ) -> ServiceResult<PullSummary> {
        let _ = resolve;
        todo!("seam: FakePull::pull {rom_ids:?} {events:?}")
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
        todo!("seam: candidates")
    }
    fn upload(&self, games: Vec<UploadCandidate>, events: &EventSink, cancel: &CancelToken) -> ServiceResult<()> {
        todo!("seam: FakeUpload::upload {} {events:?} {cancel:?}", games.len())
    }
    fn interrupted_session(&self) -> Option<String> {
        todo!("seam: interrupted_session")
    }
}

#[derive(Default)]
pub struct FakeScan {
    pub summary: ScanSummary,
    pub calls: AtomicUsize,
}

impl ScanService for FakeScan {
    fn scan(&self) -> ServiceResult<ScanSummary> {
        todo!("seam: FakeScan::scan")
    }
}

#[derive(Default)]
pub struct FakeUpdate {
    pub available: Mutex<Option<UpdateInfo>>,
    pub installs: AtomicUsize,
    pub restarts: AtomicUsize,
}

impl UpdateService for FakeUpdate {
    /// Ignores prereleases unless `include_prereleases`.
    fn check(&self, include_prereleases: bool) -> ServiceResult<Option<UpdateInfo>> {
        todo!("seam: check {include_prereleases}")
    }
    /// Emits `Downloading { 50 }`, `Downloading { 100 }`, `ReadyToRestart`.
    fn install(&self, info: &UpdateInfo, events: &EventSink) -> ServiceResult<()> {
        todo!("seam: install {info:?} {events:?}")
    }
    fn restart(&self) -> ServiceResult<()> {
        todo!("seam: restart")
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
        todo!("seam: Fakes::new")
    }
    /// Like `new` but unconfigured: default settings, no token (wizard auto-launches).
    pub fn unconfigured() -> Self {
        todo!("seam: Fakes::unconfigured")
    }
    pub fn services(&self) -> AppServices {
        todo!("seam: Fakes::services")
    }
}

impl Default for Fakes {
    fn default() -> Self {
        Self::new()
    }
}

