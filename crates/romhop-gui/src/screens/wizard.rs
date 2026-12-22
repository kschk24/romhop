//! Screen `wizard`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::wizard`.
use std::path::PathBuf;

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, PathPromptOptions, Render, SharedString, Subscription, Window, div,
    prelude::*,
};
use romhop_ui_model::vm::activity::connected_line;
use romhop_ui_model::vm::wizard::{self, NextAction, TestState, WizardPage, WizardVm};
use romhop_ui_model::{ActivityKind, AppEvent, DialogRequest, ServiceResult};

use crate::widgets::text_input::{TextInput, TextInputEvent};
use crate::widgets::{Button, Checkbox, Dialog};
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
        let path_text = |p: &PathBuf| p.to_string_lossy().into_owned();
        let url = input(cx, "http://romm.local", false, vm.url().to_string());
        let token = input(cx, "rmm_...", true, String::new());
        let roms = input(cx, "/path/to/roms", false, path_text(vm.roms_root()));
        let saves = input(cx, "RetroArch saves", false, path_text(vm.saves_dir()));
        let states = input(cx, "RetroArch states", false, path_text(vm.states_dir()));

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
        let text = p.to_string_lossy().into_owned();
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
            let text = p.to_string_lossy().into_owned();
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
                match ra {
                    Some(d) => this.vm.apply_detect(d),
                    None => this.error = Some("RetroArch not found".into()),
                }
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
        // so the scan result must not depend on a UI-thread callback.
        run_bg(
            cx,
            move || -> ServiceResult<()> {
                wizard::persist(&result, services.settings.as_ref())?;
                events.activity(ActivityKind::SettingsSaved, connected_line(&result.settings.romm_url));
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

    fn row(label: &str, field: AnyElement, cx: &App) -> AnyElement {
        let t = theme::theme(cx);
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .w_32()
                    .text_color(t.text_dim)
                    .child(SharedString::from(label.to_string())),
            )
            .child(div().flex_1().child(field))
            .into_any_element()
    }

    fn path_row(&self, label: &str, id: &'static str, field: PathField, cx: &mut Context<Self>) -> AnyElement {
        let t = theme::theme(cx);
        let input = self.input_for(field).clone();
        let browse = Button::new(id, "Browse\u{2026}")
            .on_surface(t.raised)
            .on_click(cx.listener(move |this, _, _, cx| this.browse(field, cx)));
        Self::row(
            label,
            div()
                .flex()
                .gap_2()
                .child(div().flex_1().child(input))
                .child(browse)
                .into_any_element(),
            cx,
        )
    }

    fn body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme::theme(cx);
        match self.vm.page() {
            WizardPage::Connection => {
                let test_btn = if self.vm.can_test() {
                    Button::new("wiz-test", "Test connection")
                        .on_surface(t.raised)
                        .on_click(cx.listener(|this, _, _, cx| this.start_test(cx)))
                        .into_any_element()
                } else {
                    Button::new("wiz-test", "Testing\u{2026}")
                        .on_surface(t.raised)
                        .disabled(true)
                        .into_any_element()
                };
                let status_color = match self.vm.test() {
                    TestState::Ok => t.ok,
                    TestState::Failed(_) => t.error,
                    _ => t.text_dim,
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(Self::row("RomM URL", self.url.clone().into_any_element(), cx))
                    .child(Self::row("API token", self.token.clone().into_any_element(), cx))
                    .child(
                        div().flex().items_center().gap_3().child(test_btn).child(
                            div()
                                .text_color(status_color)
                                .child(SharedString::from(self.vm.test_status())),
                        ),
                    )
                    .into_any_element()
            }
            WizardPage::Paths => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(self.path_row("ROMs folder", "wiz-browse-roms", PathField::Roms, cx))
                .child(self.path_row("RetroArch saves", "wiz-browse-saves", PathField::Saves, cx))
                .child(self.path_row("RetroArch states", "wiz-browse-states", PathField::States, cx))
                .child(
                    div().child(
                        Button::new("wiz-detect", "Detect from RetroArch")
                            .on_surface(t.raised)
                            .on_click(cx.listener(|this, _, _, cx| this.detect(cx))),
                    ),
                )
                .into_any_element(),
            WizardPage::Finish => {
                let on = self.vm.scan();
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        Checkbox::new("wiz-scan", on)
                            .on_surface(t.raised)
                            .label("Scan local library now to enable save sync for existing games")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let on = !this.vm.scan();
                                this.vm.set_scan(on);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_color(t.text_dim)
                            .child("Click Finish to save your settings."),
                    )
                    .into_any_element()
            }
        }
    }

    fn footer(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = theme::theme(cx);
        let mut out = vec![
            Button::new("wiz-cancel", "Cancel")
                .on_surface(t.raised)
                .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)))
                .into_any_element(),
        ];
        out.push(if self.vm.can_back() {
            Button::new("wiz-back", "Back")
                .on_surface(t.raised)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.vm.back();
                    this.error = None;
                    cx.notify();
                }))
                .into_any_element()
        } else {
            Button::new("wiz-back", "Back")
                .on_surface(t.raised)
                .disabled(true)
                .into_any_element()
        });
        out.push(match self.vm.page() {
            WizardPage::Finish if !self.saving => Button::new("wiz-finish", "Finish")
                .on_surface(t.raised)
                .primary()
                .on_click(cx.listener(|this, _, _, cx| this.finish(cx)))
                .into_any_element(),
            WizardPage::Finish => Button::new("wiz-finish", "Saving\u{2026}")
                .on_surface(t.raised)
                .disabled(true)
                .into_any_element(),
            _ if self.vm.next_enabled() => Button::new("wiz-next", self.vm.next_label())
                .on_surface(t.raised)
                .primary()
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.vm.next_clicked() == NextAction::StartTest {
                        this.run_test(cx);
                    }
                    cx.notify();
                }))
                .into_any_element(),
            _ => Button::new("wiz-next", self.vm.next_label())
                .on_surface(t.raised)
                .disabled(true)
                .into_any_element(),
        });
        out
    }
}

impl Render for WizardDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::theme(cx);
        let title = match self.vm.page() {
            WizardPage::Connection => "romhop setup: Connect to RomM",
            WizardPage::Paths => "romhop setup: Local folders",
            WizardPage::Finish => "romhop setup: Finish",
        };
        let mut body = div().flex().flex_col().gap_3().child(self.body(cx));
        if let Some(err) = &self.error {
            body = body.child(div().text_color(t.error).child(SharedString::from(err.clone())));
        }
        let footer = self.footer(cx);
        Dialog::new(title, 560.).body(body).footer(footer)
    }
}
