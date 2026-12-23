//! What the installed program does besides the main window (spec §5 "Startup contract"):
//! `--smoke-exit` and the `--uninstall` dialog.
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    App, AppContext, Bounds, Context, Empty, IntoElement, KeyBinding, Render, SharedString, TitlebarOptions, Window,
    WindowBounds, WindowOptions, actions, div, prelude::*, px, size,
};

use crate::theme::{self, Theme, text_root, theme};
use crate::widgets::{self, Button};

/// Deletes the installed app; `true` also deletes settings and cache.
pub type Remove = Rc<dyn Fn(bool) -> Result<(), String>>;

/// Start the GUI stack (display, graphics adapter, fonts, one window) and quit again.
pub fn smoke() -> Result<(), String> {
    launch(|cx| {
        open(cx, "romhop", size(px(200.), px(100.)), |_| Empty)?;
        quit_from_loop(cx);
        Ok(())
    })
}

/// Ask what to delete, run `remove`, confirm the result. Blocks until the window is closed.
/// `Ok(None)` = cancelled, `Ok(Some(..))` = what `remove` returned, `Err` = no window could open
/// (`remove` did not run).
pub fn uninstall_dialog(family: String, mode: String, remove: Remove) -> Result<Option<Result<(), String>>, String> {
    let done: Rc<RefCell<Option<Result<(), String>>>> = Rc::default();
    let result = done.clone();
    launch(move |cx| {
        widgets::focus::bind_keys(cx);
        cx.bind_keys([KeyBinding::new("escape", Close, None)]);
        cx.on_action(|_: &Close, cx| cx.quit());
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        open(cx, "Uninstall romhop", size(px(460.), px(220.)), move |window| {
            UninstallView {
                theme: Theme::resolve(&family, &mode, window.appearance()),
                remove,
                done,
            }
        })?;
        cx.activate(true);
        Ok(())
    })?;
    Ok(result.take())
}

/// Run a GPUI app until it quits. A missing display or a panic inside GPUI becomes an `Err`.
fn launch(start: impl FnOnce(&mut App) -> Result<(), String> + 'static) -> Result<(), String> {
    let set = |name| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    if cfg!(target_os = "linux") && !set("WAYLAND_DISPLAY") && !set("DISPLAY") {
        return Err("no display (neither WAYLAND_DISPLAY nor DISPLAY is set)".into());
    }
    let failure: Rc<RefCell<Option<String>>> = Rc::default();
    let seen = failure.clone();
    catch_unwind(AssertUnwindSafe(move || {
        gpui_platform::application().run(move |cx: &mut App| {
            theme::load_fonts(cx);
            if let Err(e) = start(cx) {
                *seen.borrow_mut() = Some(e);
                quit_from_loop(cx);
            }
        });
    }))
    .map_err(|panic| {
        let text = panic.downcast_ref::<String>().map(String::as_str);
        let text = text.or_else(|| panic.downcast_ref::<&str>().copied());
        format!("the GUI crashed at startup: {}", text.unwrap_or("unknown reason"))
    })?;
    failure.take().map_or(Ok(()), Err)
}

/// A quit asked for before the event loop runs is lost, so ask from inside it.
fn quit_from_loop(cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_millis(100)).await;
        cx.update(|cx| cx.quit());
    })
    .detach();
}

fn open<V: Render + 'static>(
    cx: &mut App,
    title: &'static str,
    window_size: gpui::Size<gpui::Pixels>,
    build: impl FnOnce(&mut Window) -> V + 'static,
) -> Result<(), String> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, window_size, cx))),
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            ..Default::default()
        }),
        app_id: Some("romhop".into()),
        ..Default::default()
    };
    cx.open_window(options, |window, cx| {
        let view = build(window);
        cx.new(|_| view)
    })
    .map(|_| ())
    .map_err(|e| format!("cannot open a window (is there a usable graphics adapter?): {e:#}"))
}

actions!(uninstall, [Close]);

struct UninstallView {
    theme: Theme,
    remove: Remove,
    /// Set once `remove` ran: the view then only confirms.
    done: Rc<RefCell<Option<Result<(), String>>>>,
}

impl UninstallView {
    fn choose(&self, id: &'static str, label: &'static str, purge: bool, cx: &mut Context<Self>) -> Button {
        Button::new(id, label).on_click(cx.listener(move |this, _, _, cx| {
            let result = (this.remove)(purge);
            *this.done.borrow_mut() = Some(result);
            cx.notify();
        }))
    }
}

impl Render for UninstallView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(self.theme);
        let t = theme(cx);
        let close = |id, label| Button::new(id, label).on_click(|_, _, cx| cx.quit());
        let (title, text, buttons): (&str, SharedString, Vec<Button>) = match &*self.done.borrow() {
            None => (
                "Uninstall romhop",
                "Also delete romhop's settings and cache? Your ROMs, savegames and savestates stay in any case.".into(),
                vec![
                    close("cancel", "Cancel").ghost(),
                    self.choose("purge", "Delete settings too", true, cx).danger(),
                    self.choose("keep", "Keep settings", false, cx).primary(),
                ],
            ),
            Some(Ok(())) => (
                "romhop has been removed",
                "Your ROMs, savegames and savestates were left untouched.".into(),
                vec![close("ok", "OK").primary()],
            ),
            Some(Err(e)) => ("Uninstall failed", e.clone().into(), vec![close("ok", "OK")]),
        };
        text_root(div(), cx)
            .size_full()
            .p(px(20.))
            .flex()
            .flex_col()
            .gap_3()
            .bg(t.panel)
            .tab_group()
            .child(div().font_weight(gpui::FontWeight::BOLD).child(title))
            .child(div().flex_1().min_h_0().overflow_hidden().child(text))
            .child(div().flex().justify_end().gap_2().children(buttons))
    }
}
