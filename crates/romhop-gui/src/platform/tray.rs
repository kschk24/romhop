//! Tray icon, shared by Linux and Windows; `os` runs its thread.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use romhop_ui_model::EventSink;
use romhop_ui_model::vm::sync::StatusClass;
use romhop_ui_model::vm::tray::{TrayAction, TrayEntry, action_events};
use tray_icon::menu::MenuItem;
use tray_icon::{TrayIcon, TrayIconBuilder};

use super::{PlatformError, PlatformResult, Tray, os};

const ICON_SIZE: u32 = 32;

/// Disc artwork per sync state (sources: `docs/design/tray_*.svg`).
fn icon_svg(status: StatusClass) -> String {
    const OFF: &str = include_str!("../../assets/tray/tray_white.svg");
    const OK: &str = include_str!("../../assets/tray/tray_green.svg");
    const BUSY: &str = include_str!("../../assets/tray/tray_orange.svg");
    match status {
        StatusClass::Off => OFF.to_owned(),
        StatusClass::Ok => OK.to_owned(),
        StatusClass::Busy => BUSY.to_owned(),
        // No error artwork: the orange disc with its gradient recolored.
        StatusClass::Error => BUSY.replace("#ffbc0d", "#ed4245"),
    }
}

/// `ICON_SIZE` square RGBA with straight (not premultiplied) alpha, as `tray_icon` expects.
fn icon_rgba(status: StatusClass) -> Vec<u8> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_str(&icon_svg(status), &usvg::Options::default()).expect("static svg");
    let mut pixmap = tiny_skia::Pixmap::new(ICON_SIZE, ICON_SIZE).expect("non-zero size");
    let scale = ICON_SIZE as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

fn icon(status: StatusClass) -> tray_icon::Icon {
    tray_icon::Icon::from_rgba(icon_rgba(status), ICON_SIZE, ICON_SIZE).expect("static icon")
}

enum TrayMsg {
    Status(StatusClass),
    Tooltip(String),
    Menu(Vec<TrayEntry>),
}

struct TrayHandle {
    tx: Option<mpsc::Sender<TrayMsg>>,
    waker: os::Waker,
    sync_running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl TrayHandle {
    fn send(&self, msg: TrayMsg) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(msg);
            os::wake(self.waker);
        }
    }
}

impl Tray for TrayHandle {
    fn set_status(&self, status: StatusClass) {
        self.send(TrayMsg::Status(status));
    }
    fn set_tooltip(&self, text: &str) {
        self.send(TrayMsg::Tooltip(text.to_owned()));
    }
    fn set_menu(&self, entries: &[TrayEntry], sync_running: bool) {
        self.sync_running.store(sync_running, Ordering::SeqCst);
        self.send(TrayMsg::Menu(entries.to_vec()));
    }
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        self.tx = None;
        os::wake(self.waker);
        // Windows keeps showing the icon of a process that ended without removing it.
        if cfg!(windows)
            && let Some(thread) = self.thread.take()
        {
            let _ = thread.join();
        }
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

/// The menu plus its disabled first line, which repeats the hover tooltip (download progress, sync
/// state) and is updated in place via `set_text`.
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

/// The icon and its menu; stays on the tray thread.
struct Icon {
    tray: TrayIcon,
    status_item: MenuItem,
    status_text: String,
}

impl Icon {
    fn new() -> Result<Self, String> {
        let (menu, status_item) = build_menu(&[], "romhop").map_err(|e| e.to_string())?;
        // Linux shows the title as the tooltip's heading. Windows has no title.
        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_title("romhop")
            .with_icon(icon(StatusClass::Off));
        if cfg!(windows) {
            builder = builder.with_tooltip("romhop");
        }
        Ok(Self {
            tray: builder.build().map_err(|e| e.to_string())?,
            status_item,
            status_text: "romhop".into(),
        })
    }

    fn apply(&mut self, msg: TrayMsg) {
        match msg {
            TrayMsg::Status(s) => {
                let _ = self.tray.set_icon(Some(icon(s)));
            }
            TrayMsg::Tooltip(t) => {
                let body = match cfg!(windows) {
                    true => &t,
                    false => t.strip_prefix("romhop: ").unwrap_or(&t),
                };
                let _ = self.tray.set_tooltip(Some(body));
                self.status_item.set_text(&t);
                self.status_text = t;
            }
            TrayMsg::Menu(entries) => {
                if let Ok((m, item)) = build_menu(&entries, &self.status_text) {
                    self.status_item = item;
                    self.tray.set_menu(Some(Box::new(m)));
                }
            }
        }
    }
}

/// tray-icon lives on its own thread; status, tooltip and menu changes go there over a channel,
/// menu clicks come back as the events of `vm::tray::action_events`.
pub(super) fn start(events: EventSink) -> PlatformResult<Box<dyn Tray>> {
    let (tx, rx) = mpsc::channel::<TrayMsg>();
    let sync_running = Arc::new(AtomicBool::new(false));
    let (ready_tx, ready_rx) = mpsc::channel::<Result<os::Waker, String>>();
    let thread = std::thread::spawn(move || {
        let mut icon = match Icon::new() {
            Ok(icon) => icon,
            Err(e) => {
                let _ = ready_tx.send(Err(e));
                return;
            }
        };
        let _ = ready_tx.send(Ok(os::waker()));
        // Ends, removing the icon, once the `TrayHandle` is dropped.
        os::run_tray(rx, |msg| icon.apply(msg));
    });
    #[cfg(windows)]
    {
        let events = events.clone();
        std::thread::spawn(move || {
            use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};
            while let Ok(event) = TrayIconEvent::receiver().recv() {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    events.emit(romhop_ui_model::AppEvent::ShowWindow);
                }
            }
        });
    }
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
        Ok(Ok(waker)) => Ok(Box::new(TrayHandle {
            tx: Some(tx),
            waker,
            sync_running,
            thread: Some(thread),
        })),
        Ok(Err(e)) => Err(PlatformError::Other(e)),
        Err(_) => Err(PlatformError::Other("tray did not start".into())),
    }
}

#[cfg(test)]
mod icon_tests {
    use super::{ICON_SIZE, StatusClass, icon_rgba};

    const ALL: [StatusClass; 4] = [StatusClass::Off, StatusClass::Ok, StatusClass::Busy, StatusClass::Error];

    fn alpha(rgba: &[u8], x: u32, y: u32) -> u8 {
        rgba[((y * ICON_SIZE + x) * 4 + 3) as usize]
    }

    #[test]
    fn icon_is_a_disc_with_a_hole() {
        for status in ALL {
            let rgba = icon_rgba(status);
            assert_eq!(alpha(&rgba, 0, 0), 0, "corner {status:?}");
            assert_eq!(alpha(&rgba, 16, 16), 0, "hole {status:?}");
            assert_eq!(alpha(&rgba, 16, 6), 0xff, "ring {status:?}");
        }
    }

    #[test]
    fn every_status_looks_different() {
        for (i, a) in ALL.iter().enumerate() {
            for b in &ALL[i + 1..] {
                assert_ne!(icon_rgba(*a), icon_rgba(*b), "{a:?} vs {b:?}");
            }
        }
    }
}
