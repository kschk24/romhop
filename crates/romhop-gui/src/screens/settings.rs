//! Screen `settings` (spec §9). Shape and rules: see `crate` docs. View-model:
//! `romhop_ui_model::vm::settings`.
use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, PathPromptOptions, Render, Role, ScrollHandle, SharedString,
    Window, div, prelude::*, px,
};
use romhop_ui_model::vm::layout;
use romhop_ui_model::vm::settings::{self as vm, Control, Display, FormItem, SaveBar, SettingsVm, roms_root_warning};
use romhop_ui_model::{ActivityKind, AppEvent, BusyKind, DialogRequest, Settings};

use crate::theme::{Theme, theme};
use crate::widgets::glyph::{Icon, Status, icon, status};
use crate::widgets::text_input::{TextInput, TextInputEvent};
use crate::widgets::{Button, Checkbox, Scrollbar, Segmented, ThemeCards};
use crate::{Ui, run_bg};

/// The form (search, groups, save bar) and the Tools panel, which joins the form in a narrow window.
/// Save: `services.settings.save` (+ `set_token`), then emits `SettingsSaved` and
/// `Activity(SettingsSaved)`. Scan: `services.scan.scan`, then `OpenDialog(ScanResult)`.
pub struct SettingsView {
    pub ui: Ui,
    vm: SettingsVm,
    /// Text inputs of the text, path and number fields, keyed by schema key; the token too.
    inputs: Vec<(&'static str, Entity<TextInput>)>,
    search: Entity<TextInput>,
    query: String,
    scroll: ScrollHandle,
}

impl SettingsView {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let vm = SettingsVm::default();
        let mut inputs = Vec::new();
        for d in vm::DISPLAY.iter().chain([&vm::TOKEN]) {
            let key = d.key;
            if matches!(vm::control(key), Control::Toggle | Control::Choice) {
                continue;
            }
            let input = cx.new(|cx| TextInput::new(cx, "", key == vm::TOKEN_KEY));
            cx.subscribe(&input, move |this: &mut Self, _, ev: &TextInputEvent, cx| {
                if let TextInputEvent::Changed(text) = ev {
                    if key == vm::TOKEN_KEY {
                        this.vm.set_token_edit(text);
                    } else {
                        this.vm.set_edit(key, text);
                    }
                    this.mark_invalid(cx);
                }
            })
            .detach();
            inputs.push((key, input));
        }
        let search = cx.new(|cx| TextInput::search(cx, vm::SEARCH_PLACEHOLDER));
        cx.subscribe(&search, |this: &mut Self, _, ev: &TextInputEvent, cx| {
            if let TextInputEvent::Changed(text) = ev {
                this.query = text.clone();
                this.scroll.set_offset(Default::default());
                cx.notify();
            }
        })
        .detach();

        let mut view = Self {
            ui,
            vm,
            inputs,
            search,
            query: String::new(),
            scroll: ScrollHandle::new(),
        };
        view.reload(cx);
        view
    }

    /// The input of a text, path or number field (or of the token).
    pub fn input(&self, key: &str) -> Option<&Entity<TextInput>> {
        self.inputs.iter().find(|(k, _)| *k == key).map(|(_, i)| i)
    }

    pub fn vm(&self) -> &SettingsVm {
        &self.vm
    }

    pub fn scroll(&self) -> &ScrollHandle {
        &self.scroll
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

    /// New baseline (startup, after the wizard): edits dropped, inputs refilled.
    fn load(&mut self, settings: Settings, has_token: bool, cx: &mut Context<Self>) {
        self.vm.saved(settings, has_token);
        self.refill_inputs(cx);
    }

    fn refill_inputs(&mut self, cx: &mut Context<Self>) {
        for (key, input) in &self.inputs {
            let token = *key == vm::TOKEN_KEY;
            let value = if token { String::new() } else { self.vm.value(key) };
            let placeholder = if token { self.vm.token_placeholder() } else { "" };
            input.update(cx, |i, cx| {
                i.placeholder = placeholder.to_string();
                i.set_text(&value, cx);
            });
        }
        self.mark_invalid(cx);
    }

    /// Give the rejected input the error edge. The message stands where the unit was.
    fn mark_invalid(&mut self, cx: &mut Context<Self>) {
        let bad = self.vm.invalid().map(|i| i.key);
        for (key, input) in &self.inputs {
            let error = (bad == Some(*key)).then(SharedString::default);
            input.update(cx, |i, cx| i.set_error(error, cx));
        }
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

    pub fn discard(&mut self, cx: &mut Context<Self>) {
        self.vm.reset();
        self.refill_inputs(cx);
    }

    /// Scroll the rejected field into view and focus it; a search that hides it is cleared.
    fn show_invalid(&mut self, key: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let w = f32::from(window.viewport_size().width);
        let position = |query: &str| {
            vm::form(query, w)
                .iter()
                .position(|i| matches!(i, FormItem::Field(d) if d.key == key))
        };
        if position(&self.query).is_none() {
            self.clear_search(cx);
        }
        if let Some(ix) = position(&self.query) {
            self.scroll.scroll_to_item(ix);
        }
        if let Some(input) = self.input(key) {
            let focus = input.read(cx).focus.clone();
            window.focus(&focus, cx);
        }
    }

    fn clear_search(&mut self, cx: &mut Context<Self>) {
        self.query.clear();
        self.search.update(cx, |i, cx| i.set_text("", cx));
        cx.notify();
    }

    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.vm.save_bar().can_act() {
            return;
        }
        let apply = match self.vm.apply() {
            Ok(a) => a,
            Err(invalid) => {
                self.mark_invalid(cx);
                self.show_invalid(invalid.key, window, cx);
                return;
            }
        };
        self.mark_invalid(cx);
        let svc = self.ui.services.settings.clone();
        let platform = self.ui.platform.clone();
        run_bg(
            cx,
            move || -> Result<_, String> {
                // Token lives in the keyring only; blank = keep the current one.
                let token_warning = svc
                    .save_connection(&apply.settings, apply.token.as_deref())
                    .map_err(|e| e.0)?;
                let warning = roms_root_warning(&apply.settings);
                // Best effort (MUST match Python): a failing OS entry MUST NOT break saving.
                let autostart_error = sync_autostart(platform.as_ref(), apply.settings.start_on_login);
                Ok((apply.settings, svc.has_token(), token_warning, warning, autostart_error))
            },
            |this, result, cx| match result {
                Ok((settings, has_token, token_warning, warning, autostart_error)) => {
                    if let Some(msg) = &autostart_error {
                        this.ui.events.activity(ActivityKind::Error, msg.clone());
                    }
                    if let Some(msg) = &token_warning {
                        this.ui.events.activity(ActivityKind::Error, msg.clone());
                    }
                    let problem = token_warning.or(warning).or(autostart_error);
                    this.vm.save_ok(settings.clone(), has_token, problem);
                    this.refill_inputs(cx);
                    this.ui.events.emit(AppEvent::SettingsSaved(Box::new(settings)));
                    this.ui.events.activity(ActivityKind::SettingsSaved, "Settings saved");
                }
                Err(msg) => {
                    this.ui
                        .events
                        .activity(ActivityKind::Error, format!("Saving settings failed: {msg}"));
                    this.vm.save_failed(msg);
                    cx.notify();
                }
            },
        );
    }

    pub fn scan(&mut self, cx: &mut Context<Self>) {
        if !self.vm.scan_enabled() {
            return;
        }
        self.vm.begin_scan();
        self.ui.events.emit(AppEvent::Busy {
            kind: BusyKind::Scanning,
            active: true,
        });
        let svc = self.ui.services.scan.clone();
        run_bg(
            cx,
            move || svc.scan(),
            |this, result, cx| {
                this.ui.events.emit(AppEvent::Busy {
                    kind: BusyKind::Scanning,
                    active: false,
                });
                match result {
                    Ok(summary) => {
                        this.vm.finish_scan(Ok(()));
                        this.ui
                            .events
                            .emit(AppEvent::OpenDialog(DialogRequest::ScanResult(summary)));
                    }
                    Err(e) => {
                        this.ui
                            .events
                            .activity(ActivityKind::Error, format!("Scan failed: {e}"));
                        this.vm.finish_scan(Err(e.0));
                    }
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    fn open_logs(&mut self, cx: &mut Context<Self>) {
        let ui = self.ui.clone();
        run_bg(
            cx,
            move || ui.platform.open_folder(&ui.services.settings.log_dir()),
            |this, result, _| {
                if let Err(e) = result {
                    this.ui
                        .events
                        .activity(ActivityKind::Error, format!("Opening the log folder failed: {e}"));
                }
            },
        );
    }

    /// Asks for the destination, writes the zip, then shows its folder.
    fn export_logs(&mut self, cx: &mut Context<Self>) {
        let home = std::env::home_dir().unwrap_or_default();
        let desktop = home.join("Desktop");
        let start = if desktop.is_dir() { desktop } else { home };
        let picked = cx.prompt_for_new_path(&start, Some(vm::EXPORT_LOGS_NAME));
        cx.spawn(async move |this, cx| {
            let result = picked.await;
            this.update(cx, |this, cx| {
                let dest = match result {
                    Ok(Ok(Some(dest))) => dest,
                    Ok(Err(e)) => {
                        let text = format!("Choosing a file failed: {e}");
                        return this.ui.events.activity(ActivityKind::Error, text);
                    }
                    _ => return,
                };
                let ui = this.ui.clone();
                run_bg(
                    cx,
                    move || {
                        ui.services.settings.export_logs(&dest).map_err(|e| e.0)?;
                        // The zip is written; failing to show it is not an error.
                        if let Some(dir) = dest.parent() {
                            let _ = ui.platform.open_folder(dir);
                        }
                        Ok::<_, String>(())
                    },
                    |this, result, _| {
                        if let Err(e) = result {
                            this.ui.events.activity(ActivityKind::Error, e);
                        }
                    },
                );
            })
            .ok();
        })
        .detach();
    }

    /// "Browse…": the system's folder picker.
    fn browse(&mut self, key: &'static str, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let result = picked.await;
            this.update(cx, |this, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let (Some(path), Some(input)) = (paths.first(), this.input(key)) {
                        let text = path.to_string_lossy().into_owned();
                        input.update(cx, |i, cx| i.set_text(&text, cx));
                        this.vm.set_edit(key, &text);
                        this.mark_invalid(cx);
                    }
                }
                Ok(Err(e)) => this
                    .ui
                    .events
                    .activity(ActivityKind::Error, format!("Choosing a folder failed: {e}")),
                _ => {}
            })
            .ok();
        })
        .detach();
    }

    fn render_control(&self, d: &'static Display, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let key = d.key;
        let row = div().flex().items_center().gap_2();
        match vm::control(key) {
            Control::Toggle => {
                let on = self.vm.value(key) == "true";
                row.child(
                    Checkbox::new(key, on)
                        .label(vm::toggle_label(on))
                        .aria_label(d.label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.vm.set_edit(key, if on { "false" } else { "true" });
                            this.mark_invalid(cx);
                        })),
                )
                .into_any_element()
            }
            Control::Choice => {
                let options = vm::options(key);
                let value = self.vm.value(key);
                let selected = options.iter().position(|o| *o == value).unwrap_or(0);
                let this = cx.entity();
                row.child(
                    Segmented::new(key, options.iter().map(|o| vm::option_label(o)), selected).on_change(
                        move |i, _, cx| {
                            this.update(cx, |this, cx| {
                                this.vm.set_edit(key, options[i]);
                                this.mark_invalid(cx);
                            });
                        },
                    ),
                )
                .into_any_element()
            }
            Control::ThemeCards => {
                let options = vm::options(key);
                let value = self.vm.value(key);
                let selected = options.iter().position(|o| *o == value).unwrap_or(0);
                let this = cx.entity();
                row.child(
                    ThemeCards::new(key, options.iter().map(|o| (*o, vm::option_label(o))), selected).on_change(
                        move |i, _, cx| {
                            this.update(cx, |this, cx| {
                                this.vm.set_edit(key, options[i]);
                                this.mark_invalid(cx);
                            });
                        },
                    ),
                )
                .into_any_element()
            }
            kind => {
                let Some(input) = self.input(key) else {
                    return row.into_any_element();
                };
                // A fixed height keeps the row still when the input gets its error edge.
                let field = div().h(px(vm::CONTROL_H)).child(input.clone());
                let field = match kind {
                    Control::Number => field.flex_none().w(px(vm::NUMBER_W)),
                    _ => field.flex_1().min_w_0(),
                };
                let note = match self.vm.invalid().filter(|i| i.key == key) {
                    Some(bad) => Some(div().text_color(t.error).child(bad.message.clone())),
                    None => (!d.unit.is_empty()).then(|| div().text_color(t.text_dim).child(d.unit)),
                };
                row.child(field)
                    .children((kind == Control::Path).then(|| {
                        Button::new(SharedString::from(format!("browse-{key}")), vm::BROWSE)
                            .on_click(cx.listener(move |this, _, _, cx| this.browse(key, cx)))
                    }))
                    .children(note.map(|n| n.min_w_0().text_size(px(t.font_size_sm))))
                    .into_any_element()
            }
        }
    }

    fn render_field(&self, d: &'static Display, label_w: f32, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let name = div()
            .flex()
            .items_center()
            .gap_2()
            .child(d.label)
            .children(self.vm.is_edited(d.key).then(|| {
                div()
                    .text_size(px(t.font_size_sm))
                    .text_color(t.accent)
                    .child(vm::EDITED)
            }));
        div()
            .id(d.key)
            .flex_none()
            .flex()
            .items_center()
            .py_1p5()
            .role(Role::Group)
            .aria_label(d.label)
            .child(
                div()
                    .flex_none()
                    .w(px(label_w))
                    .pr_3()
                    .flex()
                    .flex_col()
                    .child(name)
                    .child(div().text_size(px(t.font_size_sm)).text_color(t.text_dim).child(d.help)),
            )
            .child(div().flex_1().min_w_0().child(self.render_control(d, t, cx)))
            .into_any_element()
    }

    fn title(text: &'static str, t: &Theme) -> gpui::Div {
        div()
            .flex_none()
            .text_size(px(t.font_size_title))
            .font_weight(FontWeight::BOLD)
            .child(text)
    }

    /// The actions with their help text.
    fn render_tools(&self, t: &Theme, cx: &mut Context<Self>) -> gpui::Div {
        // Full width of the panel inside its padding.
        let width = layout::PANEL_W - 32.;
        let tool = |button: Button, help: &'static str| {
            div().flex().flex_col().gap_1().child(button.width(width)).child(
                div()
                    .w(px(width))
                    .text_size(px(t.font_size_sm))
                    .text_color(t.text_dim)
                    .child(help),
            )
        };
        let idle = self.vm.scan_enabled();
        let scan = Button::new("settings-scan", self.vm.scan_label())
            .disabled(!idle)
            .on_click(cx.listener(|this, _, _, cx| this.scan(cx)));
        let failed = self.vm.scan_error_text().map(|text| {
            div()
                .w(px(width))
                .flex()
                .items_start()
                .gap_2()
                .text_size(px(t.font_size_sm))
                .text_color(t.error)
                .child(icon(Icon::Alert, t.error))
                .child(div().flex_1().min_w_0().child(text))
        });
        let upload = Button::new("settings-upload", vm::UPLOAD_LABEL)
            .disabled(!idle)
            .on_click(cx.listener(|this, _, _, _| this.ui.events.emit(AppEvent::OpenDialog(DialogRequest::Upload))));
        let updates = Button::new("settings-update-check", vm::UPDATES_LABEL)
            .on_click(cx.listener(|this, _, _, _| this.ui.events.emit(AppEvent::UpdateCheckRequested)));
        let whats_new = Button::new("settings-whats-new", vm::WHATS_NEW_LABEL)
            .on_click(cx.listener(|this, _, _, _| this.ui.events.emit(AppEvent::OpenDialog(DialogRequest::WhatsNew))));
        let wizard = Button::new("settings-setup", vm::WIZARD_LABEL)
            .on_click(cx.listener(|this, _, _, _| this.ui.events.emit(AppEvent::OpenDialog(DialogRequest::Wizard))));
        let open_logs = Button::new("settings-open-logs", vm::OPEN_LOGS_LABEL)
            .on_click(cx.listener(|this, _, _, cx| this.open_logs(cx)));
        let export_logs = Button::new("settings-export-logs", vm::EXPORT_LOGS_LABEL)
            .on_click(cx.listener(|this, _, _, cx| this.export_logs(cx)));
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_4()
            .child(Self::title(vm::TOOLS_TITLE, t))
            .child(tool(scan, vm::SCAN_HELP).children(failed))
            .child(tool(upload, vm::UPLOAD_HELP))
            .child(tool(updates, vm::UPDATES_HELP))
            .child(tool(whats_new, vm::WHATS_NEW_HELP))
            .child(tool(wizard, vm::WIZARD_HELP))
            .child(tool(open_logs, vm::OPEN_LOGS_HELP))
            .child(tool(export_logs, vm::EXPORT_LOGS_HELP))
    }

    fn render_save_bar(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = self.vm.save_bar();
        let (color, mark) = match &bar {
            SaveBar::Saved => (t.ok, Some(icon(Icon::Check, t.ok).into_any_element())),
            SaveBar::SavedWithProblem(_) => (t.warn, Some(icon(Icon::Alert, t.warn).into_any_element())),
            SaveBar::Invalid | SaveBar::Failed(_) => (t.error, Some(status(Status::Error, t).into_any_element())),
            _ => (t.text_dim, None),
        };
        let discard = Button::new("settings-discard", vm::DISCARD)
            .disabled(!bar.can_act())
            .on_click(cx.listener(|this, _, _, cx| this.discard(cx)));
        let save = Button::new("settings-save", bar.save_label())
            .primary()
            .disabled(!bar.can_act())
            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)));
        div()
            .flex_none()
            .h(px(vm::SAVE_BAR_H))
            .flex()
            .items_center()
            .gap_2()
            .px_4()
            .border_t_1()
            .border_color(t.border)
            .children(mark)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(t.font_size_sm))
                    .text_color(color)
                    .line_clamp(2)
                    .children(bar.text()),
            )
            .child(discard)
            .child(save)
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let w = f32::from(window.viewport_size().width);
        let beside = layout::tools_beside(w);
        let label_w = layout::settings_label_w(layout::main_width(w, beside));

        let mut rows = div()
            .id("settings-scroll")
            .track_scroll(&self.scroll)
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .pl_4()
            .pr_7()
            .py_1();
        let items = vm::form(&self.query, w);
        if items.is_empty() {
            let clear = Button::new("settings-clear-search", vm::CLEAR_SEARCH)
                .primary()
                .on_click(cx.listener(|this, _, window, cx| {
                    this.clear_search(cx);
                    let focus = this.search.read(cx).focus.clone();
                    window.focus(&focus, cx);
                }));
            rows = rows.child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_2()
                    .pt_4()
                    .child(div().font_weight(FontWeight::BOLD).child(vm::NO_HIT_TITLE))
                    .child(div().text_color(t.text_dim).child(vm::no_hit_text(&self.query)))
                    .child(clear),
            );
        }
        for (ix, item) in items.into_iter().enumerate() {
            let top = ix > 0;
            rows = rows.child(match item {
                FormItem::Group(title) => Self::title(title, &t)
                    .pt_2()
                    .pb_1()
                    .when(top, |d| d.pt_6())
                    .into_any_element(),
                FormItem::Field(d) => self.render_field(d, label_w, &t, cx),
                FormItem::Tools => self.render_tools(&t, cx).pt_6().pb_4().into_any_element(),
            });
        }

        let panel = || div().bg(t.panel).rounded(px(t.radius)).overflow_hidden();
        let form = panel()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .p_4()
                    .pb_2()
                    .child(div().w(px(vm::SEARCH_W)).child(self.search.clone())),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(rows)
                    .child(Scrollbar::new("settings-scrollbar", &self.scroll)),
            )
            .child(self.render_save_bar(&t, cx));
        let tools = beside.then(|| {
            panel().flex_none().w(px(layout::PANEL_W)).child(
                div()
                    .id("settings-tools")
                    .size_full()
                    .overflow_y_scroll()
                    .p_4()
                    .child(self.render_tools(&t, cx)),
            )
        });
        // The shell draws one panel behind this view; `bg` cuts it into two.
        div()
            .size_full()
            .flex()
            .gap(px(layout::PANEL_GAP))
            .when(beside, |d| d.bg(t.bg))
            .text_color(t.text)
            .text_size(px(t.font_size))
            .child(form)
            .children(tools)
    }
}

impl SettingsView {
    pub fn test_search(&mut self, q: &str, _: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |i, cx| i.edit(cx, |b| b.insert(q)));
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
