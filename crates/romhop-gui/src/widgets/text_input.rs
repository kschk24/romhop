//! Single-line text input (unit textinput, TASK-072.13). Hand-built: gpui-component targets crates.io
//! gpui 0.2, not gpui-pre. Start from gpui-pre's `examples/input.rs` (EntityInputHandler, IME,
//! selection, clipboard). Keep edit logic in the pure [`TextBuffer`] so it is testable without a window.
use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, EventEmitter, FocusHandle, Focusable, Global, GlobalElementId, InteractiveElement as _,
    IntoElement, KeyBinding, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad,
    ParentElement as _, Pixels, Point, Render, Role, ShapedLine, SharedString, StatefulInteractiveElement as _, Style,
    Styled as _, TextRun, UTF16Selection, UnderlineStyle, Window, actions, div, fill, point,
    prelude::FluentBuilder as _, px, relative, size,
};

use crate::theme::Theme;
use crate::widgets::focus::ring;
use crate::widgets::glyph::{Icon, icon};
use crate::widgets::tooltip::tooltip;

actions!(
    text_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        SelectHome,
        SelectEnd,
        Paste,
        Cut,
        Copy,
        Submit
    ]
);

/// Key context the bindings below are scoped to.
const KEY_CONTEXT: &str = "TextInput";

/// Marker: bindings registered once per app.
struct KeysBound;
impl Global for KeysBound {}

/// Register the text-input key bindings (scoped to the `TextInput` key context). Idempotent;
/// [`TextInput::new`] calls it, so callers never need to.
pub fn bind_keys(cx: &mut App) {
    if cx.has_global::<KeysBound>() {
        return;
    }
    cx.set_global(KeysBound);
    let c = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, c),
        KeyBinding::new("delete", Delete, c),
        KeyBinding::new("left", Left, c),
        KeyBinding::new("right", Right, c),
        KeyBinding::new("shift-left", SelectLeft, c),
        KeyBinding::new("shift-right", SelectRight, c),
        KeyBinding::new("home", Home, c),
        KeyBinding::new("end", End, c),
        KeyBinding::new("shift-home", SelectHome, c),
        KeyBinding::new("shift-end", SelectEnd, c),
        // `ctrl-`, not `secondary-`: `KeyBinding::new` parses without a host OS and panics on
        // `secondary-` (gpui-pre 0.3.14). The GUI is Linux-only, where secondary = ctrl.
        KeyBinding::new("ctrl-a", SelectAll, c),
        KeyBinding::new("ctrl-v", Paste, c),
        KeyBinding::new("ctrl-c", Copy, c),
        KeyBinding::new("ctrl-x", Cut, c),
        KeyBinding::new("shift-insert", Paste, c),
        KeyBinding::new("enter", Submit, c),
    ]);
}

/// Pure editing state (byte offsets on char boundaries).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextBuffer {
    pub text: String,
    /// Selection `start..end`, `start == end` = caret.
    pub selection: std::ops::Range<usize>,
}

impl TextBuffer {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            selection: text.len()..text.len(),
        }
    }

    /// Replace the selection with `s`, caret after it.
    pub fn insert(&mut self, s: &str) {
        let (start, end) = self.normalized();
        self.text.replace_range(start..end, s);
        let caret = start + s.len();
        self.selection = caret..caret;
    }

    pub fn backspace(&mut self) {
        if self.has_selection() {
            self.insert("");
        } else {
            let caret = self.caret();
            if caret > 0 {
                self.selection = self.prev_boundary(caret)..caret;
                self.insert("");
            }
        }
    }

    pub fn delete(&mut self) {
        if self.has_selection() {
            self.insert("");
        } else {
            let caret = self.caret();
            if caret < self.text.len() {
                self.selection = caret..self.next_boundary(caret);
                self.insert("");
            }
        }
    }

    /// Shift-extension only grows the selection from its ends; there are no reversed selections.
    pub fn left(&mut self, select: bool) {
        let (start, end) = self.normalized();
        if select {
            let start = self.prev_boundary(start);
            self.selection = start..end;
        } else if self.has_selection() {
            self.selection = start..start;
        } else {
            let caret = self.prev_boundary(start);
            self.selection = caret..caret;
        }
    }

    pub fn right(&mut self, select: bool) {
        let (start, end) = self.normalized();
        if select {
            let end = self.next_boundary(end);
            self.selection = start..end;
        } else if self.has_selection() {
            self.selection = end..end;
        } else {
            let caret = self.next_boundary(end);
            self.selection = caret..caret;
        }
    }

    pub fn home(&mut self, select: bool) {
        let (_, end) = self.normalized();
        self.selection = if select { 0..end } else { 0..0 };
    }

    pub fn end(&mut self, select: bool) {
        let (start, _) = self.normalized();
        let len = self.text.len();
        self.selection = if select { start..len } else { len..len };
    }

    pub fn select_all(&mut self) {
        self.selection = 0..self.text.len();
    }

    pub fn selected_text(&self) -> &str {
        let (start, end) = self.normalized();
        &self.text[start..end]
    }

    /// What is drawn: `text`, or one '•' per char when `masked`.
    pub fn display(&self, masked: bool) -> String {
        if masked {
            "•".repeat(self.text.chars().count())
        } else {
            self.text.clone()
        }
    }

    /// Replace bytes `range` (clamped, snapped to char boundaries) with `s`, caret after it.
    pub fn replace_range(&mut self, range: Range<usize>, s: &str) {
        let len = self.text.len();
        let a = self.floor(range.start.min(len));
        let b = self.floor(range.end.min(len)).max(a);
        self.selection = a..b;
        self.insert(s);
    }

    /// Mouse-drag selection: `anchor..offset` ordered, both snapped to char boundaries.
    pub fn select_between(&mut self, anchor: usize, offset: usize) {
        let len = self.text.len();
        let (a, b) = (self.floor(anchor.min(len)), self.floor(offset.min(len)));
        self.selection = a.min(b)..a.max(b);
    }

    /// Byte offset -> UTF-16 offset (IME / platform input handler units).
    pub fn offset_to_utf16(&self, offset: usize) -> usize {
        self.text[..self.floor(offset.min(self.text.len()))]
            .encode_utf16()
            .count()
    }

    /// UTF-16 offset -> byte offset (clamped to the text length).
    pub fn offset_from_utf16(&self, utf16: usize) -> usize {
        let mut n = 0;
        for (i, ch) in self.text.char_indices() {
            if n >= utf16 {
                return i;
            }
            n += ch.len_utf16();
        }
        self.text.len()
    }

    pub fn range_to_utf16(&self, r: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(r.start)..self.offset_to_utf16(r.end)
    }

    pub fn range_from_utf16(&self, r: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(r.start)..self.offset_from_utf16(r.end)
    }

    /// Byte offset in `text` -> byte offset in [`display`](Self::display) (masked: 3 bytes per '•').
    pub fn display_offset(&self, masked: bool, offset: usize) -> usize {
        let offset = self.floor(offset.min(self.text.len()));
        if masked {
            self.text[..offset].chars().count() * '•'.len_utf8()
        } else {
            offset
        }
    }

    /// Byte offset in the display string -> byte offset in `text`.
    pub fn offset_from_display(&self, masked: bool, display: usize) -> usize {
        if masked {
            let n = display / '•'.len_utf8();
            self.text
                .char_indices()
                .nth(n)
                .map(|(i, _)| i)
                .unwrap_or(self.text.len())
        } else {
            self.floor(display.min(self.text.len()))
        }
    }

    /// Largest char boundary <= `i` (`i` <= len).
    fn floor(&self, mut i: usize) -> usize {
        while !self.text.is_char_boundary(i) {
            i -= 1;
        }
        i
    }

    fn has_selection(&self) -> bool {
        self.selection.start != self.selection.end
    }

    fn caret(&self) -> usize {
        self.selection.end
    }

    /// Selection with start <= end, clamped to the text length.
    fn normalized(&self) -> (usize, usize) {
        let len = self.text.len();
        let a = self.selection.start.min(len);
        let b = self.selection.end.min(len);
        (a.min(b), a.max(b))
    }

    fn prev_boundary(&self, i: usize) -> usize {
        self.text[..i].char_indices().last().map(|(j, _)| j).unwrap_or(0)
    }

    fn next_boundary(&self, i: usize) -> usize {
        self.text[i..]
            .chars()
            .next()
            .map(|c| i + c.len_utf8())
            .unwrap_or(self.text.len())
    }
}

/// Emitted on every edit and on Enter. Subscribe with `cx.subscribe(&input, ..)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextInputEvent {
    Changed(String),
    Submitted(String),
}

/// Create with `cx.new(|cx| TextInput::new(cx, "placeholder", false))` (or [`TextInput::search`]). Click focuses; keys,
/// selection, clipboard (ctrl-a/c/x/v) and IME work once focused. Enter emits `Submitted`.
pub struct TextInput {
    pub buffer: TextBuffer,
    pub placeholder: String,
    pub masked: bool,
    pub focus: FocusHandle,
    /// Shown below the input with an `error` edge; says what to do.
    error: Option<SharedString>,
    disabled: bool,
    /// Search field: magnifier and, once it holds text, a clear button.
    search: bool,
    /// IME composition range (bytes in `buffer.text`), underlined while composing.
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    /// Mouse-drag anchor while the left button is held.
    drag_anchor: Option<usize>,
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl TextInput {
    pub fn new(cx: &mut Context<Self>, placeholder: &str, masked: bool) -> Self {
        bind_keys(cx);
        crate::widgets::focus::bind_keys(cx);
        Self {
            buffer: TextBuffer::default(),
            placeholder: placeholder.to_string(),
            masked,
            focus: cx.focus_handle().tab_stop(true),
            error: None,
            disabled: false,
            search: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            drag_anchor: None,
        }
    }

    pub fn search(cx: &mut Context<Self>, placeholder: &str) -> Self {
        let mut input = Self::new(cx, placeholder, false);
        input.search = true;
        input
    }

    pub fn set_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>) {
        if self.error != error {
            self.error = error;
            cx.notify();
        }
    }

    /// A disabled input takes no focus and no edits.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            self.focus = self.focus.clone().tab_stop(!disabled);
            cx.notify();
        }
    }

    pub fn text(&self) -> &str {
        &self.buffer.text
    }

    /// Programmatic set: no `Changed` event.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.buffer = TextBuffer::new(text);
        self.marked_range = None;
        cx.notify();
    }

    /// Apply a user edit: emits `Changed` when the text actually changed.
    pub fn edit(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut TextBuffer)) {
        let before = self.buffer.text.clone();
        f(&mut self.buffer);
        if self.buffer.text != before {
            cx.emit(TextInputEvent::Changed(self.buffer.text.clone()));
        }
        cx.notify();
    }

    /// Selection-only change: repaint + tell the platform (IME candidate window position).
    fn moved(&mut self, window: &mut Window, cx: &mut Context<Self>, f: impl FnOnce(&mut TextBuffer)) {
        f(&mut self.buffer);
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    /// Text edit from a key/clipboard action: drops any composition, emits `Changed`.
    fn edited(&mut self, window: &mut Window, cx: &mut Context<Self>, f: impl FnOnce(&mut TextBuffer)) {
        self.marked_range = None;
        self.edit(cx, f);
        window.notify_text_input_changed(&self.focus);
    }

    fn backspace(&mut self, _: &Backspace, w: &mut Window, cx: &mut Context<Self>) {
        self.edited(w, cx, TextBuffer::backspace);
    }
    fn delete(&mut self, _: &Delete, w: &mut Window, cx: &mut Context<Self>) {
        self.edited(w, cx, TextBuffer::delete);
    }
    fn left(&mut self, _: &Left, w: &mut Window, cx: &mut Context<Self>) {
        self.moved(w, cx, |b| b.left(false));
    }
    fn right(&mut self, _: &Right, w: &mut Window, cx: &mut Context<Self>) {
        self.moved(w, cx, |b| b.right(false));
    }
    fn select_left(&mut self, _: &SelectLeft, w: &mut Window, cx: &mut Context<Self>) {
        self.moved(w, cx, |b| b.left(true));
    }
    fn select_right(&mut self, _: &SelectRight, w: &mut Window, cx: &mut Context<Self>) {
        self.moved(w, cx, |b| b.right(true));
    }
    fn home(&mut self, _: &Home, w: &mut Window, cx: &mut Context<Self>) {
        self.moved(w, cx, |b| b.home(false));
    }
    fn end(&mut self, _: &End, w: &mut Window, cx: &mut Context<Self>) {
        self.moved(w, cx, |b| b.end(false));
    }
    fn select_home(&mut self, _: &SelectHome, w: &mut Window, cx: &mut Context<Self>) {
        self.moved(w, cx, |b| b.home(true));
    }
    fn select_end(&mut self, _: &SelectEnd, w: &mut Window, cx: &mut Context<Self>) {
        self.moved(w, cx, |b| b.end(true));
    }
    fn select_all(&mut self, _: &SelectAll, w: &mut Window, cx: &mut Context<Self>) {
        self.moved(w, cx, TextBuffer::select_all);
    }

    fn paste(&mut self, _: &Paste, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let line = text.replace(['\r', '\n'], " ");
            self.edited(w, cx, |b| b.insert(&line));
        }
    }

    /// Masked inputs never put the secret on the clipboard.
    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        let sel = self.buffer.selected_text();
        if !self.masked && !sel.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(sel.to_string()));
        }
    }

    fn cut(&mut self, _: &Cut, w: &mut Window, cx: &mut Context<Self>) {
        let sel = self.buffer.selected_text().to_string();
        if self.masked || sel.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(sel));
        self.edited(w, cx, |b| b.insert(""));
    }

    fn submit(&mut self, _: &Submit, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(TextInputEvent::Submitted(self.buffer.text.clone()));
    }

    /// Byte offset in `buffer.text` under the mouse.
    fn index_for_mouse(&self, position: Point<Pixels>) -> usize {
        let (Some(bounds), Some(line)) = (self.last_bounds.as_ref(), self.last_layout.as_ref()) else {
            return self.buffer.text.len();
        };
        if self.buffer.text.is_empty() || position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.buffer.text.len();
        }
        let shown = line.closest_index_for_x(position.x - bounds.left());
        self.buffer.offset_from_display(self.masked, shown)
    }

    fn on_mouse_down(&mut self, ev: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        w.focus(&self.focus, cx);
        let at = self.index_for_mouse(ev.position);
        let anchor = if ev.modifiers.shift {
            self.buffer.selection.start
        } else {
            at
        };
        self.drag_anchor = Some(anchor);
        self.moved(w, cx, |b| b.select_between(anchor, at));
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.drag_anchor = None;
    }

    fn on_mouse_move(&mut self, ev: &MouseMoveEvent, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(anchor) = self.drag_anchor {
            let at = self.index_for_mouse(ev.position);
            self.moved(w, cx, |b| b.select_between(anchor, at));
        }
    }

    /// The IME replaces `range_utf16`, else the composition, else the selection.
    fn target_range(&self, range_utf16: Option<Range<usize>>) -> Range<usize> {
        range_utf16
            .map(|r| self.buffer.range_from_utf16(&r))
            .or(self.marked_range.clone())
            .unwrap_or(self.buffer.selection.clone())
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let r = self.buffer.range_from_utf16(&range_utf16);
        actual_range.replace(self.buffer.range_to_utf16(&r));
        Some(self.buffer.text[r].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.buffer.range_to_utf16(&self.buffer.selection),
            reversed: false,
        })
    }

    fn set_selected_text_range(&mut self, range_utf16: Range<usize>, w: &mut Window, cx: &mut Context<Self>) {
        let r = self.buffer.range_from_utf16(&range_utf16);
        self.moved(w, cx, |b| b.select_between(r.start, r.end));
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.buffer.text.encode_utf16().count())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked_range.as_ref().map(|r| self.buffer.range_to_utf16(r))
    }

    fn unmark_text(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        w.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    /// Typed chars and committed IME text arrive here.
    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let r = self.target_range(range_utf16);
        let line = new_text.replace(['\r', '\n'], "");
        self.edited(w, cx, |b| b.replace_range(r, &line));
    }

    /// IME pre-edit: text goes in (emits `Changed`) and stays marked until committed.
    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let r = self.target_range(range_utf16);
        self.edit(cx, |b| b.replace_range(r.clone(), new_text));
        let start = r.start.min(self.buffer.text.len());
        self.marked_range = (!new_text.is_empty()).then(|| start..start + new_text.len());
        if let Some(sel) = new_selected_range_utf16 {
            let base = self.buffer.offset_to_utf16(start);
            let n = new_text.encode_utf16().count();
            let s = self.buffer.offset_from_utf16(base + sel.start.min(n));
            let e = self.buffer.offset_from_utf16(base + sel.end.min(n));
            self.buffer.select_between(s, e);
        }
        w.notify_text_input_changed(&self.focus);
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let line = self.last_layout.as_ref()?;
        let r = self.buffer.range_from_utf16(&range_utf16);
        let x = |i| line.x_for_index(self.buffer.display_offset(self.masked, i));
        Some(Bounds::from_corners(
            point(bounds.left() + x(r.start), bounds.top()),
            point(bounds.left() + x(r.end), bounds.bottom()),
        ))
    }

    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let local = self.last_bounds?.localize(&p)?;
        let line = self.last_layout.as_ref()?;
        let i = self
            .buffer
            .offset_from_display(self.masked, line.closest_index_for_x(local.x));
        Some(self.buffer.offset_to_utf16(i))
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

fn active_theme(cx: &App) -> Theme {
    cx.try_global::<Theme>().copied().unwrap_or_else(Theme::moss_dark)
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = active_theme(cx);
        let disabled = self.disabled;
        let focused = !disabled && self.focus.is_focused(window);
        let (edge, width) = match (&self.error, focused) {
            _ if disabled => (t.border, 1.),
            (Some(_), _) => (t.error, 2.),
            (None, true) => (t.focus, 2.),
            (None, false) => (t.border_strong, 1.),
        };
        let name: SharedString = self.placeholder.clone().into();
        let text = div()
            .id("text")
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .role(Role::TextInput)
            .aria_label(name)
            .child(TextElement { input: cx.entity() });
        let text = if disabled {
            text
        } else {
            text.key_context(KEY_CONTEXT)
                .track_focus(&self.focus)
                .cursor(CursorStyle::IBeam)
                .on_action(cx.listener(Self::backspace))
                .on_action(cx.listener(Self::delete))
                .on_action(cx.listener(Self::left))
                .on_action(cx.listener(Self::right))
                .on_action(cx.listener(Self::select_left))
                .on_action(cx.listener(Self::select_right))
                .on_action(cx.listener(Self::home))
                .on_action(cx.listener(Self::end))
                .on_action(cx.listener(Self::select_home))
                .on_action(cx.listener(Self::select_end))
                .on_action(cx.listener(Self::select_all))
                .on_action(cx.listener(Self::paste))
                .on_action(cx.listener(Self::copy))
                .on_action(cx.listener(Self::cut))
                .on_action(cx.listener(Self::submit))
                .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
                .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
                .on_mouse_move(cx.listener(Self::on_mouse_move))
        };
        let surface = t.panel;
        let clear = (self.search && !disabled && !self.buffer.text.is_empty()).then(|| {
            div()
                .id("clear-search")
                .flex_none()
                .w(px(24.))
                .h(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(t.radius_sm))
                .bg(t.bg)
                .cursor_pointer()
                .tab_index(0)
                .hover(move |s| s.bg(t.control))
                .focus_visible(move |s| s.shadow(ring(&t, surface)))
                .role(Role::Button)
                .aria_label("Clear search")
                .tooltip(tooltip("Clear search"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.edited(window, cx, |b| *b = TextBuffer::default());
                    window.focus(&this.focus, cx);
                }))
                .child(icon(Icon::Close, t.text_dim))
        });
        let field = div()
            .h(px(28.))
            .flex()
            .items_center()
            .gap_1()
            // The wider edge must not move the text.
            .px(px(10. - width))
            .rounded(px(t.radius_sm))
            .border(px(width))
            .border_color(edge)
            .bg(if disabled { surface } else { t.bg })
            .text_color(if disabled { t.text_dim } else { t.text })
            .text_size(px(t.font_size))
            .when(!disabled && !focused && self.error.is_none(), |s| {
                s.hover(move |s| s.border_color(t.text_dim))
            })
            .children(self.search.then(|| icon(Icon::Search, t.text_dim)))
            .child(text)
            .children(clear);
        div().w_full().flex().flex_col().gap_1().child(field).children(
            self.error
                .clone()
                .map(|message| div().text_size(px(t.font_size_sm)).text_color(t.error).child(message)),
        )
    }
}

/// Paints the shaped line, selection, caret and IME underline; registers the input handler.
struct TextElement {
    input: Entity<TextInput>,
}

struct PrepaintState {
    line: Option<ShapedLine>,
    caret: Option<PaintQuad>,
    selection: Option<PaintQuad>,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let t = active_theme(cx);
        let input = self.input.read(cx);
        let b = &input.buffer;
        let style = window.text_style();
        let empty = b.text.is_empty();
        let (shown, color) = if empty {
            (input.placeholder.clone(), t.text_dim.into())
        } else {
            (b.display(input.masked), style.color)
        };
        let run = TextRun {
            len: shown.len(),
            font: style.font(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = match (&input.marked_range, empty) {
            (Some(m), false) => {
                let (ms, me) = (
                    b.display_offset(input.masked, m.start),
                    b.display_offset(input.masked, m.end),
                );
                [
                    TextRun { len: ms, ..run.clone() },
                    TextRun {
                        len: me - ms,
                        underline: Some(UnderlineStyle {
                            color: Some(run.color),
                            thickness: px(1.),
                            wavy: false,
                        }),
                        ..run.clone()
                    },
                    TextRun {
                        len: shown.len() - me,
                        ..run
                    },
                ]
                .into_iter()
                .filter(|r| r.len > 0)
                .collect()
            }
            _ => vec![run],
        };
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window.text_system().shape_line(shown.into(), font_size, &runs, None);

        let x = |i: usize| {
            if empty {
                px(0.)
            } else {
                line.x_for_index(b.display_offset(input.masked, i))
            }
        };
        let sel = b.selection.clone();
        let (selection, caret) = if sel.start == sel.end {
            let caret = fill(
                Bounds::new(
                    point(bounds.left() + x(sel.end), bounds.top()),
                    size(px(1.5), bounds.size.height),
                ),
                t.accent,
            );
            (None, Some(caret))
        } else {
            let mut hl = t.accent;
            hl.a = 0.35;
            let quad = fill(
                Bounds::from_corners(
                    point(bounds.left() + x(sel.start), bounds.top()),
                    point(bounds.left() + x(sel.end), bounds.bottom()),
                ),
                hl,
            );
            (Some(quad), None)
        };
        PrepaintState {
            line: Some(line),
            caret,
            selection,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.input.read(cx).focus.clone();
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.input.clone()), cx);
        if let Some(sel) = prepaint.selection.take() {
            window.paint_quad(sel);
        }
        let Some(line) = prepaint.line.take() else {
            return;
        };
        let _ = line.paint(
            bounds.origin,
            window.line_height(),
            gpui::TextAlign::Left,
            None,
            window,
            cx,
        );
        if focus.is_focused(window)
            && let Some(caret) = prepaint.caret.take()
        {
            window.paint_quad(caret);
        }
        // Placeholder layout must not be used for hit-testing real text.
        let has_text = !self.input.read(cx).buffer.text.is_empty();
        self.input.update(cx, |input, _| {
            input.last_layout = has_text.then_some(line);
            input.last_bounds = Some(bounds);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::TextBuffer;

    #[test]
    fn utf16_round_trip_on_multibyte_and_astral() {
        let b = TextBuffer::new("aä😀b"); // bytes 0,1,3,7 ; utf16 0,1,2,4
        assert_eq!(b.offset_to_utf16(7), 4);
        assert_eq!(b.offset_from_utf16(4), 7);
        assert_eq!(b.offset_from_utf16(2), 3);
        assert_eq!(b.offset_from_utf16(99), b.text.len());
        assert_eq!(b.range_from_utf16(&(1..2)), 1..3);
    }

    #[test]
    fn replace_range_snaps_and_clamps() {
        let mut b = TextBuffer::new("aäb");
        b.replace_range(2..99, "X"); // 2 is inside 'ä' -> snaps to 1
        assert_eq!(b.text, "aX");
        assert_eq!(b.selection, 2..2);
    }

    #[test]
    fn masked_display_offsets_map_both_ways() {
        let b = TextBuffer::new("äb");
        assert_eq!(b.display_offset(true, 2), 3); // after 'ä' = one dot
        assert_eq!(b.offset_from_display(true, 3), 2);
        assert_eq!(b.offset_from_display(true, 6), 3);
        assert_eq!(b.display_offset(false, 2), 2);
    }

    #[test]
    fn select_between_orders_anchor_and_offset() {
        let mut b = TextBuffer::new("hello");
        b.select_between(4, 1);
        assert_eq!(b.selected_text(), "ell");
    }
}
