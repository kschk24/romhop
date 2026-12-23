//! Checkbox selection with shift-range support, shared by the gallery and the upload dialog.
//! Plain click toggles one item and anchors there. Shift-click applies the clicked item's new state
//! to every item between the anchor and the click (in the caller's visible `order`).
//! The anchor stays fixed for the whole Shift hold. After [`RangeSelection::shift_released`] the next
//! shift-click re-anchors (single toggle), so a new range can leave a gap.
use std::collections::BTreeSet;

#[derive(Debug, Clone)]
pub struct RangeSelection<K: Ord + Copy> {
    selected: BTreeSet<K>,
    anchor: Option<K>,
    shift_rearmed: bool,
}

impl<K: Ord + Copy> Default for RangeSelection<K> {
    fn default() -> Self {
        Self {
            selected: BTreeSet::new(),
            anchor: None,
            shift_rearmed: false,
        }
    }
}

impl<K: Ord + Copy> RangeSelection<K> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Click on `id`. `order` = the currently visible items in display order; `locked` items
    /// (e.g. already uploaded) are never changed by a range. Returns the new state of `id`.
    pub fn click(&mut self, id: K, shift: bool, order: &[K], locked: impl Fn(&K) -> bool) -> bool {
        let on = !self.selected.contains(&id);
        let anchor_pos = self
            .anchor
            .filter(|a| *a != id)
            .and_then(|a| order.iter().position(|x| *x == a));
        let target_pos = order.iter().position(|x| *x == id);
        match (shift && !self.shift_rearmed, anchor_pos, target_pos) {
            (true, Some(a), Some(t)) => {
                let (lo, hi) = if a <= t { (a, t) } else { (t, a) };
                for x in &order[lo..=hi] {
                    if !locked(x) {
                        self.set(*x, on);
                    }
                }
            }
            _ => {
                self.set(id, on);
                self.anchor = Some(id);
            }
        }
        self.shift_rearmed = false;
        on
    }

    /// Shift key went up: the next shift-click starts a new range.
    pub fn shift_released(&mut self) {
        self.shift_rearmed = true;
    }

    pub fn set(&mut self, id: K, on: bool) {
        if on {
            self.selected.insert(id);
        } else {
            self.selected.remove(&id);
        }
    }

    pub fn contains(&self, id: &K) -> bool {
        self.selected.contains(id)
    }

    pub fn len(&self) -> usize {
        self.selected.len()
    }

    pub fn is_empty(&self) -> bool {
        self.selected.is_empty()
    }

    /// Drop the selection and the anchor.
    pub fn clear(&mut self) {
        self.selected.clear();
        self.anchor = None;
    }

    /// Like [`Self::clear`] and also forget a pending shift re-arm (new data set).
    pub fn reset(&mut self) {
        self.clear();
        self.shift_rearmed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORDER: [i64; 5] = [1, 2, 3, 4, 5];
    fn none(_: &i64) -> bool {
        false
    }

    #[test]
    fn plain_click_toggles_and_anchors() {
        let mut s = RangeSelection::new();
        assert!(s.click(2, false, &ORDER, none));
        assert!(s.contains(&2));
        assert!(!s.click(2, false, &ORDER, none));
        assert!(s.is_empty());
    }

    #[test]
    fn shift_click_selects_range_both_directions() {
        let mut s = RangeSelection::new();
        s.click(2, false, &ORDER, none);
        s.click(4, true, &ORDER, none);
        assert_eq!((2..=4).filter(|i| s.contains(i)).count(), 3);
        assert!(!s.contains(&1) && !s.contains(&5));
        let mut s = RangeSelection::new();
        s.click(4, false, &ORDER, none);
        s.click(2, true, &ORDER, none);
        assert_eq!(s.len(), 3);
    }

    #[test]
    fn shift_click_without_anchor_toggles_single() {
        let mut s = RangeSelection::new();
        s.click(3, true, &ORDER, none);
        assert_eq!(s.len(), 1);
        assert!(s.contains(&3));
    }

    #[test]
    fn anchor_stays_fixed_during_shift_hold() {
        let mut s = RangeSelection::new();
        s.click(1, false, &ORDER, none);
        s.click(3, true, &ORDER, none);
        s.click(5, true, &ORDER, none);
        assert_eq!(s.len(), 5);
    }

    #[test]
    fn shift_release_reanchors_next_shift_click() {
        let mut s = RangeSelection::new();
        s.click(1, false, &ORDER, none);
        s.shift_released();
        s.click(4, true, &ORDER, none);
        assert_eq!(s.len(), 2);
        assert!(s.contains(&1) && s.contains(&4));
        assert!(!s.contains(&2));
    }

    #[test]
    fn range_uses_clicked_items_new_state_to_deselect() {
        let mut s = RangeSelection::new();
        for i in 1..=5 {
            s.set(i, true);
        }
        s.click(2, false, &ORDER, none); // deselect 2, anchor 2
        assert!(!s.contains(&2));
        s.click(4, true, &ORDER, none); // 4 was on -> new state off, range 2..=4 off
        assert!(!s.contains(&3) && !s.contains(&4));
        assert!(s.contains(&1) && s.contains(&5));
    }

    #[test]
    fn locked_items_skipped_by_range() {
        let mut s = RangeSelection::new();
        s.click(1, false, &ORDER, |x| *x == 2);
        s.click(3, true, &ORDER, |x| *x == 2);
        assert!(s.contains(&1) && s.contains(&3));
        assert!(!s.contains(&2));
    }

    #[test]
    fn range_only_spans_visible_order() {
        let mut s = RangeSelection::new();
        let visible = [1, 3, 5];
        s.click(1, false, &visible, none);
        s.click(5, true, &visible, none);
        assert!(s.contains(&3));
        assert!(!s.contains(&2) && !s.contains(&4));
    }

    #[test]
    fn clear_drops_anchor() {
        let mut s = RangeSelection::new();
        s.click(1, false, &ORDER, none);
        s.clear();
        s.click(3, true, &ORDER, none);
        assert_eq!(s.len(), 1);
    }
}
