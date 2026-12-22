use romhop_gui::widgets::text_input::TextBuffer;

#[test]
fn masked_display_hides_text_one_dot_per_char() {
    let b = TextBuffer::new("rmm_secret");
    assert_eq!(b.display(true), "•".repeat(10));
    assert_eq!(b.display(false), "rmm_secret");
    // multibyte chars: one dot per char, not per byte
    let m = TextBuffer::new("pässwörd");
    assert_eq!(m.display(true).chars().count(), 8);
    assert_eq!(m.text, "pässwörd");
}

#[test]
fn insert_replaces_selection_and_moves_caret() {
    let mut b = TextBuffer::new("abcdef");
    b.selection = 1..4; // "bcd"
    b.insert("XY");
    assert_eq!(b.text, "aXYef");
    assert_eq!(b.selection, 3..3);
}

#[test]
fn backspace_and_delete_respect_char_boundaries() {
    let mut b = TextBuffer::new("aäb");
    b.backspace(); // removes 'b'
    assert_eq!(b.text, "aä");
    b.backspace(); // removes 2-byte 'ä' whole
    assert_eq!(b.text, "a");
    let mut d = TextBuffer::new("äx");
    d.selection = 0..0;
    d.delete(); // removes 'ä' whole
    assert_eq!(d.text, "x");
    d.backspace(); // at start: no-op
    assert_eq!(d.text, "x");
}

#[test]
fn arrows_collapse_selection_and_move_by_char() {
    let mut b = TextBuffer::new("äbc"); // caret starts at end (byte 4)
    b.left(false);
    assert_eq!(b.selection, 3..3); // before 'c'
    b.right(false);
    assert_eq!(b.selection, 4..4);
    b.select_all();
    b.left(false);
    assert_eq!(b.selection, 0..0);
}

#[test]
fn home_end_and_select_all() {
    let mut b = TextBuffer::new("hello");
    b.home(false);
    assert_eq!(b.selection, 0..0);
    b.end(false);
    assert_eq!(b.selection, 5..5);
    b.select_all();
    assert_eq!(b.selected_text(), "hello");
}
