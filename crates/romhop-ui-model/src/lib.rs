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
pub mod services;

pub mod vm {
    pub mod activity;
    pub mod conflict;
    pub mod detail;
    pub mod download;
    pub mod gallery;
    pub mod notify;
    pub mod scan;
    pub mod settings;
    pub mod sync;
    pub mod update;
    pub mod upload;
    pub mod wizard;
}

pub use events::*;
pub use services::*;

pub use romhop_core::config::{CATEGORY_ORDER, FieldSpec, Settings};
pub use romhop_core::{CancelToken, Rom};

/// Compact human-readable size, as Python `main_window._human_size`: `"512 B"`, `"1.5 KB"`, `"3.2 GB"`
/// (bytes with no decimals, larger units with one; base 1024; TB is the largest unit).
/// Shared by the download bar, upload dialog and detail panel.
pub fn human_size(num_bytes: u64) -> String {
    todo!("seam: human_size {num_bytes}")
}

/// Transfer speed: `human_size(bytes_per_sec) + "/s"`, e.g. `"1.2 MB/s"`. Negative/NaN -> `"0 B/s"`.
pub fn human_speed(bytes_per_sec: f64) -> String {
    todo!("seam: human_speed {bytes_per_sec}")
}
