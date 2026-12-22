//! Screen `settings`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::settings`.
use gpui::{
    AnyElement, Context, Entity, FocusHandle, IntoElement, KeyDownEvent, Render, SharedString, Window, div, prelude::*,
    px,
};
use romhop_ui_model::vm::settings::{
    FieldRow, SettingsVm, TOKEN_CATEGORY, TOKEN_LABEL, category_label, roms_root_warning,
};
use romhop_ui_model::{ActivityKind, AppEvent, BusyKind, DialogRequest, Settings};

use crate::theme::{Theme, theme};
use crate::widgets::text_input::{TextInput, TextInputEvent};
use crate::widgets::{Button, ButtonKind};
use crate::{Ui, run_bg};

/// Line under the buttons: last save/scan outcome.
#[derive(Debug, Clone)]
enum Notice {
    Info(String),
    Warn(String),
    Error(String),
}

/// Schema-generated form (text inputs from `widgets::text_input`, masked token), Save / Cancel / Esc, scan button (runs `services.scan.scan` then emits `OpenDialog(ScanResult)`), sync toggle row. Save: `services.settings.save` (+ `set_token`), then emits `SettingsSaved` and `Activity(SettingsSaved)`.
pub struct SettingsView {
    pub ui: Ui,
    vm: SettingsVm,
    focus: FocusHandle,
    /// Text inputs of "str"/"path"/"int"/"float" fields, keyed by schema key.
    inputs: Vec<(&'static str, Entity<TextInput>)>,
    token: Entity<TextInput>,
    search: Entity<TextInput>,
    query: String,
    saving: bool,
    notice: Option<Notice>,
}

impl SettingsView {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let vm = SettingsVm::default();
        let mut inputs = Vec::new();
        for (_, rows) in vm.sections() {
            for row in rows {
                if matches!(row.spec.ty, "bool" | "choice") {
                    continue;
                }
                let key = row.spec.key;
                let input = cx.new(|cx| TextInput::new(cx, "", false));
                cx.subscribe(&input, move |this: &mut Self, _, ev: &TextInputEvent, cx| {
                    if let TextInputEvent::Changed(text) = ev {
                        this.vm.set_edit(key, text);
                        cx.notify();
                    }
                })
                .detach();
                inputs.push((key, input));
            }
        }
        let token = cx.new(|cx| TextInput::new(cx, vm.token_placeholder(), true));
        cx.subscribe(&token, |this: &mut Self, _, ev: &TextInputEvent, cx| {
            if let TextInputEvent::Changed(text) = ev {
                this.vm.set_token_edit(text);
                cx.notify();
            }
        })
        .detach();
        let search = cx.new(|cx| TextInput::search(cx, "Search settings"));
        cx.subscribe(&search, |this: &mut Self, _, ev: &TextInputEvent, cx| {
            if let TextInputEvent::Changed(text) = ev {
                this.query = text.clone();
                cx.notify();
            }
        })
        .detach();

        let mut view = Self {
            ui,
            vm,
            focus: cx.focus_handle(),
            inputs,
            token,
            search,
            query: String::new(),
            saving: false,
            notice: None,
        };
        view.reload(cx);
        view
    }

    /// Load settings + token state off the UI thread, then refill the form.
    fn reload(&mut self, cx: &mut Context<Self>) {
        let svc = self.ui.services.settings.clone();
        run_bg(
            cx,
            move || (svc.load(), svc.has_token()),
            |this, (settings, has_token), cx| this.load(settings, has_token, cx),
        );
    }

    /// New baseline (startup, after save, after the wizard): edits dropped, inputs refilled.
    fn load(&mut self, settings: Settings, has_token: bool, cx: &mut Context<Self>) {
        self.vm.saved(settings, has_token);
        self.refill_inputs(cx);
    }

    fn refill_inputs(&mut self, cx: &mut Context<Self>) {
        for (key, input) in &self.inputs {
            let value = self.vm.value(key);
            input.update(cx, |i, cx| i.set_text(&value, cx));
        }
        let placeholder = self.vm.token_placeholder();
        self.token.update(cx, |i, cx| {
            i.placeholder = placeholder.to_string();
            i.set_text("", cx);
        });
        cx.notify();
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        // Saved elsewhere too (wizard, sync toggle): re-read, keyring state included.
        if let AppEvent::SettingsSaved(settings) = event {
            if self.vm.is_dirty() {
                // Keep the user's edits; only the sync flag is mirrored.
                self.vm.set_sync_enabled(settings.sync_enabled);
                cx.notify();
            } else {
                let settings = (**settings).clone();
                let svc = self.ui.services.settings.clone();
                run_bg(
                    cx,
                    move || svc.has_token(),
                    move |this, has_token, cx| this.load(settings, has_token, cx),
                );
            }
        }
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.vm.reset();
        self.notice = None;
        self.refill_inputs(cx);
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let apply = match self.vm.apply() {
            Ok(a) => a,
            Err(msg) => {
                self.notice = Some(Notice::Error(msg));
                cx.notify();
                return;
            }
        };
        self.saving = true;
        self.notice = None;
        let svc = self.ui.services.settings.clone();
        let platform = self.ui.platform.clone();
        run_bg(
            cx,
            move || -> Result<(Settings, bool, Option<String>, Option<String>), String> {
                svc.save(&apply.settings).map_err(|e| e.0)?;
                // Token lives in the keyring only; blank = keep the current one.
                if let Some(token) = &apply.token {
                    svc.set_token(token).map_err(|e| e.0)?;
                }
                let warning = roms_root_warning(&apply.settings);
                // Best effort, like Python: a failing OS entry never breaks saving.
                let autostart_error = sync_autostart(platform.as_ref(), apply.settings.start_on_login);
                Ok((apply.settings, svc.has_token(), warning, autostart_error))
            },
            |this, result, cx| {
                this.saving = false;
                match result {
                    Ok((settings, has_token, warning, autostart_error)) => {
                        if let Some(msg) = autostart_error {
                            this.ui.events.activity(ActivityKind::Error, msg);
                        }
                        this.load(settings.clone(), has_token, cx);
                        this.notice = Some(match warning {
                            Some(w) => Notice::Warn(w),
                            None => Notice::Info("Settings saved".into()),
                        });
                        this.ui.events.emit(AppEvent::SettingsSaved(Box::new(settings)));
                        this.ui.events.activity(ActivityKind::SettingsSaved, "Settings saved");
                    }
                    Err(msg) => {
                        this.ui
                            .events
                            .activity(ActivityKind::Error, format!("Saving settings failed: {msg}"));
                        this.notice = Some(Notice::Error(msg));
                    }
                }
            },
        );
        cx.notify();
    }

    fn scan(&mut self, cx: &mut Context<Self>) {
        if !self.vm.scan_enabled() {
            return;
        }
        self.vm.set_scanning(true);
        self.ui.events.emit(AppEvent::Busy {
            kind: BusyKind::Scanning,
            active: true,
        });
        let svc = self.ui.services.scan.clone();
        run_bg(
            cx,
            move || svc.scan(),
            |this, result, _cx| {
                this.vm.set_scanning(false);
                this.ui.events.emit(AppEvent::Busy {
                    kind: BusyKind::Scanning,
                    active: false,
                });
                match result {
                    Ok(summary) => this
                        .ui
                        .events
                        .emit(AppEvent::OpenDialog(DialogRequest::ScanResult(summary))),
                    Err(e) => {
                        this.ui
                            .events
                            .activity(ActivityKind::Error, format!("Scan failed: {e}"));
                        this.notice = Some(Notice::Error(format!("Scan failed: {e}")));
                    }
                }
            },
        );
        cx.notify();
    }

    fn input_for(&self, key: &str) -> Option<&Entity<TextInput>> {
        self.inputs.iter().find(|(k, _)| *k == key).map(|(_, i)| i)
    }

    fn render_editor(&self, row: &FieldRow, cx: &mut Context<Self>) -> AnyElement {
        let key = row.spec.key;
        match row.spec.ty {
            "bool" => {
                let on = row.value == "true";
                let label = if on { "On" } else { "Off" };
                Button::new(SharedString::from(format!("set-{key}")), label)
                    .kind(if on { ButtonKind::Primary } else { ButtonKind::Secondary })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let next = if this.vm.value(key) == "true" { "false" } else { "true" };
                        this.vm.set_edit(key, next);
                        cx.notify();
                    }))
                    .into_any_element()
            }
            "choice" => div()
                .flex()
                .flex_row()
                .gap(px(4.))
                .children(row.spec.options.iter().map(|opt| {
                    let opt: &'static str = opt;
                    Button::new(SharedString::from(format!("set-{key}-{opt}")), opt)
                        .kind(if row.value == opt {
                            ButtonKind::Primary
                        } else {
                            ButtonKind::Secondary
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.vm.set_edit(key, opt);
                            cx.notify();
                        }))
                }))
                .into_any_element(),
            _ => match self.input_for(key) {
                Some(input) => div().flex_1().child(input.clone()).into_any_element(),
                None => div().child(row.value.clone()).into_any_element(),
            },
        }
    }

    fn render_row(label: &str, help: &str, dirty: bool, editor: AnyElement, t: &Theme) -> AnyElement {
        let mut name = div().w(px(260.)).flex_none().child(label.to_string());
        if dirty {
            name = name.text_color(t.accent);
        }
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(12.))
            .py(px(3.))
            .child(
                div().flex().flex_col().child(name).child(
                    div()
                        .w(px(260.))
                        .text_size(px(t.font_size - 2.))
                        .text_color(t.text_dim)
                        .child(help.to_string()),
                ),
            )
            .child(editor)
            .into_any_element()
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let mut form = div().flex().flex_col().gap(px(12.));
        for (cat, rows) in self.vm.filtered_sections(&self.query) {
            let mut group = div()
                .flex()
                .flex_col()
                .p(px(10.))
                .bg(t.panel)
                .border_1()
                .border_color(t.border)
                .rounded(px(t.radius))
                .child(div().text_color(t.accent).pb(px(4.)).child(category_label(cat)));
            for row in &rows {
                let editor = self.render_editor(row, cx);
                group = group.child(Self::render_row(row.spec.label, row.spec.help, row.dirty, editor, &t));
            }
            if cat == TOKEN_CATEGORY && self.vm.token_visible(&self.query) {
                let editor = div().flex_1().child(self.token.clone()).into_any_element();
                let dirty = !self.vm.token_edit().trim().is_empty();
                group = group.child(Self::render_row(
                    TOKEN_LABEL,
                    "RomM API token. Stored in the OS keyring, never on disk.",
                    dirty,
                    editor,
                    &t,
                ));
            }
            form = form.child(group);
        }

        let save = if self.vm.is_dirty() && !self.saving {
            Button::new("settings-save", "Save")
                .primary()
                .on_click(cx.listener(|this, _, _, cx| this.save(cx)))
        } else {
            Button::new("settings-save", if self.saving { "Saving…" } else { "Save" }).disabled(true)
        };
        let cancel = Button::new("settings-cancel", "Cancel").on_click(cx.listener(|this, _, _, cx| this.cancel(cx)));
        let scan = if self.vm.scan_enabled() {
            Button::new("settings-scan", self.vm.scan_label()).on_click(cx.listener(|this, _, _, cx| this.scan(cx)))
        } else {
            Button::new("settings-scan", self.vm.scan_label()).disabled(true)
        };
        let upload = if self.vm.scan_enabled() {
            Button::new("settings-upload", "Upload local games to RomM")
                .on_click(cx.listener(|this, _, _, _| this.ui.events.emit(AppEvent::OpenDialog(DialogRequest::Upload))))
        } else {
            Button::new("settings-upload-disabled", "Upload local games to RomM").disabled(true)
        };
        let setup = Button::new("settings-setup", "Run setup wizard")
            .on_click(cx.listener(|this, _, _, _| this.ui.events.emit(AppEvent::OpenDialog(DialogRequest::Wizard))));

        let updates = Button::new("settings-update-check", "Check for updates")
            .on_click(cx.listener(|this, _, _, _| this.ui.events.emit(AppEvent::UpdateCheckRequested)));

        let notice = self.notice.clone().map(|n| match n {
            Notice::Info(m) => div().text_color(t.ok).child(m),
            Notice::Warn(m) => div().text_color(t.warn).child(m),
            Notice::Error(m) => div().text_color(t.error).child(m),
        });

        // Column: scrolling form on top, action bar pinned at the bottom.
        let scroll = div()
            .id("settings-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(16.))
            .child(div().w(px(320.)).child(self.search.clone()))
            .child(form)
            .children(notice);
        let footer = div()
            .flex_none()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(8.))
            .px(px(16.))
            .py(px(10.))
            .border_t_1()
            .border_color(t.border)
            .bg(t.panel)
            .child(cancel)
            .child(save)
            .child(div().flex_1())
            .child(scan)
            .child(upload)
            .child(updates)
            .child(setup);

        div()
            .id("settings-view")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key == "escape" {
                    this.cancel(cx);
                    cx.stop_propagation();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(t.bg)
            .text_color(t.text)
            .text_size(px(t.font_size))
            .child(scroll)
            .child(footer)
    }
}

/// Make the OS autostart entry match `start_on_login` (only touches it on a difference);
/// `Some(message)` on failure.
fn sync_autostart(platform: &dyn crate::platform::Platform, want: bool) -> Option<String> {
    if platform.autostart_enabled().ok() == Some(want) {
        return None;
    }
    platform
        .set_autostart(want)
        .err()
        .map(|e| format!("Updating start on login failed: {e}"))
}

#[cfg(test)]
mod autostart_tests {
    use super::sync_autostart;
    use crate::platform::{Platform, PlatformError, PlatformResult, Tray};
    use romhop_ui_model::EventSink;
    use std::path::Path;
    use std::sync::Mutex;

    #[derive(Default)]
    struct P {
        on: Mutex<bool>,
        calls: Mutex<Vec<bool>>,
        fail: bool,
    }
    impl Platform for P {
        fn single_instance(&self, _: EventSink) -> PlatformResult<bool> {
            Ok(true)
        }
        fn tray(&self, _: EventSink) -> PlatformResult<Box<dyn Tray>> {
            Err(PlatformError::Unsupported)
        }
        fn autostart_enabled(&self) -> PlatformResult<bool> {
            Ok(*self.on.lock().unwrap())
        }
        fn set_autostart(&self, enabled: bool) -> PlatformResult<()> {
            self.calls.lock().unwrap().push(enabled);
            if self.fail {
                return Err(PlatformError::Other("denied".into()));
            }
            *self.on.lock().unwrap() = enabled;
            Ok(())
        }
        fn open_url(&self, _: &str) -> PlatformResult<()> {
            Ok(())
        }
        fn open_folder(&self, _: &Path) -> PlatformResult<()> {
            Ok(())
        }
        fn notify(&self, _: &romhop_ui_model::vm::notify::Notification) -> PlatformResult<()> {
            Ok(())
        }
    }

    #[test]
    fn sync_autostart_only_acts_on_change_and_reports_failure() {
        let p = P::default();
        assert_eq!(sync_autostart(&p, false), None);
        assert!(p.calls.lock().unwrap().is_empty());
        assert_eq!(sync_autostart(&p, true), None);
        assert_eq!(sync_autostart(&p, true), None);
        assert_eq!(*p.calls.lock().unwrap(), vec![true]);
        let bad = P {
            fail: true,
            ..P::default()
        };
        assert!(sync_autostart(&bad, true).unwrap().contains("denied"));
    }
}
