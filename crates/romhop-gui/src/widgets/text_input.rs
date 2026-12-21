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
        Self { text: text.to_string(), selection: text.len()..text.len() }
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
        self.text[i..].chars().next().map(|c| i + c.len_utf8()).unwrap_or(self.text.len())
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
        Self {
            buffer: TextBuffer::default(),
            placeholder: placeholder.to_string(),
            masked,
            focus: cx.focus_handle(),
        }
    }

    pub fn text(&self) -> &str {
        &self.buffer.text
    }

    /// Programmatic set: no `Changed` event.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.buffer = TextBuffer::new(text);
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
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TextInput {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        use gpui::ParentElement as _;
        let shown = if self.buffer.text.is_empty() {
            self.placeholder.clone()
        } else {
            self.buffer.display(self.masked)
        };
        gpui::div().child(shown)
    }
}
