use std::collections::HashSet;
use std::time::Duration;

use romhop_ui_model::vm::gallery::Grid;
use romhop_ui_model::vm::motion::{
    Area, DURATION, FlightLook, Motion, PANEL_TRAVEL, PanelSlide, Placed, Pose, SWAP, Shift, Transition, Way, eased,
    flight_cut, flight_look, flight_pose, leaving_opacity, panel_enter, progress, slot, swap_fade, swap_step, visible,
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

fn pose(x: f32, y: f32, w: f32, h: f32) -> Pose {
    let area = Area { x, y, w, h };
    Pose {
        panel: area,
        cover: area,
        name: area,
        platform: area,
    }
}

#[test]
fn a_swapping_game_goes_from_one_pose_to_the_other_on_whole_pixels() {
    let (row, card) = (pose(10., 300., 24., 32.), pose(21., 50., 75., 100.));
    assert_eq!(swap_step(row, card, 0.), row);
    assert_eq!(swap_step(row, card, 1.), card);
    let half = swap_step(row, card, 0.5);
    assert_eq!(
        half.cover,
        Area {
            x: 16.,
            y: 175.,
            w: 50.,
            h: 66.
        }
    );
    assert_eq!((half.panel.x, half.panel.y, half.panel.h), (16., 175., 66.));
}

#[test]
fn a_pose_moves_as_a_whole() {
    let mut p = pose(10., 300., 24., 32.);
    p.cover.x = 40.;
    let moved = p.at(12., 200.);
    assert_eq!((moved.panel.x, moved.panel.y), (12., 200.));
    assert_eq!((moved.cover.x, moved.cover.y, moved.name.x), (42., 200., 12.));
}

#[test]
fn the_swap_takes_600_ms_and_the_rest_fades_in_at_its_end() {
    assert_eq!(SWAP, Duration::from_millis(600));
    assert_eq!(eased(Duration::ZERO, SWAP), 0.);
    assert!(eased(SWAP / 2, SWAP) > 0.5);
    assert_eq!(eased(SWAP, SWAP), 1.);
    let fade = |ms| swap_fade(Duration::from_millis(ms));
    assert_eq!((fade(0), fade(400), fade(600), fade(900)), (0., 0., 1., 1.));
    assert!((fade(500) - 0.5).abs() < 0.01);
}

#[test]
fn the_downloads_panel_opens_in_350_ms_and_closes_in_250() {
    let ms = Duration::from_millis;
    let open = PanelSlide::new(true);
    assert_eq!((open.openness(ms(0)), open.openness(ms(350))), (0., 1.));
    assert!(open.openness(ms(175)) > 0.5, "eased out");
    assert!(!open.done(ms(349)) && open.done(ms(350)));
    let close = PanelSlide::new(false);
    assert_eq!((close.openness(ms(0)), close.openness(ms(250))), (1., 0.));
    assert!(!close.done(ms(249)) && close.done(ms(250)));
}

#[test]
fn a_reversed_panel_goes_on_from_where_it_is() {
    let ms = Duration::from_millis;
    let open = PanelSlide::new(true);
    let at = open.openness(ms(100));
    let back = open.reverse(ms(100));
    assert_eq!(back.openness(ms(0)), at);
    assert_eq!(back.openness(ms(250)), 0.);
    let again = back.reverse(ms(50));
    assert_eq!(again.openness(ms(0)), back.openness(ms(50)));
    assert_eq!(again.openness(ms(350)), 1.);
}

#[test]
fn a_rising_game_gets_the_look_of_the_card_and_a_falling_one_that_of_a_row() {
    let up = |p, fade| flight_look(Way::Up, p, fade, FlightLook::resting(Way::Up));
    assert_eq!(
        up(0., 0.),
        FlightLook {
            panel: 1.,
            edge: 1.,
            bold: false,
            opacity: 1.
        }
    );
    assert_eq!(
        up(1., 1.),
        FlightLook {
            panel: 0.,
            edge: 0.,
            bold: true,
            opacity: 1.
        }
    );
    let down = |p, fade| flight_look(Way::Down, p, fade, FlightLook::resting(Way::Down));
    assert_eq!(
        down(0., 0.),
        FlightLook {
            panel: 1.,
            edge: 0.,
            bold: true,
            opacity: 1.
        }
    );
    assert_eq!(
        down(1., 1.),
        FlightLook {
            panel: 0.,
            edge: 1.,
            bold: false,
            opacity: 1.
        }
    );
    assert_eq!(
        flight_look(Way::DownUnseen, 0.25, 0., FlightLook::resting(Way::Down)).opacity,
        0.75
    );
    let off = flight_look(Way::Off, 0.25, 0., FlightLook::resting(Way::Off));
    assert_eq!((off.panel, off.edge, off.opacity), (0., 0., 0.75));
}

#[test]
fn a_game_that_turns_back_keeps_the_look_it_had() {
    // Half way up, a fifth of its box already faded.
    let had = FlightLook {
        panel: 0.4,
        edge: 0.3,
        bold: true,
        opacity: 1.,
    };
    let down = |p| flight_look(Way::Down, p, 0., had);
    assert_eq!((down(0.).panel, down(0.).edge, down(0.).bold), (0.4, 0.3, true));
    assert!((down(0.5).panel - 0.7).abs() < 0.001);
    assert!((down(0.5).edge - 0.65).abs() < 0.001);
    assert!(!down(0.5).bold);
    assert_eq!(down(1.).edge, 1.);
}

#[test]
fn a_game_that_left_fades_out() {
    let ms = Duration::from_millis;
    assert_eq!(leaving_opacity(ms(0)), 1.);
    assert!((leaving_opacity(ms(100)) - 0.5).abs() < 0.01);
    assert_eq!(leaving_opacity(ms(200)), 0.);
}

#[test]
fn a_game_of_a_row_partly_above_the_list_is_cut_where_the_list_begins() {
    let (row, list, cards, card) = (190., 200., 180., 60.);
    let cut = |row, y| flight_cut(row, list, cards, card, y);
    assert_eq!(cut(210., 210.), None, "the row is all in the list");
    assert_eq!(cut(row, row), Some(list), "in its row");
    // Beside the cards nothing is cut, so its box keeps its top edge there.
    for y in [card, 120., cards] {
        assert_eq!(cut(row, y), Some(y));
    }
    assert_eq!(cut(row, 185.), Some(192.5));
    // A row that begins beside the cards: the box keeps its top edge until shortly before it arrives.
    assert_eq!(cut(160., card), Some(card));
    assert_eq!(cut(160., 80.), Some(80.));
    assert_eq!(cut(160., 160.), Some(list));
}

#[test]
fn only_below_the_cards_is_a_swapping_game_wider_than_the_card() {
    let card = pose(16., 60., 400., 124.);
    let bottom = 184.;
    for row_y in [228., 268., 468.] {
        let row = pose(16., row_y, 660., 38.);
        for (way, from, to) in [(Way::Up, row, card), (Way::Down, card, row)] {
            assert_eq!(flight_pose(way, from, to, bottom, 0.), from);
            assert_eq!(flight_pose(way, from, to, bottom, 1.), to);
            let mut last = from.panel.w;
            for i in 0..=1000 {
                let step = flight_pose(way, from, to, bottom, i as f32 / 1000.);
                if step.panel.y < bottom {
                    assert_eq!(step.panel.w, card.panel.w, "{way:?} {row_y} {i}");
                }
                // One direction, without a jump at either end of the widening.
                assert!((step.panel.w - last).abs() <= 12., "{way:?} {row_y} {i}");
                last = step.panel.w;
            }
        }
    }
    // A first row scrolled partly out of the list begins beside the cards.
    let hidden = pose(16., 170., 660., 38.);
    for i in 0..=10 {
        let step = flight_pose(Way::Down, card, hidden, bottom, i as f32 / 10.);
        assert_eq!(step.panel.w, 400.);
    }
    // Dropped on the card: it lies over the graph already, and narrows at once.
    let dropped = pose(16., 90., 660., 38.);
    assert_eq!(flight_pose(Way::Up, dropped, card, bottom, 0.25).panel.w, 400.);
}
