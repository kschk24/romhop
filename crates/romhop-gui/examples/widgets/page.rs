//! One page with every shared widget, to check looks and keyboard handling against
//! docs/design/screens/widgets.svg. Used by the `widgets` example and the screenshot test.
use gpui::{AppContext as _, Context, Entity, IntoElement, Render, ScrollHandle, Window, div, prelude::*, px};
use romhop_gui::theme::{text_root, theme};
use romhop_gui::widgets::glyph::{Status, status};
use romhop_gui::widgets::text_input::TextInput;
use romhop_gui::widgets::tooltip::truncated;
use romhop_gui::widgets::{Button, ButtonKind, Checkbox, DropItem, Dropdown, Picked, Scrollbar, Segmented};

pub struct WidgetsPage {
    inputs: [Entity<TextInput>; 4],
    single: Entity<Dropdown>,
    multi: Entity<Dropdown>,
    platform: usize,
    regions: [bool; 3],
    mode: usize,
    checked: bool,
    scroll: ScrollHandle,
}

const PLATFORMS: [(&str, usize); 4] = [
    ("All platforms", 412),
    ("Game Boy", 88),
    ("Nintendo 64", 40),
    ("SNES", 284),
];
const REGIONS: [&str; 3] = ["Europe", "Japan", "USA"];

impl WidgetsPage {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let empty = cx.new(|cx| TextInput::new(cx, "rmm_…", false));
        let search = cx.new(|cx| {
            let mut i = TextInput::search(cx, "Search games");
            i.set_text("zelda", cx);
            i
        });
        let error = cx.new(|cx| {
            let mut i = TextInput::new(cx, "Seconds", false);
            i.set_text("five", cx);
            i.set_error(Some("Enter a number, for example 5".into()), cx);
            i
        });
        let disabled = cx.new(|cx| {
            let mut i = TextInput::new(cx, "Disabled", false);
            i.set_disabled(true, cx);
            i
        });
        let single = cx.new(|cx| Dropdown::new(cx, 176.));
        let multi = cx.new(|cx| Dropdown::new(cx, 176.));
        cx.subscribe(&single, |this: &mut Self, _, ev: &Picked, cx| {
            this.platform = ev.0;
            this.sync(cx);
        })
        .detach();
        cx.subscribe(&multi, |this: &mut Self, _, ev: &Picked, cx| {
            this.regions[ev.0] = !this.regions[ev.0];
            this.sync(cx);
        })
        .detach();
        let mut page = Self {
            inputs: [empty, search, error, disabled],
            single,
            multi,
            platform: 0,
            regions: [true, false, false],
            mode: 0,
            checked: true,
            scroll: ScrollHandle::new(),
        };
        page.sync(cx);
        page
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let set = self.platform;
        self.single.update(cx, |d, cx| {
            let items = PLATFORMS
                .iter()
                .enumerate()
                .map(|(i, (name, n))| DropItem::new(*name).count(*n).checked(i == set))
                .collect();
            d.set_items(items, cx);
            d.set_label(PLATFORMS[set].0, set != 0, cx);
        });
        let regions = self.regions;
        self.multi.update(cx, |d, cx| {
            let items = REGIONS
                .iter()
                .zip(regions)
                .map(|(name, on)| DropItem::new(*name).checkbox().checked(on))
                .collect();
            d.set_items(items, cx);
            let n = regions.iter().filter(|on| **on).count();
            let label = if n == 0 {
                "Regions".to_string()
            } else {
                format!("Regions ({n})")
            };
            d.set_label(label, n > 0, cx);
        });
        cx.notify();
    }
}

impl Render for WidgetsPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let row = || div().flex().flex_wrap().items_center().gap_3();
        let kinds = [
            ("Primary", ButtonKind::Primary),
            ("Secondary", ButtonKind::Secondary),
            ("Danger", ButtonKind::Danger),
            ("Ghost", ButtonKind::Ghost),
        ];
        let buttons = |disabled: bool| {
            row().children(kinds.map(|(label, kind)| {
                Button::new((label, disabled as usize), label)
                    .kind(kind)
                    .disabled(disabled)
            }))
        };
        let toggle = cx.listener(|this: &mut Self, _: &gpui::ClickEvent, _, cx| {
            this.checked = !this.checked;
            cx.notify();
        });
        let page = cx.entity();
        let glyphs = [
            ("Off", Status::Off),
            ("Busy", Status::Busy),
            ("Ok", Status::Ok),
            ("Error", Status::Error),
        ]
        .map(|(label, s)| div().flex().items_center().gap_1().child(status(s, &t)).child(label));
        let list = div()
            .id("list")
            .h(px(100.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children((1..=20).map(|i| div().px_2().child(format!("Row {i}"))));
        text_root(div(), cx)
            .size_full()
            .p_5()
            .flex()
            .flex_col()
            .gap_4()
            .bg(t.panel)
            .child(buttons(false))
            .child(buttons(true))
            .child(
                row()
                    .gap_5()
                    .child(
                        Checkbox::new("on", self.checked)
                            .label("Downloaded only")
                            .on_click(toggle),
                    )
                    .child(Checkbox::new("off", false).label("Off"))
                    .child(Checkbox::new("dis", true).label("Disabled").disabled(true)),
            )
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .children(self.inputs.iter().map(|i| div().w(px(200.)).child(i.clone()))),
            )
            .child(row().child(self.single.clone()).child(self.multi.clone()).child(
                Segmented::new("mode", ["System", "Light", "Dark"], self.mode).on_change(move |i, _, cx| {
                    page.update(cx, |p, cx| {
                        p.mode = i;
                        cx.notify();
                    })
                }),
            ))
            .child(row().gap_5().children(glyphs))
            .child(div().w(px(200.)).child(truncated(
                "cut",
                "A very long game name that does not fit (USA) (Rev 1)",
            )))
            .child(
                div()
                    .relative()
                    .w(px(200.))
                    .bg(t.bg)
                    .child(list)
                    .child(Scrollbar::new("list-bar", &self.scroll)),
            )
    }
}
