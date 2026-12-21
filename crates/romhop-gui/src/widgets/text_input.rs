//! Single-line text input (unit textinput, TASK-072.13). Hand-built: gpui-component targets crates.io
//! gpui 0.2, not gpui-pre. Start from gpui-pre's `examples/input.rs` (EntityInputHandler, IME,
//! selection, clipboard). Keep edit logic in the pure [`TextBuffer`] so it is testable without a window.
use gpui::{Context, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Window, App};

/// Pure editing state (byte offsets on char boundaries).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextBuffer {
    pub text: String,
    /// Selection `start..end`, `start == end` = caret.
    pub selection: std::ops::Range<usize>,
}

impl TextBuffer {
    pub fn new(text: &str) -> Self {
        todo!("textinput: TextBuffer::new {text}")
    }
    /// Replace the selection with `s`, caret after it.
    pub fn insert(&mut self, s: &str) {
        todo!("textinput: insert {s}")
    }
    pub fn backspace(&mut self) {
        todo!("textinput: backspace")
    }
    pub fn delete(&mut self) {
        todo!("textinput: delete")
    }
    pub fn left(&mut self, select: bool) {
        todo!("textinput: left {select}")
    }
    pub fn right(&mut self, select: bool) {
        todo!("textinput: right {select}")
    }
    pub fn home(&mut self, select: bool) {
        todo!("textinput: home {select}")
    }
    pub fn end(&mut self, select: bool) {
        todo!("textinput: end {select}")
    }
    pub fn select_all(&mut self) {
        todo!("textinput: select_all")
    }
    pub fn selected_text(&self) -> &str {
        todo!("textinput: selected_text")
    }
    /// What is drawn: `text`, or one '•' per char when `masked`.
    pub fn display(&self, masked: bool) -> String {
        todo!("textinput: display {masked}")
    }
}

/// Emitted on every edit and on Enter. Subscribe with `cx.subscribe(&input, ..)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextInputEvent {
    Changed(String),
    Submitted(String),
}

/// Create with `cx.new(|cx| TextInput::new(cx, "placeholder", false))`.
pub struct TextInput {
    pub buffer: TextBuffer,
    pub placeholder: String,
    pub masked: bool,
    pub focus: FocusHandle,
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl TextInput {
    pub fn new(cx: &mut Context<Self>, placeholder: &str, masked: bool) -> Self {
        let _ = (cx, placeholder, masked);
        todo!("textinput: new")
    }
    pub fn text(&self) -> &str {
        &self.buffer.text
    }
    /// Programmatic set: no `Changed` event.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        let _ = (text, cx);
        todo!("textinput: set_text")
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TextInput {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        use gpui::ParentElement as _;
        gpui::div().child("todo: text input")
    }
}
