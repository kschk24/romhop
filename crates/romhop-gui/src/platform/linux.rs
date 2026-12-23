//! Linux side of [`Platform`].
use std::ffi::OsStr;
use std::io::Write;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::path::Path;
use std::sync::mpsc;

use romhop_ui_model::vm::notify::Notification;
use romhop_ui_model::{AppEvent, EventSink};

use super::{Platform, PlatformError, PlatformResult, Tray, autostart_linux};

/// Linux: abstract unix socket lock, tray-icon (ksni) on its own thread, XDG autostart
/// (`autostart_linux`), `xdg-open`, `notify-send` (`crate::notify`).
pub struct SystemPlatform;

impl Platform for SystemPlatform {
    fn single_instance(&self, events: EventSink) -> PlatformResult<bool> {
        single_instance(events)
    }
    fn tray(&self, events: EventSink) -> PlatformResult<Box<dyn Tray>> {
        super::tray::start(events)
    }
    /// Delegates to `autostart_linux::is_enabled(&autostart_linux::autostart_dir())`.
    fn autostart_enabled(&self) -> PlatformResult<bool> {
        Ok(autostart_linux::is_enabled(&autostart_linux::autostart_dir()))
    }
    /// Delegates to `autostart_linux::set_enabled(dir, enabled, current_exe)`.
    fn set_autostart(&self, enabled: bool) -> PlatformResult<()> {
        let exe = std::env::current_exe()?;
        Ok(autostart_linux::set_enabled(
            &autostart_linux::autostart_dir(),
            enabled,
            &exe,
        )?)
    }
    fn open_url(&self, url: &str) -> PlatformResult<()> {
        xdg_open(url.as_ref())
    }
    fn open_folder(&self, path: &Path) -> PlatformResult<()> {
        xdg_open(path.as_os_str())
    }
    fn notify(&self, n: &Notification) -> PlatformResult<()> {
        Ok(crate::notify::send(n)?)
    }
    /// KDE: animation speed "instant" in kdeglobals. Elsewhere: the GNOME `enable-animations` key.
    fn reduced_motion(&self) -> bool {
        reduced_motion()
    }
}

/// `AnimationDurationFactor=0` in the `[KDE]` group of a kdeglobals file.
pub fn kde_animations_off(kdeglobals: &str) -> bool {
    let mut in_kde = false;
    for line in kdeglobals.lines().map(str::trim) {
        if line.starts_with('[') {
            in_kde = line == "[KDE]";
        } else if in_kde && let Some(v) = line.strip_prefix("AnimationDurationFactor=") {
            return v.trim().parse::<f32>() == Ok(0.);
        }
    }
    false
}

fn reduced_motion() -> bool {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if desktop.split(':').any(|d| d == "KDE") {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")));
        return config
            .and_then(|c| std::fs::read_to_string(c.join("kdeglobals")).ok())
            .is_some_and(|s| kde_animations_off(&s));
    }
    std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "enable-animations"])
        .output()
        .is_ok_and(|o| o.stdout.starts_with(b"false"))
}

/// Abstract socket (no file to clean up), per user.
fn lock_addr() -> std::io::Result<SocketAddr> {
    let user = std::env::var("USER").unwrap_or_default();
    SocketAddr::from_abstract_name(format!("romhop-gui-{user}").as_bytes())
}

fn single_instance(events: EventSink) -> PlatformResult<bool> {
    let addr = lock_addr()?;
    match UnixListener::bind_addr(&addr) {
        Ok(listener) => {
            std::thread::spawn(move || {
                for conn in listener.incoming() {
                    if conn.is_ok() {
                        events.emit(AppEvent::ShowWindow);
                    }
                }
            });
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            let mut s = UnixStream::connect_addr(&addr)?;
            let _ = s.write_all(b"show");
            Ok(false)
        }
        Err(e) => Err(e.into()),
    }
}

fn xdg_open(target: &OsStr) -> PlatformResult<()> {
    // Blocking: callers run this off the UI thread (`DetailPanel::platform_call`).
    let status = std::process::Command::new("xdg-open").arg(target).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(PlatformError::Other(format!(
            "xdg-open failed ({status}) for {}",
            target.to_string_lossy()
        )))
    }
}

/// The tray library brings its own loop, so the tray thread only waits for messages.
#[derive(Clone, Copy)]
pub(super) struct Waker;
pub(super) fn waker() -> Waker {
    Waker
}

pub(super) fn wake(_: Waker) {}

pub(super) fn run_tray<T>(messages: mpsc::Receiver<T>, mut apply: impl FnMut(T)) {
    for msg in messages {
        apply(msg);
    }
}

#[cfg(test)]
mod motion_tests {
    use super::kde_animations_off;

    #[test]
    fn kde_instant_animations_mean_reduced_motion() {
        assert!(kde_animations_off("[KDE]\nAnimationDurationFactor=0\n"));
        assert!(!kde_animations_off("[KDE]\nAnimationDurationFactor=0.5\n"));
        assert!(!kde_animations_off("[General]\nAnimationDurationFactor=0\n"));
        assert!(!kde_animations_off(""));
    }
}
