//! Every OS-specific call behind one trait (spec §11).
#[cfg(target_os = "linux")]
pub mod autostart_linux;
#[cfg(target_os = "linux")]
mod linux;
mod tray;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as os;
#[cfg(windows)]
use windows as os;

pub use os::SystemPlatform;

use std::fmt;
use std::path::Path;

use romhop_ui_model::EventSink;
use romhop_ui_model::vm::notify::Notification;
use romhop_ui_model::vm::sync::StatusClass;

#[derive(Debug)]
pub enum PlatformError {
    Unsupported,
    Io(std::io::Error),
    Other(String),
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlatformError::Unsupported => f.write_str("not supported on this platform"),
            PlatformError::Io(e) => write!(f, "{e}"),
            PlatformError::Other(s) => f.write_str(s),
        }
    }
}

impl From<std::io::Error> for PlatformError {
    fn from(e: std::io::Error) -> Self {
        PlatformError::Io(e)
    }
}

pub type PlatformResult<T> = Result<T, PlatformError>;

/// Tray icon handle; menu "Show window" / "Quit" arrive as `AppEvent::ShowWindow` / `AppEvent::Quit`.
pub trait Tray: Send + Sync {
    fn set_status(&self, status: StatusClass);
    /// Hover text (`TrayVm::tooltip`). Default no-op.
    fn set_tooltip(&self, _text: &str) {}
    /// Menu entries (`TrayVm::entries`) and whether sync runs (picks the Start/Stop label and the
    /// `action_events` argument). Default no-op.
    fn set_menu(&self, _entries: &[romhop_ui_model::vm::tray::TrayEntry], _sync_running: bool) {}
}

pub trait Platform: Send + Sync {
    /// `Ok(true)` = we are the primary instance (a later instance makes us emit `ShowWindow`).
    /// `Ok(false)` = another instance runs and was asked to show itself: exit.
    fn single_instance(&self, events: EventSink) -> PlatformResult<bool>;
    /// Start the tray icon. `Err` = no tray available: the shell warns and close quits instead of hiding.
    fn tray(&self, events: EventSink) -> PlatformResult<Box<dyn Tray>>;
    fn autostart_enabled(&self) -> PlatformResult<bool>;
    fn set_autostart(&self, enabled: bool) -> PlatformResult<()>;
    fn open_url(&self, url: &str) -> PlatformResult<()>;
    fn open_folder(&self, path: &Path) -> PlatformResult<()>;
    fn notify(&self, n: &Notification) -> PlatformResult<()>;
    /// Whether the desktop asks for less motion. `false` if that cannot be read.
    fn reduced_motion(&self) -> bool {
        false
    }
}

/// No-op platform for tests and the smoke run: no tray (Err Unsupported), records nothing.
pub struct NullPlatform;

impl Platform for NullPlatform {
    fn single_instance(&self, _: EventSink) -> PlatformResult<bool> {
        Ok(true)
    }
    fn tray(&self, _: EventSink) -> PlatformResult<Box<dyn Tray>> {
        Err(PlatformError::Unsupported)
    }
    fn autostart_enabled(&self) -> PlatformResult<bool> {
        Ok(false)
    }
    fn set_autostart(&self, _: bool) -> PlatformResult<()> {
        Ok(())
    }
    fn open_url(&self, _: &str) -> PlatformResult<()> {
        Ok(())
    }
    fn open_folder(&self, _: &Path) -> PlatformResult<()> {
        Ok(())
    }
    fn notify(&self, _: &Notification) -> PlatformResult<()> {
        Ok(())
    }
}
