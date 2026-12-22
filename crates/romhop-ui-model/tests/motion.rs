use std::collections::HashSet;
use std::time::Duration;

use romhop_ui_model::vm::gallery::Grid;
use romhop_ui_model::vm::motion::{
    DURATION, Motion, PANEL_TRAVEL, Placed, Shift, Transition, panel_enter, progress, slot, visible,
};

const G: Grid = Grid { cols: 4, tile_w: 150. };

#[test]
fn a_staying_tile_starts_where_it_was_and_ends_in_its_slot() {
    let t = Transition::new(Motion::Slide, vec![Placed { id: 1, x: 300., y: 40. }]).unwrap();
    let start = t.shift(1, (100., 10.), 0.);
    assert_eq!((start.dx, start.dy, start.opacity), (200., 30., 1.));
    let end = t.shift(1, (100., 10.), 1.);
    assert_eq!((end.dx, end.dy), (0., 0.));
}

#[test]
fn entering_fades_in_and_leaving_is_listed() {
    let t = Transition::new(Motion::Slide, vec![Placed { id: 1, x: 0., y: 0. }]).unwrap();
    assert_eq!(t.shift(2, (0., 0.), 0.25).opacity, 0.25);
    assert_eq!(t.leaving(&HashSet::from([2])).map(|p| p.id).collect::<Vec<_>>(), [1]);
    assert_eq!(t.leaving(&HashSet::from([1])).count(), 0);
}

#[test]
fn a_fade_moves_nothing_and_instant_is_no_transition() {
    let from = vec![Placed { id: 1, x: 300., y: 0. }];
    let t = Transition::new(Motion::Fade, from.clone()).unwrap();
    assert_eq!(t.shift(1, (0., 0.), 0.5).dx, 0.);
    assert_eq!(t.leaving(&HashSet::from([1])).count(), 1);
    assert!(Transition::new(Motion::Instant, from).is_none());
}

#[test]
fn only_the_rows_on_screen_are_visible() {
    assert_eq!(visible(1000, G, 0., G.row_h() * 2.), 0..8);
    assert_eq!(visible(1000, G, G.row_h() * 1.5, G.row_h()), 4..12);
    assert_eq!(visible(5, G, 0., 10_000.), 0..5);
    assert_eq!(slot(5, G, 0.).0, slot(1, G, 0.).0);
}

#[test]
fn progress_runs_from_zero_to_done() {
    assert_eq!(progress(Duration::ZERO), 0.);
    assert!(progress(DURATION / 2) > 0.5, "eased out");
    assert_eq!(progress(DURATION * 2), 1.);
}

#[test]
fn the_panel_comes_in_from_the_right_and_settles() {
    let start = panel_enter(Duration::ZERO);
    assert_eq!((start.dx, start.opacity), (PANEL_TRAVEL, 0.));
    assert_eq!(panel_enter(DURATION), Shift::NONE);
}
