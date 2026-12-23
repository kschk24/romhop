//! romhop GPUI app (spec §6 Phase 2, §7, §11). Depends on `romhop-ui-model` only.
//!
//! Every screen view lives in `screens/<name>.rs` and follows one shape:
//! - `pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self`
//! - `pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>)`: the shell calls it for
//!   every drained event; ignore what you do not use, call `cx.notify()` when state changed.
//! - `impl Render`, styled from `theme::theme(cx)`, controls from `widgets` (`Button`, `Checkbox`, `TextInput`).
//!
//! Blocking service calls go through [`run_bg`]. Screens talk to each other only via `ui.events`.
pub mod covers;
pub mod frame;
#[cfg(target_os = "linux")]
pub mod notify;
pub mod platform;
pub mod screens;
pub mod shell;
pub mod startup;
pub mod theme;
pub mod widgets;
pub mod window_chrome;

use std::sync::Arc;

use gpui::{App, AppContext, Bounds, Context, Global, QuitMode, WindowBounds, WindowHandle, WindowOptions, px, size};
pub use romhop_ui_model as model;
use romhop_ui_model::vm::layout;
use romhop_ui_model::{AppEvent, AppServices, EventReceiver, EventSink};

use crate::shell::Shell;

use crate::platform::{Platform, SystemPlatform, Tray};

/// What every view gets at construction. Cheap to clone.
#[derive(Clone)]
pub struct Ui {
    pub services: AppServices,
    pub events: EventSink,
    pub platform: Arc<dyn Platform>,
}

impl Global for Ui {}

/// Run `work` on GPUI's background executor, then `done` on the UI thread with the result
/// (followed by `cx.notify()`). Dropped silently if the view is gone.
pub fn run_bg<V: 'static, T: Send + 'static>(
    cx: &mut Context<V>,
    work: impl FnOnce() -> T + Send + 'static,
    done: impl FnOnce(&mut V, T, &mut Context<V>) + 'static,
) {
    let task = cx.background_spawn(async move { work() });
    cx.spawn(async move |this, cx| {
        let value = task.await;
        this.update(cx, |view, cx| {
            done(view, value, cx);
            cx.notify();
        })
        .ok();
    })
    .detach();
}

/// Start the GUI (blocks until Quit). `romhop gui` calls this with real services; `--fake` and the
/// smoke test with `Fakes`. Takes the single-instance lock first: a second instance asks the first
/// to show its window and returns at once.
pub fn run(services: AppServices) {
    run_with(services, false);
}

/// [`run`], optionally starting hidden behind the tray (`romhop gui --tray`, what autostart launches).
/// Without a working tray the window is shown anyway: a hidden app would be unreachable.
pub fn run_with(services: AppServices, start_hidden: bool) {
    let (events, rx) = romhop_ui_model::channel();
    let platform: Arc<dyn Platform> = Arc::new(SystemPlatform);
    if let Ok(false) = platform.single_instance(events.clone()) {
        return;
    }
    let tray = match platform.tray(events.clone()) {
        Ok(t) => Some(t),
        Err(e) => {
            eprintln!("romhop: no system tray ({e}); closing the window will quit");
            None
        }
    };
    let update = services.update.clone();
    let ui = Ui {
        services,
        events,
        platform,
    };
    gpui_platform::application().run(move |cx: &mut App| {
        start_with(ui, rx, tray, start_hidden, cx);
    });
    // Reached on a full quit only: an update put off with "Later" installs now.
    update.apply_on_quit();
}

/// App-level state that outlives the window (close-to-tray keeps the shell and its state alive).
pub struct AppState {
    pub shell: gpui::Entity<Shell>,
    pub window: Option<WindowHandle<Shell>>,
}

impl Global for AppState {}

/// Build the shell inside a running GPUI app and open the window. Used by [`run`] and the smoke test.
/// Without a tray the app quits when the window closes; with one it stays (`QuitMode::Explicit`).
pub fn start(ui: Ui, rx: EventReceiver, tray: Option<Box<dyn Tray>>, cx: &mut App) {
    start_with(ui, rx, tray, false, cx);
}

/// [`start`] with `start_hidden`: skip the initial window when a tray exists (the tray shows it later).
pub fn start_with(ui: Ui, rx: EventReceiver, tray: Option<Box<dyn Tray>>, start_hidden: bool, cx: &mut App) {
    cx.set_quit_mode(QuitMode::Explicit);
    theme::load_fonts(cx);
    widgets::focus::bind_keys(cx);
    cx.set_reduce_motion(ui.platform.reduced_motion());
    let s = ui.services.settings.load();
    cx.set_global(theme::Theme::resolve(&s.theme, &s.theme_mode, cx.window_appearance()));
    cx.set_global(ui.clone());
    let has_tray = tray.is_some();
    let shell = cx.new(|cx| Shell::new(ui, rx, tray, cx));
    cx.set_global(AppState { shell, window: None });
    if start_hidden && has_tray {
        cx.global::<Ui>().events.emit(AppEvent::WindowVisible(false));
    } else {
        show_window(cx);
    }
    if has_tray {
        // Close-to-tray: tell the user once that romhop is still running.
        let mut hint = romhop_ui_model::vm::notify::CloseHint::new();
        cx.on_window_closed(move |cx, _| {
            let ui = cx.global::<Ui>().clone();
            ui.events.emit(AppEvent::WindowVisible(false));
            if let Some(n) = hint.on_close(ui.services.settings.load().sync_enabled) {
                cx.background_spawn(async move {
                    let _ = ui.platform.notify(&n);
                })
                .detach();
            }
        })
        .detach();
    } else {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
    }
}

/// Resolve the theme from the saved `theme` + `theme_mode` and the given system appearance.
fn apply_theme(appearance: gpui::WindowAppearance, cx: &mut App) {
    let s = cx.global::<Ui>().services.settings.load();
    cx.set_global(theme::Theme::resolve(&s.theme, &s.theme_mode, appearance));
}

/// Raise the window, or reopen it after close-to-tray.
pub fn show_window(cx: &mut App) {
    let (window, shell) = {
        let s = cx.global::<AppState>();
        (s.window, s.shell.clone())
    };
    if let Some(handle) = window
        && handle.update(cx, |_, window, _| window.activate_window()).is_ok()
    {
        cx.global::<Ui>().events.emit(AppEvent::WindowVisible(true));
        return;
    }
    let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);
    let handle = cx
        .open_window(
            window_chrome::window_options(WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(layout::MIN_W), px(layout::MIN_H))),
                app_id: Some("romhop".into()),
                ..Default::default()
            }),
            |window, cx| {
                // First frame MUST already use the window's real appearance (the app-level
                // value is "light" before any window exists), and follow later OS changes.
                apply_theme(window.appearance(), cx);
                window
                    .observe_window_appearance(|window, cx| {
                        apply_theme(window.appearance(), cx);
                        cx.refresh_windows();
                    })
                    .detach();
                shell
            },
        )
        .expect("open window");
    cx.global_mut::<AppState>().window = Some(handle);
    cx.activate(true);
    cx.global::<Ui>().events.emit(AppEvent::WindowVisible(true));
}
