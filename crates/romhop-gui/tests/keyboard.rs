//! Keyboard behaviour of the shared widgets, in a headless GPUI window.
use gpui::{
    AppContext as _, Context, Entity, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Render, TestAppContext,
    VisualTestContext, Window, div, prelude::*,
};
use romhop_gui::theme::Theme;
use romhop_gui::widgets::text_input::TextInput;
use romhop_gui::widgets::{Button, Checkbox, focus};

#[derive(Default)]
struct Page {
    clicks: Vec<&'static str>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(Button::new("one", "One").on_click(cx.listener(|p, _, _, _| p.clicks.push("one"))))
            .child(
                Button::new("off", "Off")
                    .disabled(true)
                    .on_click(cx.listener(|p, _, _, _| p.clicks.push("off"))),
            )
            .child(
                Checkbox::new("box", false)
                    .label("Box")
                    .on_click(cx.listener(|p, _, _, _| p.clicks.push("box"))),
            )
    }
}

/// Keyboard clicks fire on key up, so a press needs both events.
fn press(cx: &mut VisualTestContext, key: &'static str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(KeyUpEvent { keystroke });
}

#[gpui::test]
fn tab_reaches_enabled_controls_and_enter_and_space_activate_them(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(Theme::moss_dark());
        focus::bind_keys(cx);
    });
    let (page, cx) = cx.add_window_view(|_, _| Page::default());
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();

    press(cx, "tab");
    press(cx, "enter");
    press(cx, "space");
    // The disabled button is skipped: the next stop is the checkbox.
    press(cx, "tab");
    press(cx, "space");
    press(cx, "enter");
    // And Tab wraps back to the first control; Shift+Tab goes to the last one again.
    press(cx, "tab");
    press(cx, "enter");
    press(cx, "shift-tab");
    press(cx, "enter");

    cx.read(|cx| assert_eq!(page.read(cx).clicks, ["one", "one", "box", "box", "one", "box"]));
}

struct Form {
    input: Entity<TextInput>,
    clicks: usize,
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(Button::new("one", "One").on_click(cx.listener(|f, _, _, _| f.clicks += 1)))
            .child(self.input.clone())
    }
}

#[gpui::test]
fn tab_moves_from_a_button_into_an_input_and_out_again(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::moss_dark()));
    let (form, cx) = cx.add_window_view(|_, cx| Form {
        input: cx.new(|cx| TextInput::new(cx, "Name", false)),
        clicks: 0,
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();

    press(cx, "tab");
    press(cx, "tab");
    cx.simulate_input("ab");
    cx.read(|cx| assert_eq!(form.read(cx).input.read(cx).text(), "ab"));
    press(cx, "shift-tab");
    press(cx, "enter");
    cx.read(|cx| assert_eq!(form.read(cx).clicks, 1));
}
