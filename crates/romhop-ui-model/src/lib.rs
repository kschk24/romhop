//! romhop GUI model: service traits (one per domain), typed events, in-memory fakes and per-screen
//! view-models. No gpui here (spec §11): everything in this crate is testable without a window.
//!
//! Rules every screen follows:
//! - Service calls are blocking. The GUI runs them on GPUI's background executor
//!   (`romhop_gui::run_bg`), never on the UI thread.
//! - Progress and state changes arrive as [`AppEvent`]s through an [`EventSink`]; the shell drains
//!   the matching [`EventReceiver`] and hands each event to every screen's `on_event`.
//! - View-models (`vm::*`) hold the screen's state and rules; GPUI views only render them.
pub mod events;
pub mod fakes;
pub mod real;
pub mod services;

pub mod vm {
    pub mod activity;
    pub mod busy;
    pub mod conflict;
    pub mod connection;
    pub mod detail;
    pub mod download;
    pub mod downloads;
    pub mod failure;
    pub mod gallery;
    pub mod layout;
    pub mod menu;
    pub mod motion;
    pub mod notify;
    pub mod remove;
    pub mod scan;
    pub mod scroll;
    pub mod selection;
    pub mod settings;
    pub mod svg_path;
    pub mod sync;
    pub mod toast;
    pub mod tray;
    pub mod update;
    pub mod upload;
    pub mod whats_new;
    pub mod wizard;
}

pub use events::*;
pub use services::*;

pub use romhop_core::config::{CATEGORY_ORDER, FieldSpec, RomsRootIssue, Settings};
pub use romhop_core::connect::LoginMissing;
pub use romhop_core::download_manager::{
    Current, DownloadsState, EntryId, Finished, Halt, Outcome, Phase, Problem, QueueEntry, QueuedGame, Remaining,
    RunCounts, SpeedView,
};
pub use romhop_core::error::Error;
pub use romhop_core::paths::thumbs_dir;
pub use romhop_core::{CancelToken, Rom};

/// Compact human-readable size, as Python `main_window._human_size`: `"512 B"`, `"1.5 KB"`, `"3.2 GB"`
/// (bytes with no decimals, larger units with one; base 1024; TB is the largest unit).
/// Shared by the download bar, upload dialog and detail panel.
pub fn human_size(num_bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = num_bytes as f64;
    for (i, unit) in UNITS.iter().enumerate() {
        if value < 1024.0 || i == UNITS.len() - 1 {
            return if i == 0 {
                format!("{value:.0} {unit}")
            } else {
                format!("{value:.1} {unit}")
            };
        }
        value /= 1024.0;
    }
    unreachable!()
}

/// Transfer speed: `human_size(bytes_per_sec) + "/s"`, e.g. `"1.2 MB/s"`. Negative/NaN -> `"0 B/s"`.
pub fn human_speed(bytes_per_sec: f64) -> String {
    let b = if bytes_per_sec.is_finite() && bytes_per_sec > 0.0 {
        bytes_per_sec as u64
    } else {
        0
    };
    format!("{}/s", human_size(b))
}
