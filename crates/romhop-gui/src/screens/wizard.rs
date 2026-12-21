//! Screen `wizard`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::wizard`.
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use romhop_ui_model::AppEvent;

use crate::Ui;

/// 3-page setup wizard shown in the dialog host. Finish saves settings + token, emits `SettingsSaved`, runs the opt-in scan, emits `CloseDialog`. The shell opens it at start when `vm::wizard::should_auto_launch`.
pub struct WizardDialog {
    pub ui: Ui,
}

impl WizardDialog {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self { ui }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        let _ = (event, cx); // todo: wizard
    }
}

impl Render for WizardDialog {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("todo: WizardDialog")
    }
}
