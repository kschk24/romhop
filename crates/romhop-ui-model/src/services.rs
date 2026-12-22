//! One blocking trait per domain (spec §11). Real impls wrap romhop-core; [`crate::fakes`] holds
//! in-memory impls for tests and the smoke run. All traits are `Send + Sync` so the GUI can call
//! them from GPUI's background executor through an `Arc`.
use std::collections::BTreeSet;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use romhop_core::config::Settings;
use romhop_core::{CancelToken, Rom};

use crate::events::EventSink;
use crate::vm::conflict::{ConflictChoice, PullConflict};

/// Error a service hands to the GUI: already a user-facing message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceError(pub String);

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ServiceError {}

impl From<romhop_core::Error> for ServiceError {
    fn from(e: romhop_core::Error) -> Self {
        ServiceError(crate::vm::failure::describe(&e))
    }
}

pub type ServiceResult<T> = Result<T, ServiceError>;

/// Extra fields for the detail panel (fetched on focus, may be slow).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RomDetail {
    pub summary: Option<String>,
    pub release_year: Option<i32>,
    pub genres: Vec<String>,
    pub size_bytes: Option<u64>,
    /// Web page of this rom in RomM ("Open in RomM").
    pub romm_url: String,
    /// Local game folder when downloaded ("Open folder").
    pub local_dir: Option<PathBuf>,
}

pub use romhop_core::remove_local::RemoveSummary;

pub trait LibraryService: Send + Sync {
    /// Delete local files + mapping-cache entry of each rom; saves/states only if `delete_saves`.
    /// Emits nothing; the caller emits `AppEvent::LocalRemoved`.
    fn remove_local(&self, roms: &[Rom], delete_saves: bool) -> ServiceResult<RemoveSummary>;
    /// All roms of the server (paginated by the impl).
    fn list_roms(&self) -> ServiceResult<Vec<Rom>>;
    /// The list of the last successful `list_roms` of this server, without asking it.
    fn cached_roms(&self) -> Option<Vec<Rom>> {
        None
    }
    /// Ids of `roms` already present under `roms_root`.
    fn downloaded_ids(&self, roms: &[Rom]) -> BTreeSet<i64>;
    /// Display name of a RomM platform slug (shared `PlatformNames` cache).
    fn platform_name(&self, slug: &str) -> String;
    /// Small cover bytes (`path_cover_small`, on-disk cached). `Ok(None)` = rom has no cover.
    /// Decode/downscale is the GUI's job (`romhop_gui::covers`).
    fn cover_bytes(&self, rom: &Rom) -> ServiceResult<Option<Vec<u8>>>;
    fn rom_detail(&self, rom: &Rom) -> ServiceResult<RomDetail>;
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadSummary {
    pub completed: usize,
    /// Already local: mapped for save sync, nothing downloaded.
    pub skipped: usize,
    pub failed: usize,
    pub cancelled: bool,
}

/// Persistent download queue state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QueueSnapshot {
    pub pending: usize,
    pub update_queued: bool,
}

pub trait DownloadService: Send + Sync {
    /// Add roms to the persisted queue (emits `QueueEvent::Changed`). Does not start running.
    fn enqueue(&self, roms: Vec<Rom>, events: &EventSink);
    /// Add an update barrier behind everything queued (no-op if one exists). Emits `QueueEvent::Changed`.
    fn enqueue_update(&self, events: &EventSink);
    /// Drain the persisted queue (blocks), one batch at a time: `AppEvent::Download(..)` for every step
    /// (`BatchStarted` first, `BatchFinished` last, also on cancel) plus `ActivityKind::DownloadDone` per
    /// finished game (an already-local game counts as skipped: `ItemFinished` + an activity line). The rate
    /// limit is read live from settings by the impl. At startup the download bar calls it when `queue_snapshot().pending > 0`
    /// (emits `QueueEvent::Restored` first). Stops at an update barrier with `QueueEvent::UpdateBarrierReached`
    /// (the barrier is removed from the queue before the event). `cancel` stops the whole run.
    fn run_queue(&self, events: &EventSink, cancel: &CancelToken) -> DownloadSummary;
    fn queue_snapshot(&self) -> QueueSnapshot;
    /// Cancel one game (`None` = the front of the queue, i.e. the running one): it leaves the queue and the
    /// run moves on to the next entry. Emits `QueueEvent::Changed`.
    fn cancel_item(&self, rom_id: Option<i64>, events: &EventSink);
    /// Drop every queued item (Cancel all); emits `QueueEvent::Changed`.
    fn clear_queue(&self, events: &EventSink);
}

/// RetroArch install found on this machine (wizard pre-fills saves/states dirs).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RetroarchDetect {
    pub saves_dir: PathBuf,
    pub states_dir: PathBuf,
}

pub trait SettingsService: Send + Sync {
    fn load(&self) -> Settings;
    /// Write `settings.ini` (never contains the token).
    fn save(&self, settings: &Settings) -> ServiceResult<()>;
    /// A token is stored in the keyring.
    fn has_token(&self) -> bool;
    /// Save URL and token as one operation (core `save_connection`): the token goes to the keyring first,
    /// a failure leaves `settings.ini` untouched. `None` keeps the stored token. Live: running clients pick it up.
    fn save_connection(&self, settings: &Settings, token: Option<&str>) -> ServiceResult<()>;
    /// Ping RomM with these credentials (wizard "Test"; `""` token = use the stored one).
    fn test_connection(&self, url: &str, token: &str) -> ServiceResult<()>;
    fn detect_retroarch(&self) -> Option<RetroarchDetect>;
    /// ROMs folder from ES-DE (`romhop_core::esde_cfg`), `None` when ES-DE is not installed. Wizard/Settings
    /// pre-fill `roms_root` with it only while that is unset.
    fn detect_roms_root(&self) -> Option<PathBuf>;
    /// Whether "What's new" should open by itself (`romhop_core::whats_new`). Ask at startup, before
    /// anything saves settings.
    fn whats_new_due(&self) -> bool;
    /// The changelog was shown for the running version.
    fn mark_whats_new_seen(&self);
    /// Folder of the diagnostic log, created if missing.
    fn log_dir(&self) -> PathBuf;
    /// Zip the log files to `dest`.
    fn export_logs(&self, dest: &std::path::Path) -> ServiceResult<()>;
}

pub trait SyncService: Send + Sync {
    /// Watch saves/states and push files that change while watching (nothing at startup) until `cancel` is set. Emits
    /// `SyncEvent::State(Watching)` once watching, `Pushed`/`Failed`/`Ambiguous` per file,
    /// `Stopped { error }` at the end, and `ActivityKind::SyncPush` per push. Blocks.
    fn run(&self, events: &EventSink, cancel: &CancelToken);
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PullSummary {
    pub written: usize,
    pub skipped: usize,
    pub kept: usize,
    pub failed: usize,
    pub missing: usize,
}

pub trait PullService: Send + Sync {
    /// Pull saves and states of `rom_ids`. For each differing local file `resolve` is called
    /// (from this background thread; it may block until the user answers).
    fn pull(
        &self,
        rom_ids: &[i64],
        resolve: &(dyn Fn(&PullConflict) -> ConflictChoice + Sync),
        events: &EventSink,
    ) -> ServiceResult<PullSummary>;
}

/// One local game offered in the upload dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadCandidate {
    pub game_name: String,
    /// RomM platform slug (filter key).
    pub platform_slug: String,
    pub platform_name: String,
    /// Already in RomM: shown disabled.
    pub already_uploaded: bool,
}

pub trait UploadService: Send + Sync {
    fn candidates(&self) -> ServiceResult<Vec<UploadCandidate>>;
    /// Upload sequentially, emitting `AppEvent::Upload(..)` and `ActivityKind::UploadDone`. Blocks.
    fn upload(&self, games: Vec<UploadCandidate>, events: &EventSink, cancel: &CancelToken) -> ServiceResult<()>;
    /// An earlier upload session crashed mid-way: message for the crash-safe notice, `None` if clean.
    fn interrupted_session(&self) -> Option<String>;
}

/// A local game the scan could not match to a RomM rom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmatchedGame {
    pub game_name: String,
    /// ES-DE system dir the game lives in.
    pub system: String,
    /// RomM platform slug when known, else `system`.
    pub platform_slug: String,
}

impl From<&UnmatchedGame> for UploadCandidate {
    /// Feeds the upload path (`UploadService::upload`).
    fn from(g: &UnmatchedGame) -> Self {
        UploadCandidate {
            game_name: g.game_name.clone(),
            platform_slug: g.platform_slug.clone(),
            platform_name: g.system.clone(),
            already_uploaded: false,
        }
    }
}

/// Result of a local-library scan (seeds the mapping cache).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanSummary {
    pub matched: usize,
    /// Local games without a RomM match.
    pub unmatched: Vec<UnmatchedGame>,
    pub collisions: usize,
}

pub trait ScanService: Send + Sync {
    fn scan(&self) -> ServiceResult<ScanSummary>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub prerelease: bool,
    pub notes_url: String,
}

pub trait UpdateService: Send + Sync {
    /// `Ok(None)` = up to date.
    fn check(&self, include_prereleases: bool) -> ServiceResult<Option<UpdateInfo>>;
    /// Download + verify + stage the installer, emitting `UpdateEvent::Downloading`/`ReadyToRestart`/`Failed`.
    fn install(&self, info: &UpdateInfo, events: &EventSink) -> ServiceResult<()>;
    /// Run the staged installer and reopen the app once this process ends; the caller then quits.
    fn restart(&self) -> ServiceResult<()>;
    /// "Later": run a still staged installer on a full quit (closing to the tray is not one).
    fn apply_on_quit(&self);
}

/// Every service, injected at app start (folds in TASK-062). Cheap to clone.
#[derive(Clone)]
pub struct AppServices {
    pub library: Arc<dyn LibraryService>,
    pub downloads: Arc<dyn DownloadService>,
    pub settings: Arc<dyn SettingsService>,
    pub sync: Arc<dyn SyncService>,
    pub pull: Arc<dyn PullService>,
    pub upload: Arc<dyn UploadService>,
    pub scan: Arc<dyn ScanService>,
    pub update: Arc<dyn UpdateService>,
}
