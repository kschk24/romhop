//! Every OS-specific call behind one trait (spec §11): Linux impl real, Windows stub = Unsupported.
#[cfg(target_os = "linux")]
pub mod autostart_linux;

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
    /// Hover text (`TrayVm::tooltip`). Default no-op; the Linux tray overrides it.
    fn set_tooltip(&self, _text: &str) {}
    /// Menu entries (`TrayVm::entries`) and whether sync runs (picks the Start/Stop label and the
    /// `action_events` argument). Default no-op; the Linux tray overrides it.
    fn set_menu(&self, _entries: &[romhop_ui_model::vm::tray::TrayEntry], _sync_running: bool) {}
}

pub trait Platform: Send + Sync {
    /// `Ok(true)` = we are the primary instance (a later instance makes us emit `ShowWindow`);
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

/// Linux: abstract unix socket lock, tray-icon on a GTK thread, XDG autostart
/// (`autostart_linux`), `xdg-open`, `notify-send` (`crate::notify`).
pub struct LinuxPlatform;

#[cfg(target_os = "linux")]
impl Platform for LinuxPlatform {
    fn single_instance(&self, events: EventSink) -> PlatformResult<bool> {
        linux::single_instance(events)
    }
    fn tray(&self, events: EventSink) -> PlatformResult<Box<dyn Tray>> {
        linux::tray(events)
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
        linux::xdg_open(url.as_ref())
    }
    fn open_folder(&self, path: &Path) -> PlatformResult<()> {
        linux::xdg_open(path.as_os_str())
    }
    fn notify(&self, n: &Notification) -> PlatformResult<()> {
        Ok(crate::notify::send(n)?)
    }
    /// KDE: animation speed "instant" in kdeglobals. Elsewhere: the GNOME `enable-animations` key.
    fn reduced_motion(&self) -> bool {
        linux::reduced_motion()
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

/// Windows deferred (spec §11): everything Unsupported; single_instance says "primary".
#[cfg(not(target_os = "linux"))]
impl Platform for LinuxPlatform {
    fn single_instance(&self, _: EventSink) -> PlatformResult<bool> {
        Ok(true)
    }
    fn tray(&self, _: EventSink) -> PlatformResult<Box<dyn Tray>> {
        Err(PlatformError::Unsupported)
    }
    fn autostart_enabled(&self) -> PlatformResult<bool> {
        Err(PlatformError::Unsupported)
    }
    fn set_autostart(&self, _: bool) -> PlatformResult<()> {
        Err(PlatformError::Unsupported)
    }
    fn open_url(&self, _: &str) -> PlatformResult<()> {
        Err(PlatformError::Unsupported)
    }
    fn open_folder(&self, _: &Path) -> PlatformResult<()> {
        Err(PlatformError::Unsupported)
    }
    fn notify(&self, _: &Notification) -> PlatformResult<()> {
        Err(PlatformError::Unsupported)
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

#[cfg(target_os = "linux")]
mod linux {
    pub(super) fn reduced_motion() -> bool {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        if desktop.split(':').any(|d| d == "KDE") {
            let config = std::env::var_os("XDG_CONFIG_HOME")
                .map(std::path::PathBuf::from)
                .filter(|p| p.is_absolute())
                .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")));
            return config
                .and_then(|c| std::fs::read_to_string(c.join("kdeglobals")).ok())
                .is_some_and(|s| super::kde_animations_off(&s));
        }
        std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .output()
            .is_ok_and(|o| o.stdout.starts_with(b"false"))
    }

    use std::ffi::OsStr;
    use std::io::Write;
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, mpsc};
    use std::time::Duration;

    use romhop_ui_model::vm::sync::StatusClass;
    use romhop_ui_model::vm::tray::{TrayAction, TrayEntry, action_events};
    use romhop_ui_model::{AppEvent, EventSink};
    use tray_icon::menu::MenuItem;

    use super::{PlatformError, PlatformResult, Tray};

    /// Abstract socket (no file to clean up), per user.
    fn lock_addr() -> std::io::Result<SocketAddr> {
        let user = std::env::var("USER").unwrap_or_default();
        SocketAddr::from_abstract_name(format!("romhop-gui-{user}").as_bytes())
    }

    pub fn single_instance(events: EventSink) -> PlatformResult<bool> {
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

    pub fn xdg_open(target: &OsStr) -> PlatformResult<()> {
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

    fn icon(status: StatusClass) -> tray_icon::Icon {
        let fill: [u8; 4] = match status {
            StatusClass::Off => [0x80, 0x80, 0x80, 0xff],
            StatusClass::Ok => [0x3b, 0xa5, 0x5d, 0xff],
            StatusClass::Busy => [0xfa, 0xa6, 0x1a, 0xff],
            StatusClass::Error => [0xed, 0x42, 0x45, 0xff],
        };
        let mut rgba = Vec::with_capacity(32 * 32 * 4);
        for y in 0..32 {
            for x in 0..32 {
                let edge = x < 3 || y < 3 || x > 28 || y > 28;
                rgba.extend_from_slice(if edge { &[0x58, 0x65, 0xf2, 0xff] } else { &fill });
            }
        }
        tray_icon::Icon::from_rgba(rgba, 32, 32).expect("static icon")
    }

    enum TrayMsg {
        Status(StatusClass),
        Tooltip(String),
        Menu(Vec<TrayEntry>),
    }

    struct GtkTray {
        tx: mpsc::Sender<TrayMsg>,
        sync_running: Arc<AtomicBool>,
    }

    impl Tray for GtkTray {
        fn set_status(&self, status: StatusClass) {
            let _ = self.tx.send(TrayMsg::Status(status));
        }
        fn set_tooltip(&self, text: &str) {
            let _ = self.tx.send(TrayMsg::Tooltip(text.to_owned()));
        }
        fn set_menu(&self, entries: &[TrayEntry], sync_running: bool) {
            self.sync_running.store(sync_running, Ordering::SeqCst);
            let _ = self.tx.send(TrayMsg::Menu(entries.to_vec()));
        }
    }

    const ACTIONS: [(TrayAction, &str); 5] = [
        (TrayAction::ShowLibrary, "library"),
        (TrayAction::ShowSettings, "settings"),
        (TrayAction::ShowActivity, "activity"),
        (TrayAction::ToggleSync, "sync"),
        (TrayAction::Quit, "quit"),
    ];

    fn action_id(action: TrayAction) -> &'static str {
        ACTIONS.iter().find(|(a, _)| *a == action).map_or("", |(_, id)| id)
    }

    fn id_action(id: &str) -> Option<TrayAction> {
        ACTIONS.iter().find(|(_, i)| *i == id).map(|(a, _)| *a)
    }

    /// The menu plus its disabled first line. The AppIndicator backend has no tooltips, so the tooltip
    /// text (download progress, sync state) is shown here and updated in place via `set_text`.
    fn build_menu(
        entries: &[TrayEntry],
        status: &str,
    ) -> Result<(tray_icon::menu::Menu, MenuItem), tray_icon::menu::Error> {
        let menu = tray_icon::menu::Menu::new();
        let status_item = MenuItem::new(status, false, None);
        menu.append(&status_item)?;
        menu.append(&tray_icon::menu::PredefinedMenuItem::separator())?;
        for e in entries {
            menu.append(&MenuItem::with_id(action_id(e.action), &e.label, true, None))?;
        }
        Ok((menu, status_item))
    }

    /// tray-icon lives on its own GTK thread (spike); status, tooltip and menu changes go there over a
    /// channel, menu clicks come back as the events of `vm::tray::action_events`.
    pub fn tray(events: EventSink) -> PlatformResult<Box<dyn Tray>> {
        let (status_tx, status_rx) = mpsc::channel::<TrayMsg>();
        let sync_running = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || {
            if let Err(e) = gtk::init() {
                let _ = ready_tx.send(Err(e.to_string()));
                return;
            }
            let initial = [
                TrayEntry {
                    action: TrayAction::ShowLibrary,
                    label: "Library".into(),
                },
                TrayEntry {
                    action: TrayAction::Quit,
                    label: "Quit".into(),
                },
            ];
            let (menu, mut status_item) = match build_menu(&initial, "romhop") {
                Ok(m) => m,
                Err(e) => {
                    let _ = ready_tx.send(Err(e.to_string()));
                    return;
                }
            };
            let tray = match tray_icon::TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip("romhop")
                .with_icon(icon(StatusClass::Off))
                .build()
            {
                Ok(t) => t,
                Err(e) => {
                    let _ = ready_tx.send(Err(e.to_string()));
                    return;
                }
            };
            let _ = ready_tx.send(Ok(()));
            let mut status_text = String::from("romhop");
            gtk::glib::timeout_add_local(Duration::from_millis(200), move || {
                while let Ok(msg) = status_rx.try_recv() {
                    match msg {
                        TrayMsg::Status(s) => {
                            let _ = tray.set_icon(Some(icon(s)));
                        }
                        TrayMsg::Tooltip(t) => {
                            // Real tooltip where supported (no-op on AppIndicator), menu line everywhere.
                            let _ = tray.set_tooltip(Some(&t));
                            status_item.set_text(&t);
                            status_text = t;
                        }
                        TrayMsg::Menu(entries) => {
                            if let Ok((m, item)) = build_menu(&entries, &status_text) {
                                status_item = item;
                                tray.set_menu(Some(Box::new(m)));
                            }
                        }
                    }
                }
                gtk::glib::ControlFlow::Continue
            });
            gtk::main();
        });
        let running = sync_running.clone();
        std::thread::spawn(move || {
            while let Ok(ev) = tray_icon::menu::MenuEvent::receiver().recv() {
                if let Some(action) = id_action(ev.id.0.as_str()) {
                    for e in action_events(action, running.load(Ordering::SeqCst)) {
                        events.emit(e);
                    }
                }
            }
        });
        match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => Ok(Box::new(GtkTray {
                tx: status_tx,
                sync_running,
            })),
            Ok(Err(e)) => Err(PlatformError::Other(e)),
            Err(_) => Err(PlatformError::Other("tray did not start".into())),
        }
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
