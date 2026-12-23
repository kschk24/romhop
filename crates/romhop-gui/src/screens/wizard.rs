//! Screen `wizard`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::wizard`.
use std::path::PathBuf;

use gpui::{
    AnyElement, Context, Div, Entity, Focusable as _, IntoElement, PathPromptOptions, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use romhop_ui_model::vm::activity::connected_line;
use romhop_ui_model::vm::wizard::{self, DetectState, NextAction, TestState, WizardPage, WizardVm, tilde};
use romhop_ui_model::{ActivityKind, AppEvent, DialogRequest, ServiceResult};

use super::upload::{dialog_button, note};
use crate::theme::Theme;
use crate::widgets::glyph::Icon;
use crate::widgets::text_input::{TextInput, TextInputEvent};
use crate::widgets::{Checkbox, Dialog};
use crate::{Ui, run_bg, theme};

/// Which path field a Browse/Changed belongs to.
#[derive(Clone, Copy)]
enum PathField {
    Roms,
    Saves,
    States,
}

/// 3-page setup wizard shown in the dialog host. Finish saves settings + token, emits `SettingsSaved`, runs the opt-in scan, emits `CloseDialog`. The shell opens it at start when `vm::wizard::should_auto_launch`.
pub struct WizardDialog {
    pub ui: Ui,
    vm: WizardVm,
    url: Entity<TextInput>,
    token: Entity<TextInput>,
    roms: Entity<TextInput>,
    saves: Entity<TextInput>,
    states: Entity<TextInput>,
    /// Finish refused (unusable ROMs folder) or save failed: shown above the footer.
    error: Option<String>,
    saving: bool,
    /// The page of the last frame: a change moves the focus.
    shown: WizardPage,
    _subs: Vec<Subscription>,
}

impl WizardDialog {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let vm = WizardVm::new(ui.services.settings.load(), None);
        let input = |cx: &mut Context<Self>, placeholder: &str, masked: bool, text: String| {
            cx.new(|cx| {
                let mut i = TextInput::new(cx, placeholder, masked);
                i.set_text(&text, cx);
                i
            })
        };
        let url = input(cx, "http://romm.local:8080", false, vm.url().to_string());
        let token = input(cx, "rmm_\u{2026}", true, String::new());
        let roms = input(cx, "/home/you/ROMs", false, tilde(vm.roms_root()));
        let saves = input(cx, "Default folder", false, tilde(vm.saves_dir()));
        let states = input(cx, "Default folder", false, tilde(vm.states_dir()));

        let subs = vec![
            cx.subscribe(&url, |this: &mut Self, _, ev: &TextInputEvent, cx| {
                if let TextInputEvent::Changed(t) = ev {
                    this.vm.set_url(t);
                    cx.notify();
                }
            }),
            cx.subscribe(&token, |this: &mut Self, _, ev: &TextInputEvent, cx| {
                if let TextInputEvent::Changed(t) = ev {
                    this.vm.set_token(t);
                    cx.notify();
                }
            }),
            Self::path_sub(&roms, PathField::Roms, cx),
            Self::path_sub(&saves, PathField::Saves, cx),
            Self::path_sub(&states, PathField::States, cx),
        ];

        // Empty saves/states take what RetroArch detection finds, an unset ROMs folder the ES-DE one (off-thread).
        let svc = ui.services.settings.clone();
        run_bg(
            cx,
            move || (svc.detect_retroarch(), svc.detect_roms_root()),
            |this: &mut Self, (ra, esde), cx| {
                if let Some(d) = ra {
                    this.vm.apply_detect_if_unset(d);
                }
                this.vm.apply_esde_roms_root(esde);
                this.sync_paths(cx);
            },
        );

        Self {
            ui,
            vm,
            url,
            token,
            roms,
            saves,
            states,
            error: None,
            saving: false,
            shown: WizardPage::Connection,
            _subs: subs,
        }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        let _ = (event, cx); // wizard reacts to its own inputs only
    }

    fn path_sub(input: &Entity<TextInput>, field: PathField, cx: &mut Context<Self>) -> Subscription {
        cx.subscribe(input, move |this: &mut Self, _, ev: &TextInputEvent, cx| {
            if let TextInputEvent::Changed(t) = ev {
                this.store_path(field, PathBuf::from(t.trim()));
                this.error = None;
                cx.notify();
            }
        })
    }

    fn store_path(&mut self, field: PathField, p: PathBuf) {
        match field {
            PathField::Roms => self.vm.set_roms_root(p),
            PathField::Saves => self.vm.set_saves_dir(p),
            PathField::States => self.vm.set_states_dir(p),
        }
    }

    fn input_for(&self, field: PathField) -> &Entity<TextInput> {
        match field {
            PathField::Roms => &self.roms,
            PathField::Saves => &self.saves,
            PathField::States => &self.states,
        }
    }

    /// Programmatic path change (detect / browse): VM + input text.
    fn set_path(&mut self, field: PathField, p: PathBuf, cx: &mut Context<Self>) {
        let text = tilde(&p);
        self.store_path(field, p);
        self.input_for(field).clone().update(cx, |i, cx| i.set_text(&text, cx));
        cx.notify();
    }

    fn start_test(&mut self, cx: &mut Context<Self>) {
        if !self.vm.can_test() {
            return;
        }
        self.vm.test_started();
        self.run_test(cx);
    }

    /// Off-thread `test_connection`; the VM is already `Testing`.
    fn run_test(&mut self, cx: &mut Context<Self>) {
        let svc = self.ui.services.settings.clone();
        let url = self.vm.url().trim().to_string();
        let token = self.vm.token().trim().to_string();
        run_bg(
            cx,
            move || svc.test_connection(&url, &token),
            |this: &mut Self, r, _cx| {
                this.vm.test_finished(r.map_err(|e| e.0));
            },
        );
        cx.notify();
    }

    /// Push the VM's three paths into the input boxes.
    fn sync_paths(&mut self, cx: &mut Context<Self>) {
        for (field, p) in [
            (PathField::Roms, self.vm.roms_root().clone()),
            (PathField::Saves, self.vm.saves_dir().clone()),
            (PathField::States, self.vm.states_dir().clone()),
        ] {
            let text = tilde(&p);
            self.input_for(field).clone().update(cx, |i, cx| i.set_text(&text, cx));
        }
        cx.notify();
    }

    fn detect(&mut self, cx: &mut Context<Self>) {
        let svc = self.ui.services.settings.clone();
        run_bg(
            cx,
            move || (svc.detect_retroarch(), svc.detect_roms_root()),
            |this: &mut Self, (ra, esde), cx| {
                this.vm.apply_esde_roms_root(esde);
                this.vm.detect_finished(ra);
                this.sync_paths(cx);
            },
        );
    }

    fn browse(&mut self, field: PathField, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose folder".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = rx.await
                && let Some(p) = paths.pop()
            {
                let _ = this.update(cx, |this, cx| this.set_path(field, p, cx));
            }
        })
        .detach();
    }

    /// Ignored while the settings are being saved.
    pub fn cancel(&mut self, _cx: &mut Context<Self>) {
        if !self.saving {
            self.ui.events.emit(AppEvent::CloseDialog);
        }
    }

    fn finish(&mut self, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        if let Some(problem) = self.vm.finish_problem() {
            self.error = Some(problem); // keep the wizard open so the user can fix the path
            cx.notify();
            return;
        }
        let Some(result) = self.vm.finish() else { return };
        self.saving = true;
        self.error = None;
        let services = self.ui.services.clone();
        let events = self.ui.events.clone();
        // Everything after the save runs in the background closure: CloseDialog drops this view,
        // so the scan result MUST NOT depend on a UI-thread callback.
        run_bg(
            cx,
            move || -> ServiceResult<()> {
                let token_warning = wizard::persist(&result, services.settings.as_ref())?;
                events.activity(ActivityKind::SettingsSaved, connected_line(&result.settings.romm_url));
                if let Some(warning) = token_warning {
                    events.activity(ActivityKind::Error, warning);
                }
                events.emit(AppEvent::SettingsSaved(Box::new(result.settings.clone())));
                events.emit(AppEvent::CloseDialog);
                if result.scan {
                    match services.scan.scan() {
                        Ok(summary) => events.emit(AppEvent::OpenDialog(DialogRequest::ScanResult(summary))),
                        Err(e) => events.activity(ActivityKind::Error, format!("Scan failed: {e}")),
                    }
                }
                Ok(())
            },
            |this: &mut Self, r, _cx| {
                this.saving = false;
                if let Err(e) = r {
                    this.error = Some(format!("Could not save settings: {e}"));
                }
            },
        );
        cx.notify();
    }

    /// Label above the field, anything else (hint) below it.
    fn field(label: &'static str, field: impl IntoElement) -> Div {
        div().flex().flex_col().gap_1().child(label).child(field)
    }

    fn path_field(&self, label: &'static str, id: &'static str, field: PathField, cx: &mut Context<Self>) -> Div {
        let t = theme::theme(cx);
        let browse =
            dialog_button(id, "Browse\u{2026}", &t).on_click(cx.listener(move |this, _, _, cx| this.browse(field, cx)));
        Self::field(
            label,
            div()
                .flex()
                .gap_2()
                .child(div().flex_1().min_w_0().child(self.input_for(field).clone()))
                .child(browse),
        )
    }

    /// Three bars in the stripe colors, filled up to the current page.
    fn step_bars(&self, t: &Theme) -> Div {
        let step = self.vm.step();
        div()
            .flex()
            .gap_2()
            .children([t.olive, t.yellow, t.orange].into_iter().enumerate().map(|(i, color)| {
                div()
                    .flex_1()
                    .h(px(4.))
                    .rounded(px(2.))
                    .bg(if i < step { color } else { t.control })
            }))
    }

    fn connection_page(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let test_btn = if self.vm.can_test() {
            dialog_button("wiz-test", "Test connection", t).on_click(cx.listener(|this, _, _, cx| this.start_test(cx)))
        } else {
            dialog_button("wiz-test", "Testing\u{2026}", t).disabled(true)
        };
        let status = match self.vm.test() {
            TestState::Ok => Some(note(Icon::Check, t.ok, self.vm.test_status())),
            TestState::Failed(_) => Some(note(Icon::Alert, t.error, self.vm.test_status())),
            TestState::Untested | TestState::Testing => None,
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(Self::field("RomM URL", self.url.clone()))
            .child(
                Self::field("API token", self.token.clone()).child(
                    div()
                        .text_size(px(t.font_size_sm))
                        .text_color(t.text_dim)
                        .child("Kept in the system keyring, never in a file."),
                ),
            )
            .child(div().flex().child(test_btn))
            .children(status)
    }

    fn paths_page(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let detect = dialog_button("wiz-detect", "Detect from RetroArch", t)
            .on_click(cx.listener(|this, _, _, cx| this.detect(cx)));
        let found = self.vm.detect_state();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(self.path_field("ROMs folder", "wiz-browse-roms", PathField::Roms, cx))
            .child(self.path_field("Saves folder", "wiz-browse-saves", PathField::Saves, cx))
            .child(self.path_field("States folder", "wiz-browse-states", PathField::States, cx))
            .child(
                div()
                    .mt_1()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(detect)
                    .children((found == DetectState::Found).then(|| note(Icon::Check, t.ok, "Folders found"))),
            )
            .children(
                (found == DetectState::NotFound)
                    .then(|| note(Icon::Alert, t.warn, "RetroArch not found. Choose the folders by hand.")),
            )
    }

    fn finish_page(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let on = self.vm.scan();
        let rows = self.vm.summary().into_iter().map(|(label, value)| {
            div()
                .flex()
                .child(div().flex_none().w(px(64.)).text_color(t.text_dim).child(label))
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(value)))
        });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child("romhop saves these settings:")
            .child(div().flex().flex_col().gap_1().children(rows))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        Checkbox::new("wiz-scan", on)
                            .on_surface(t.raised)
                            .disabled(self.saving)
                            .label("Scan the local library now")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let on = !this.vm.scan();
                                this.vm.set_scan(on);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .pl_6()
                            .text_size(px(t.font_size_sm))
                            .text_color(t.text_dim)
                            .child("Lets savegames sync for games you already have."),
                    ),
            )
            .children(self.error.clone().map(|e| note(Icon::Alert, t.error, e)))
    }

    fn footer(&mut self, t: &Theme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        if let Some(hint) = self.vm.footer_hint() {
            out.push(
                div()
                    .mr_auto()
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .text_size(px(t.font_size_sm))
                    .text_color(t.text_dim)
                    .child(hint)
                    .into_any_element(),
            );
        }
        out.push(
            dialog_button("wiz-cancel", "Cancel", t)
                .ghost()
                .disabled(self.saving)
                .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)))
                .into_any_element(),
        );
        if self.vm.can_back() {
            out.push(
                dialog_button("wiz-back", "Back", t)
                    .disabled(self.saving)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.vm.back();
                        this.error = None;
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        // One id on every page, so the focus stays on the main button when the page changes.
        let main = |label: &'static str| dialog_button("wiz-next", label, t);
        out.push(
            match self.vm.page() {
                WizardPage::Finish if self.saving => main("Saving\u{2026}").disabled(true),
                WizardPage::Finish => main("Finish")
                    .primary()
                    .on_click(cx.listener(|this, _, _, cx| this.finish(cx))),
                _ if self.vm.next_enabled() => main("Next").primary().on_click(cx.listener(|this, _, _, cx| {
                    if this.vm.next_clicked() == NextAction::StartTest {
                        this.run_test(cx);
                    }
                    cx.notify();
                })),
                _ => main("Next").disabled(true),
            }
            .into_any_element(),
        );
        out
    }
}

impl Render for WizardDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::theme(cx);
        let page = self.vm.page();
        // A new page starts in its first field; the Finish page keeps the focus on the main button.
        if std::mem::replace(&mut self.shown, page) != page {
            match page {
                WizardPage::Connection => window.focus(&self.url.focus_handle(cx), cx),
                WizardPage::Paths => window.focus(&self.roms.focus_handle(cx), cx),
                WizardPage::Finish => {}
            }
        }
        let content = match page {
            WizardPage::Connection => self.connection_page(&t, cx),
            WizardPage::Paths => self.paths_page(&t, cx),
            WizardPage::Finish => self.finish_page(&t, cx),
        };
        let body = div().flex().flex_col().gap_4().child(self.step_bars(&t)).child(content);
        let footer = self.footer(&t, cx);
        Dialog::new(self.vm.title(), 560.)
            .height(390.)
            .aside(self.vm.step_label())
            .body(body)
            .footer(footer)
    }
}
