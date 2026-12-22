//! Highlight movement inside a dropdown menu or a segmented choice (spec §4.5, §4.6).

/// A key that moves the highlight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    Up,
    Down,
    Home,
    End,
}

/// Where the highlight goes from `current`. Rows with `selectable == false` (headings) are skipped;
/// the ends do not wrap. Stays put when there is nowhere to go.
pub fn step(current: usize, selectable: &[bool], dir: Move) -> usize {
    let ok = |i: &usize| selectable.get(*i) == Some(&true);
    let n = selectable.len();
    let found = match dir {
        Move::Up => (0..current.min(n)).rev().find(ok),
        Move::Down => (current + 1..n).find(ok),
        Move::Home => (0..n).find(ok),
        Move::End => (0..n).rev().find(ok),
    };
    found.unwrap_or(current)
}

/// The row highlighted when the menu opens: the set one, else the first selectable one.
pub fn initial(set: Option<usize>, selectable: &[bool]) -> usize {
    set.filter(|i| selectable.get(*i) == Some(&true))
        .or_else(|| selectable.iter().position(|s| *s))
        .unwrap_or(0)
}

/// Typing a letter jumps to the next selectable row after `current` that starts with it, going
/// around once.
pub fn type_ahead<S: AsRef<str>>(current: usize, labels: &[S], selectable: &[bool], typed: char) -> Option<usize> {
    let n = labels.len();
    let typed: Vec<char> = typed.to_lowercase().collect();
    (1..=n)
        .map(|k| (current + k) % n)
        .filter(|i| selectable.get(*i) == Some(&true))
        .find(|i| {
            labels[*i]
                .as_ref()
                .chars()
                .next()
                .is_some_and(|c| c.to_lowercase().eq(typed.iter().copied()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: [bool; 5] = [false, true, true, false, true];

    #[test]
    fn arrows_skip_headings_and_stop_at_the_ends() {
        assert_eq!(step(1, &ROWS, Move::Down), 2);
        assert_eq!(step(2, &ROWS, Move::Down), 4);
        assert_eq!(step(4, &ROWS, Move::Down), 4);
        assert_eq!(step(4, &ROWS, Move::Up), 2);
        assert_eq!(step(1, &ROWS, Move::Up), 1);
        assert_eq!(step(4, &ROWS, Move::Home), 1);
        assert_eq!(step(1, &ROWS, Move::End), 4);
    }

    #[test]
    fn opens_on_the_set_row_or_the_first_one() {
        assert_eq!(initial(Some(4), &ROWS), 4);
        assert_eq!(initial(None, &ROWS), 1);
        assert_eq!(initial(Some(3), &ROWS), 1);
        assert_eq!(initial(None, &[]), 0);
    }

    #[test]
    fn a_letter_jumps_to_the_next_row_starting_with_it() {
        let labels = ["All", "Game Boy", "Genesis", "Nintendo", "gamecube"];
        let all = [true; 5];
        assert_eq!(type_ahead(0, &labels, &all, 'g'), Some(1));
        assert_eq!(type_ahead(1, &labels, &all, 'G'), Some(2));
        assert_eq!(type_ahead(4, &labels, &all, 'g'), Some(1));
        assert_eq!(type_ahead(0, &labels, &all, 'z'), None);
        assert_eq!(type_ahead(0, &[] as &[&str], &[], 'a'), None);
    }
}
