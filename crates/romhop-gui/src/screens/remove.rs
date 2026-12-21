//! Remove-from-local-library dialog (TASK-074). Logic: `romhop_ui_model::vm::remove`.
use gpui::{Context, IntoElement, Render, Window};
use romhop_ui_model::Rom;
use romhop_ui_model::AppEvent;

use crate::Ui;

/// Title, local-only games in red, "Also delete save files and savestates" checkbox (default off), the
/// "I understand this cannot be undone" checkbox for the Strong tier, Cancel / Remove. Remove runs
/// `LibraryService::remove_local` on the background executor, then emits `LocalRemoved(ids)`, an
/// activity line (`vm.result_line`) and `CloseDialog`; errors are shown in the dialog, no crash.
pub struct RemoveDialog {
    pub ui: Ui,
}

impl RemoveDialog {
    pub fn new(_ui: Ui, _roms: Vec<Rom>, _cx: &mut Context<Self>) -> Self {
        todo!("remove-dialog")
    }
    pub fn on_event(&mut self, _event: &AppEvent, _cx: &mut Context<Self>) {}
}

impl Render for RemoveDialog {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui::div()
    }
}
