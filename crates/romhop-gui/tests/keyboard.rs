//! Keyboard behaviour of the shared widgets, in a headless GPUI window.
use gpui::{
    AppContext as _, Context, Entity, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, Render,
    ScrollHandle, TestAppContext, VisualTestContext, Window, div, point, prelude::*, px,
};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::shell::Shell;
use romhop_gui::theme::Theme;
use romhop_gui::widgets::text_input::TextInput;
use romhop_gui::widgets::{Button, Checkbox, DropItem, Dropdown, Picked, Scrollbar, Segmented, ThemeCards, focus};
use romhop_ui_model::fakes::Fakes;
use romhop_ui_model::{DialogRequest, Route};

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

struct Menus {
    menu: Entity<Dropdown>,
    picked: Vec<usize>,
    segment: usize,
}

impl Render for Menus {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = cx.entity();
        div().size_full().child(self.menu.clone()).child(
            Segmented::new("mode", ["System", "Light", "Dark"], self.segment).on_change(move |i, _, cx| {
                page.update(cx, |m, cx| {
                    m.segment = i;
                    cx.notify();
                })
            }),
        )
    }
}

#[gpui::test]
fn dropdown_and_segmented_choice_work_by_keyboard(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(Theme::moss_dark());
        focus::bind_keys(cx);
    });
    let (page, cx) = cx.add_window_view(|_, cx| {
        let menu = cx.new(|cx| {
            let mut d = Dropdown::new(cx, 160.);
            let items = ["All", "Game Boy", "Nintendo", "Sega"].map(DropItem::new).to_vec();
            d.set_items(items, cx);
            d
        });
        cx.subscribe(&menu, |m: &mut Menus, _, ev: &Picked, _| m.picked.push(ev.0))
            .detach();
        Menus {
            menu,
            picked: Vec::new(),
            segment: 0,
        }
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let open = |cx: &mut VisualTestContext| cx.read(|cx| page.read(cx).menu.read(cx).is_open());

    press(cx, "tab");
    press(cx, "enter");
    assert!(open(cx));
    press(cx, "down");
    press(cx, "enter");
    assert!(!open(cx));
    // Space opens, End then a letter move the highlight.
    press(cx, "space");
    press(cx, "end");
    press(cx, "n");
    press(cx, "space");
    // Down opens too, Escape closes without picking and the focus stays on the trigger.
    press(cx, "down");
    press(cx, "escape");
    assert!(!open(cx));
    press(cx, "enter");
    assert!(open(cx));
    // Tab closes the menu and moves on to the segmented choice.
    press(cx, "tab");
    assert!(!open(cx));
    press(cx, "right");
    press(cx, "right");
    press(cx, "right");
    press(cx, "left");

    cx.read(|cx| {
        assert_eq!(page.read(cx).picked, [1, 2]);
        assert_eq!(page.read(cx).segment, 1);
    });
}

struct Scroller {
    handle: ScrollHandle,
}

impl Render for Scroller {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .w(px(200.))
            .h(px(100.))
            .child(
                div()
                    .id("area")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.handle)
                    .child(div().h(px(500.))),
            )
            .child(Scrollbar::new("bar", &self.handle))
    }
}

#[gpui::test]
fn dragging_the_scrollbar_thumb_scrolls(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::moss_dark()));
    let handle = ScrollHandle::new();
    let inner = handle.clone();
    let (_, cx) = cx.add_window_view(|_, _| Scroller { handle: inner });
    cx.run_until_parked();

    // Track: x 190..196, y 4..96; the thumb starts at the top and is the 24 px minimum.
    let none = Modifiers::none();
    cx.simulate_mouse_down(point(px(193.), px(10.)), MouseButton::Left, none);
    cx.simulate_mouse_move(point(px(193.), px(300.)), MouseButton::Left, none);
    cx.simulate_mouse_up(point(px(193.), px(300.)), MouseButton::Left, none);
    assert_eq!(handle.offset().y, px(-400.));
}

#[gpui::test]
fn a_click_outside_closes_the_menu(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::moss_dark()));
    let (menu, cx) = cx.add_window_view(|_, cx| {
        let mut d = Dropdown::new(cx, 160.);
        d.set_items(vec![DropItem::new("All")], cx);
        d
    });
    cx.run_until_parked();

    let none = Modifiers::none();
    cx.simulate_click(point(px(20.), px(14.)), none);
    cx.read(|cx| assert!(menu.read(cx).is_open(), "click on the trigger opens"));
    cx.simulate_click(point(px(20.), px(14.)), none);
    cx.read(|cx| assert!(!menu.read(cx).is_open(), "a second click closes"));
    cx.simulate_click(point(px(20.), px(14.)), none);
    cx.simulate_click(point(px(600.), px(600.)), none);
    cx.read(|cx| assert!(!menu.read(cx).is_open(), "a click outside closes"));
}

#[gpui::test]
fn the_route_tabs_are_the_first_tab_stops(cx: &mut TestAppContext) {
    let (events, rx) = romhop_ui_model::channel();
    let ui = Ui {
        services: Fakes::new().services(),
        events,
        platform: std::sync::Arc::new(NullPlatform),
    };
    cx.update(|cx| {
        cx.set_global(Theme::moss_dark());
        cx.set_global(ui.clone());
        focus::bind_keys(cx);
    });
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(ui, rx, None, cx));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();

    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    cx.read(|cx| assert_eq!(shell.read(cx).route, Route::Settings));
    press(cx, "shift-tab");
    press(cx, "space");
    cx.read(|cx| assert_eq!(shell.read(cx).route, Route::Library));
}

#[gpui::test]
fn a_dialog_holds_the_focus_closes_on_escape_and_gives_the_focus_back(cx: &mut TestAppContext) {
    let (events, rx) = romhop_ui_model::channel();
    let ui = Ui {
        services: Fakes::new().services(),
        events,
        platform: std::sync::Arc::new(NullPlatform),
    };
    cx.update(|cx| {
        cx.set_global(Theme::moss_dark());
        cx.set_global(ui.clone());
        focus::bind_keys(cx);
    });
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(ui, rx, None, cx));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let inside =
        |cx: &mut VisualTestContext| cx.update(|window, cx| shell.read(cx).dialog_focus.contains_focused(window, cx));
    // What the app's frame loop does for `on_next_frame`.
    let frame = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
    };

    press(cx, "tab"); // Library tab
    let opener = cx.update(|window, cx| window.focused(cx)).expect("a tab has the focus");
    shell.update(cx, |s, cx| {
        s.open_dialog(DialogRequest::Upload, cx);
        s.open_dialog(DialogRequest::Upload, cx); // queued
    });
    frame(cx);
    for _ in 0..12 {
        press(cx, "tab");
        assert!(inside(cx), "Tab left the dialog");
    }
    for _ in 0..12 {
        press(cx, "shift-tab");
        assert!(inside(cx), "Shift+Tab left the dialog");
    }
    // A click on the backdrop does nothing.
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
    cx.read(|cx| assert!(shell.read(cx).dialog.is_some()));
    assert!(inside(cx));
    press(cx, "escape");
    cx.executor().advance_clock(std::time::Duration::from_millis(100));
    cx.run_until_parked();
    frame(cx);
    cx.read(|cx| assert!(shell.read(cx).dialog.is_some(), "the queued dialog opens"));
    assert!(inside(cx));
    press(cx, "escape");
    cx.executor().advance_clock(std::time::Duration::from_millis(100));
    cx.run_until_parked();
    frame(cx);
    cx.read(|cx| assert!(shell.read(cx).dialog.is_none()));
    cx.update(|window, cx| assert_eq!(window.focused(cx), Some(opener.clone())));
}

struct Cards {
    set: usize,
}

impl Render for Cards {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = cx.entity();
        div()
            .size_full()
            .child(
                ThemeCards::new(
                    "theme",
                    [("moss", "Moss"), ("charcoal", "Charcoal"), ("espresso", "Espresso")],
                    self.set,
                )
                .on_change(move |i, _, cx| {
                    page.update(cx, |c, cx| {
                        c.set = i;
                        cx.notify();
                    })
                }),
            )
            .child(Button::new("after", "After").on_click(cx.listener(|c, _, _, _| c.set = 0)))
    }
}

/// The narrowest control column of the settings form, at a 1080 px window.
struct NarrowCards;

impl Render for NarrowCards {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let options = [("moss", "Moss"), ("charcoal", "Charcoal"), ("espresso", "Espresso")];
        div().w(px(314.)).flex().child(ThemeCards::new("cards", options, 0))
    }
}

#[gpui::test]
fn theme_cards_wrap_instead_of_overflowing(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::moss_dark()));
    let (_, cx) = cx.add_window_view(|_, _| NarrowCards);
    for card in ["theme-card-moss", "theme-card-charcoal", "theme-card-espresso"] {
        let bounds = cx.debug_bounds(card).expect(card);
        assert!(bounds.right() <= px(314.), "{card} ends at {:?}", bounds.right());
    }
}

#[gpui::test]
fn theme_cards_are_one_tab_stop_and_arrows_move(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(Theme::moss_dark());
        focus::bind_keys(cx);
    });
    let (page, cx) = cx.add_window_view(|_, _| Cards { set: 0 });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let set = |cx: &mut VisualTestContext| cx.read(|cx| page.read(cx).set);

    press(cx, "tab");
    press(cx, "right");
    press(cx, "right");
    assert_eq!(set(cx), 2);
    press(cx, "left");
    assert_eq!(set(cx), 1);
    // The next Tab leaves the group.
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(set(cx), 0);
}

#[gpui::test]
fn saving_restyles_the_window_at_once(cx: &mut TestAppContext) {
    let (events, rx) = romhop_ui_model::channel();
    let ui = Ui {
        services: Fakes::new().services(),
        events,
        platform: std::sync::Arc::new(NullPlatform),
    };
    cx.update(|cx| {
        cx.set_global(Theme::moss_dark());
        cx.set_global(ui.clone());
        focus::bind_keys(cx);
    });
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(ui.clone(), rx, None, cx));
    for (mode, want) in [("dark", Theme::espresso_dark()), ("light", Theme::espresso_light())] {
        let mut s = ui.services.settings.load();
        s.theme = "espresso".into();
        s.theme_mode = mode.into();
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.handle(romhop_ui_model::AppEvent::SettingsSaved(Box::new(s)), Some(window), cx);
            });
        });
        cx.read(|cx| assert!(*cx.global::<Theme>() == want, "{mode}"));
    }
}
