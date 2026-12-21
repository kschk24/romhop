//! romhop GPUI app (spec §6 Phase 2, §7, §11). Depends on `romhop-ui-model` only.
//!
//! Every screen view lives in `screens/<name>.rs` and follows one shape:
//! - `pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self`
//! - `pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>)`: the shell calls it for
//!   every drained event; ignore what you do not use, call `cx.notify()` when state changed.
//! - `impl Render`, styled from `theme::theme(cx)`, buttons from `widgets::button`.
//! Blocking service calls go through [`run_bg`]. Screens talk to each other only via `ui.events`.
pub mod covers;
pub mod notify;
pub mod platform;
pub mod screens;
pub mod shell;
pub mod theme;
pub mod widgets;

use std::sync::Arc;

use gpui::{Context, Global};
pub use romhop_ui_model as model;
use romhop_ui_model::{AppServices, EventSink};

use crate::platform::Platform;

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
    let _ = (cx, work, done);
    todo!("seam: run_bg")
}

/// Start the GUI (blocks until Quit). `romhop gui` calls this with real services; `--fake` and the
/// smoke test with `Fakes`. Takes the single-instance lock first: a second instance asks the first
/// to show its window and returns at once.
pub fn run(services: AppServices) {
    let _ = services;
    todo!("seam: run")
}
