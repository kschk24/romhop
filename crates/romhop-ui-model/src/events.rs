//! Typed events. Services emit them from background threads through an [`EventSink`]; the shell
//! drains the [`EventReceiver`] on the UI thread and passes `&AppEvent` to every screen.
//! Screens also emit events (e.g. `SelectionChanged`) to talk to each other without direct references.
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::SystemTime;

use romhop_core::Rom;
use romhop_core::config::Settings;

use crate::services::{ScanSummary, UpdateInfo};
use crate::vm::conflict::ConflictRequest;

/// Everything that crosses between services, screens and the shell.
/// Moved by value through a channel a few times per second: variant size does not matter.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum AppEvent {
    Download(DownloadEvent),
    Sync(SyncEvent),
    Upload(UploadEvent),
    Update(UpdateEvent),
    /// User-visible activity line: toasts, activity log, desktop notifications.
    Activity(ActivityEvent),
    /// Library (re)loaded: the gallery and download bar refresh.
    LibraryLoaded {
        roms: Vec<Rom>,
        downloaded: Vec<i64>,
    },
    /// Gallery selection changed (spans all platforms). Download bar keeps the latest.
    SelectionChanged(Vec<Rom>),
    /// One game focused in the gallery (click on a tile): the detail panel shows it.
    RomFocused(Rom),
    /// Start a download batch (from the download bar or the detail panel).
    DownloadRequested(Vec<Rom>),
    /// Pull saves/states for these rom ids (detail panel action).
    PullRequested(Vec<i64>),
    /// Settings were saved; every screen re-reads what it uses (live apply, no restart).
    SettingsSaved(Box<Settings>),
    /// Ask the shell to show a dialog on top of the current screen.
    OpenDialog(DialogRequest),
    /// Close the current dialog.
    CloseDialog,
    /// Navigate the main area.
    Navigate(Route),
    /// Tray "Show window" or a second instance started: raise/reopen the window.
    ShowWindow,
    /// The window was shown (opened or raised) or closed to the tray. The lamp pauses polling while hidden.
    WindowVisible(bool),
    /// Tray "Quit": real exit (the window close button only hides to tray).
    Quit,
    /// RomM reachability changed (connection lamp). Emitted by the lamp view after each check.
    Connection(ConnectionState),
    /// Ask the lamp to re-check now (after settings save / wizard finish / library load failure / Retry).
    ConnectionCheckRequested,
    /// Settings "Check for updates": run the update check now and report the outcome (banner or toast).
    UpdateCheckRequested,
    /// A long operation started (`active`) or ended. Emitted by whoever runs it: the gallery around
    /// `list_roms` (`LoadingLibrary`), the Settings scan button and the wizard scan (`Scanning`).
    Busy {
        kind: BusyKind,
        active: bool,
    },
    /// Download queue changed (see [`QueueEvent`]).
    Queue(QueueEvent),
    /// `list_roms` failed (message already user-facing). The lamp re-checks, the gallery shows it.
    LibraryFailed(String),
    /// Tray or bottom bar asks sync to start (`true`) or stop (`false`); `SyncIndicator` handles it
    /// through the same path as its toggle (logs activity).
    SyncToggleRequested(bool),
    /// These rom ids were removed from the local library: gallery clears the ribbon, detail refreshes.
    LocalRemoved(Vec<i64>),
}

/// RomM reachability for the connection lamp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionState {
    Unknown,
    Checking,
    Ok,
    /// User-facing reason.
    Error(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusyKind {
    LoadingLibrary,
    Scanning,
}

/// Persistent download queue (TASK-072.26). The queue lives in core; the real `DownloadService` emits these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueEvent {
    /// Queue length changed. `pending` counts roms, `update_queued` = an update barrier is in it.
    Changed { pending: usize, update_queued: bool },
    /// Items restored from disk after a restart and auto-resumed (toast "Resumed N queued downloads").
    Restored { count: usize },
    /// The runner reached the update barrier and stopped: the update banner starts the install now
    /// (`UpdateService::install` then `restart`). Items behind the barrier stay persisted and run after restart.
    UpdateBarrierReached,
}

/// Main-area screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Library,
    Settings,
    ActivityLog,
}

/// Dialogs the shell's dialog host can show.
#[derive(Debug)]
pub enum DialogRequest {
    Wizard,
    Upload,
    ScanResult(ScanSummary),
    /// Pull hit a differing local file; answer through the request's reply channel.
    Conflict(ConflictRequest),
    /// Remove these downloaded roms from the local library (TASK-074).
    Remove(Vec<Rom>),
    /// The changelog.
    WhatsNew,
}

/// Download batch progress. One batch at a time, items run sequentially.
#[derive(Debug, Clone, PartialEq)]
pub enum DownloadEvent {
    BatchStarted {
        total: usize,
    },
    /// `index` is 1-based.
    ItemStarted {
        rom_id: i64,
        name: String,
        index: usize,
        total: usize,
    },
    /// `done`/`total` are bytes of the current item; `bytes_per_sec` is computed by the service.
    Progress {
        rom_id: i64,
        done: u64,
        total: Option<u64>,
        bytes_per_sec: f64,
    },
    ItemFinished {
        rom_id: i64,
        path: PathBuf,
    },
    /// Friendly message (core `friendly_download_error`); the batch goes on.
    ItemFailed {
        rom_id: i64,
        message: String,
    },
    /// Batch over. `cancelled` = user pressed Cancel (whole batch stops).
    /// `completed` = downloaded; `skipped` = already local (mapped for save sync, not downloaded).
    BatchFinished {
        completed: usize,
        skipped: usize,
        failed: usize,
        cancelled: bool,
    },
}

/// Coarse sync state, drives the indicator color and the tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncState {
    /// Sync disabled by the user.
    Off,
    Starting,
    Watching,
    Pushing,
    /// Watch loop ended with an error (not a per-file failure).
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SyncEvent {
    State(SyncState),
    /// `Synced <file_name>`.
    Pushed {
        file_name: String,
    },
    /// One file failed; watching continues.
    Failed {
        path: PathBuf,
        message: String,
    },
    /// Save collides across systems; `candidates` are display names for the "Set a core mapping" hint.
    Ambiguous {
        path: PathBuf,
        candidates: Vec<String>,
    },
    /// Watch loop ended with an error.
    Stopped {
        error: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum UploadEvent {
    BatchStarted {
        total: usize,
    },
    /// `index` is 1-based.
    ItemStarted {
        index: usize,
        total: usize,
        game_name: String,
    },
    /// Bytes of the current game.
    Progress {
        game_name: String,
        sent: u64,
        total: u64,
    },
    /// Activity line from core (`Uploaded <g> (<n> file(s))`, errors...).
    Message {
        is_error: bool,
        message: String,
    },
    BatchFinished {
        cancelled: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum UpdateEvent {
    Checking,
    UpToDate,
    Available(UpdateInfo),
    /// 0..=100
    Downloading {
        percent: u8,
    },
    /// Installer staged; banner offers "Restart now".
    ReadyToRestart,
    Failed(String),
}

/// Python `ActivityKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityKind {
    SyncPush,
    DownloadDone,
    UploadDone,
    SettingsSaved,
    /// Pull of saves/states finished (summary line).
    Pull,
    Error,
}

/// Python `ActivityEvent`: kind + message + UTC timestamp.
#[derive(Debug, Clone, PartialEq)]
pub struct ActivityEvent {
    pub kind: ActivityKind,
    pub message: String,
    pub timestamp: SystemTime,
}

impl ActivityEvent {
    /// Timestamp = now.
    pub fn new(kind: ActivityKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            timestamp: SystemTime::now(),
        }
    }
    pub fn is_error(&self) -> bool {
        self.kind == ActivityKind::Error
    }
}

/// Sending half; clone freely, `Send + Sync`. A send after the receiver is gone is silently dropped.
#[derive(Clone, Debug)]
pub struct EventSink(mpsc::Sender<AppEvent>);

/// Receiving half, owned by the shell (or a test).
#[derive(Debug)]
pub struct EventReceiver(mpsc::Receiver<AppEvent>);

/// New connected sink/receiver pair.
pub fn channel() -> (EventSink, EventReceiver) {
    let (tx, rx) = mpsc::channel();
    (EventSink(tx), EventReceiver(rx))
}

impl EventSink {
    pub fn emit(&self, event: AppEvent) {
        let _ = self.0.send(event);
    }
    /// Shorthand for `emit(AppEvent::Activity(ActivityEvent::new(kind, message)))`.
    pub fn activity(&self, kind: ActivityKind, message: impl Into<String>) {
        self.emit(AppEvent::Activity(ActivityEvent::new(kind, message)));
    }
}

impl EventReceiver {
    /// Every event queued right now, without blocking.
    pub fn drain(&self) -> Vec<AppEvent> {
        self.0.try_iter().collect()
    }
}
