//! Dropdown (spec §4.5): a trigger plus a menu drawn above everything. The owner decides the
//! labels and what is set; the widget handles opening, keys and the highlight.
use gpui::{
    App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, Global, IntoElement, KeyBinding,
    KeyDownEvent, MouseDownEvent, Pixels, Render, Role, ScrollHandle, SharedString, Window, actions, anchored, canvas,
    deferred, div, point, prelude::*, px,
};
use romhop_ui_model::vm::menu::{Move, initial, step, type_ahead};

use super::focus::ring;
use super::glyph::{Icon, icon, icon_stroked};
use super::scrollbar::Scrollbar;
use crate::theme::{text_root, theme};

actions!(dropdown, [MenuUp, MenuDown, MenuHome, MenuEnd, MenuPick, MenuClose]);

/// Row height of the menu, and how many show before it scrolls.
const ROW: f32 = 28.;
const MAX_ROWS: f32 = 10.;

struct KeysBound;
impl Global for KeysBound {}

/// Closed and open menus have their own key context, so a closed dropdown leaves Escape and the
/// arrows other than Down to whoever is around it.
fn bind_keys(cx: &mut App) {
    if cx.has_global::<KeysBound>() {
        return;
    }
    cx.set_global(KeysBound);
    let (closed, open) = (Some("Dropdown"), Some("DropdownOpen"));
    cx.bind_keys([
        KeyBinding::new("enter", MenuPick, closed),
        KeyBinding::new("space", MenuPick, closed),
        KeyBinding::new("down", MenuDown, closed),
        KeyBinding::new("up", MenuUp, open),
        KeyBinding::new("down", MenuDown, open),
        KeyBinding::new("home", MenuHome, open),
        KeyBinding::new("end", MenuEnd, open),
        KeyBinding::new("enter", MenuPick, open),
        KeyBinding::new("space", MenuPick, open),
        KeyBinding::new("escape", MenuClose, open),
    ]);
}

/// One menu row.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DropItem {
    pub label: SharedString,
    pub count: Option<usize>,
    /// The set value (check mark, bold), or the box state of a `checkbox` row.
    pub checked: bool,
    /// Multi-select row: shows a box, and picking it leaves the menu open.
    pub checkbox: bool,
    /// A group title; not selectable.
    pub heading: bool,
}

impl DropItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }

    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn checkbox(mut self) -> Self {
        self.checkbox = true;
        self
    }

    pub fn heading(label: impl Into<SharedString>) -> Self {
        Self {
            heading: true,
            ..Self::new(label)
        }
    }
}

/// The row at this index was picked. For a `checkbox` row the owner flips it and calls
/// [`Dropdown::set_items`] again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picked(pub usize);

pub struct Dropdown {
    label: SharedString,
    /// A non-default value is set: check mark and bold label on the trigger.
    active: bool,
    width: f32,
    items: Vec<DropItem>,
    open: bool,
    highlighted: usize,
    focus: FocusHandle,
    scroll: ScrollHandle,
    /// Where the trigger was last painted: a press on it must not count as "outside".
    trigger: Bounds<Pixels>,
}

impl EventEmitter<Picked> for Dropdown {}

impl Focusable for Dropdown {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Dropdown {
    pub fn new(cx: &mut Context<Self>, width: f32) -> Self {
        bind_keys(cx);
        Self {
            label: SharedString::default(),
            active: false,
            width,
            items: Vec::new(),
            open: false,
            highlighted: 0,
            focus: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            trigger: Bounds::default(),
        }
    }

    pub fn set_label(&mut self, label: impl Into<SharedString>, active: bool, cx: &mut Context<Self>) {
        let label = label.into();
        if self.label != label || self.active != active {
            (self.label, self.active) = (label, active);
            cx.notify();
        }
    }

    pub fn set_width(&mut self, width: f32, cx: &mut Context<Self>) {
        if self.width != width {
            self.width = width;
            cx.notify();
        }
    }

    pub fn set_items(&mut self, items: Vec<DropItem>, cx: &mut Context<Self>) {
        if self.items != items {
            self.items = items;
            self.highlighted = self.highlighted.min(self.items.len().saturating_sub(1));
            cx.notify();
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    fn selectable(&self) -> Vec<bool> {
        self.items.iter().map(|i| !i.heading).collect()
    }

    fn open(&mut self, cx: &mut Context<Self>) {
        let set = self.items.iter().position(|i| i.checked && !i.checkbox);
        self.highlighted = initial(set, &self.selectable());
        self.open = true;
        self.scroll.scroll_to_item(self.highlighted);
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.open = false;
        cx.notify();
    }

    fn highlight(&mut self, row: usize, cx: &mut Context<Self>) {
        self.highlighted = row;
        self.scroll.scroll_to_item(row);
        cx.notify();
    }

    fn go(&mut self, dir: Move, cx: &mut Context<Self>) {
        if self.open {
            let row = step(self.highlighted, &self.selectable(), dir);
            self.highlight(row, cx);
        } else {
            self.open(cx);
        }
    }

    fn pick(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(item) = self.items.get(row).filter(|i| !i.heading) else {
            return;
        };
        if !item.checkbox {
            self.open = false;
        }
        self.highlighted = row;
        cx.emit(Picked(row));
        cx.notify();
    }

    fn row(&self, i: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = theme(cx);
        let item = &self.items[i];
        let lit = i == self.highlighted && !item.heading;
        let base = div()
            .id(("option", i))
            .flex_none()
            .h(px(ROW))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(t.radius_sm));
        if item.heading {
            return base
                .text_size(px(t.font_size_sm))
                .text_color(t.text_dim)
                .child(item.label.clone());
        }
        let mark = if item.checkbox {
            let checked = item.checked;
            div()
                .flex_none()
                .w(px(16.))
                .h(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(t.radius_sm))
                .border(px(1.5))
                .border_color(if checked { t.accent } else { t.border_strong })
                .bg(if checked { t.accent } else { t.bg })
                .when(checked, |s| s.child(icon_stroked(Icon::Check, t.on_accent, 2.)))
        } else {
            div()
                .flex_none()
                .w(px(16.))
                .children(item.checked.then(|| icon_stroked(Icon::Check, t.text, 2.)))
        };
        base.cursor_pointer()
            .when(lit, |s| s.bg(t.control))
            .role(Role::ListBoxOption)
            .aria_label(item.label.clone())
            .aria_selected(item.checked)
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.highlighted != i {
                    this.highlighted = i;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.pick(i, cx)))
            .child(mark)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(item.checked && !item.checkbox, |s| s.font_weight(FontWeight::BOLD))
                    .child(item.label.clone()),
            )
            .children(item.count.map(|n| {
                div()
                    .flex_none()
                    .text_color(if lit { t.text } else { t.text_dim })
                    .child(n.to_string())
            }))
    }
}

impl Render for Dropdown {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        // Tab or a click elsewhere took the focus away.
        if self.open && !self.focus.is_focused(window) {
            self.open = false;
        }
        let this: Entity<Self> = cx.entity();
        let fill = if self.open { t.control_hover } else { t.control };
        let surface = t.panel;
        let trigger = div()
            .id("trigger")
            .w(px(self.width))
            .h(px(28.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap_1()
            .rounded(px(t.radius_sm))
            .bg(fill)
            .text_color(t.text)
            .cursor_pointer()
            .hover(move |s| s.bg(t.control_hover))
            .when(self.focus.is_focused(window) && window.last_input_was_keyboard(), |s| {
                s.shadow(ring(&t, surface))
            })
            .role(Role::ComboBox)
            .aria_label(self.label.clone())
            .aria_expanded(self.open)
            .on_click(cx.listener(|this, ev: &gpui::ClickEvent, window, cx| {
                // Enter and Space arrive as key actions.
                if matches!(ev, gpui::ClickEvent::Keyboard(_)) {
                    return;
                }
                window.focus(&this.focus, cx);
                if this.open { this.close(cx) } else { this.open(cx) }
            }))
            .children(self.active.then(|| icon_stroked(Icon::Check, t.text, 2.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(self.active, |s| s.font_weight(FontWeight::BOLD))
                    .child(self.label.clone()),
            )
            .child(icon(Icon::Down, t.text))
            .child(
                canvas(
                    move |bounds, _, cx| this.update(cx, |d, _| d.trigger = bounds),
                    |_, _, _, _| (),
                )
                .absolute()
                .inset_0(),
            );
        let menu = self.open.then(|| {
            let rows: Vec<_> = (0..self.items.len()).map(|i| self.row(i, cx)).collect();
            let list = div()
                .id("options")
                .flex()
                .flex_col()
                .max_h(px(ROW * MAX_ROWS))
                // The scrollbar lies over the rows: keep the counts clear of it.
                .when(self.items.len() as f32 > MAX_ROWS, |s| s.pr(px(12.)))
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .role(Role::ListBox)
                .children(rows);
            let panel = text_root(div(), cx)
                .id("menu")
                .occlude()
                .mt(px(4.))
                .min_w(px(self.width))
                .max_w(px(320.))
                .p(px(6.))
                .bg(t.raised)
                .border_1()
                .border_color(t.border_strong)
                .rounded(px(t.radius))
                .on_mouse_down_out(cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    if !this.trigger.contains(&ev.position) {
                        this.close(cx);
                    }
                }))
                .child(
                    div()
                        .relative()
                        .child(list)
                        .child(Scrollbar::new("menu-scroll", &self.scroll)),
                );
            deferred(
                anchored()
                    .offset(point(px(0.), px(0.)))
                    .snap_to_window_with_margin(px(8.))
                    .child(panel),
            )
            .with_priority(1)
        });
        div()
            .key_context(if self.open { "DropdownOpen" } else { "Dropdown" })
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &MenuUp, _, cx| this.go(Move::Up, cx)))
            .on_action(cx.listener(|this, _: &MenuDown, _, cx| this.go(Move::Down, cx)))
            .on_action(cx.listener(|this, _: &MenuHome, _, cx| this.go(Move::Home, cx)))
            .on_action(cx.listener(|this, _: &MenuEnd, _, cx| this.go(Move::End, cx)))
            .on_action(cx.listener(|this, _: &MenuPick, _, cx| {
                if this.open {
                    this.pick(this.highlighted, cx);
                } else {
                    this.open(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &MenuClose, _, cx| this.close(cx)))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                let mut chars = ev.keystroke.key.chars();
                let (Some(c), None) = (chars.next(), chars.next()) else {
                    return;
                };
                if !this.open || !c.is_alphanumeric() || ev.keystroke.modifiers.modified() {
                    return;
                }
                let labels: Vec<&str> = this.items.iter().map(|i| i.label.as_ref()).collect();
                if let Some(row) = type_ahead(this.highlighted, &labels, &this.selectable(), c) {
                    this.highlight(row, cx);
                }
                cx.stop_propagation();
            }))
            .flex_none()
            .flex()
            .flex_col()
            .child(trigger)
            .children(menu)
    }
}
