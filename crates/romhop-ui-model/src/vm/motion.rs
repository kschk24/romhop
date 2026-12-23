//! Gallery tile and download row motion: which changes move, and where something is mid-way.
//! Positions are px relative to the top left corner of the grid or list viewport.
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::time::Duration;

use super::gallery::{GAP, Grid, PAD};

pub const DURATION: Duration = Duration::from_millis(300);

/// The Downloads panel sliding up out of the footer, and back into it.
pub const PANEL_OPEN: Duration = Duration::from_millis(350);
const CLOSE: Duration = Duration::from_millis(250);

/// One movement of the Downloads panel. Openness is the part of the main area it covers from below.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelSlide {
    opening: bool,
    /// Openness at its start.
    from: f32,
}

impl PanelSlide {
    pub fn new(opening: bool) -> Self {
        Self {
            opening,
            from: if opening { 0. } else { 1. },
        }
    }

    fn takes(self) -> Duration {
        if self.opening { PANEL_OPEN } else { CLOSE }
    }

    pub fn openness(self, elapsed: Duration) -> f32 {
        let to = if self.opening { 1. } else { 0. };
        self.from + (to - self.from) * eased(elapsed, self.takes())
    }

    pub fn done(self, elapsed: Duration) -> bool {
        elapsed >= self.takes()
    }

    /// The movement the other way, from where this one is `elapsed` after its start.
    pub fn reverse(self, elapsed: Duration) -> Self {
        Self {
            opening: !self.opening,
            from: self.openness(elapsed),
        }
    }
}

/// Two games changing places between the download card and "Up next".
pub const SWAP: Duration = Duration::from_millis(600);
/// The bar, numbers and buttons of the two fade in during this end of [`SWAP`].
const SWAP_FADE: Duration = Duration::from_millis(200);

/// How far the detail panel travels in from the right.
pub const PANEL_TRAVEL: f32 = 32.;

/// The opening detail panel, `elapsed` after it appeared. It shares the tiles' clock and easing, so
/// panel and grid read as one movement.
pub fn panel_enter(elapsed: Duration) -> Shift {
    let p = progress(elapsed);
    Shift {
        dx: PANEL_TRAVEL * (1. - p),
        dy: 0.,
        opacity: p,
    }
}

/// What made the tiles change places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutChange {
    /// A keystroke in the search box.
    Search,
    Platform,
    /// Region, language, "Downloaded only", "Clear filters".
    Filter,
    Sort,
    /// The detail panel opened or closed, so the column count changed.
    DetailPanel,
}

/// What changed the download queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueCause {
    /// A row was dropped somewhere else.
    Drop,
    /// "Move to top": a click, Enter, Alt+Home or a drop on the card.
    MoveToTop,
    /// A click on "Remove from queue".
    Remove,
    /// Alt+Up, Alt+Down or Delete. Held keys would lag behind a slide.
    Key,
}

impl QueueCause {
    /// Puts another game on the card by the user's hand, which the two show by changing places.
    pub fn swaps(self) -> bool {
        self == QueueCause::MoveToTop
    }
}

/// Changes without a cause here MUST NOT slide (the queue moving on, new rows, "Clear", "Clear queue"): the
/// list would never rest.
pub fn motion_for_queue(cause: QueueCause) -> Motion {
    match cause {
        QueueCause::Drop | QueueCause::MoveToTop | QueueCause::Remove => Motion::Reorder,
        QueueCause::Key => Motion::Instant,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// The new layout appears at once.
    Instant,
    /// The new tiles fade in over the old ones fading out. Nothing moves.
    Fade,
    /// Tiles that stay slide to their new slot; the others fade in or out.
    Slide,
    /// Rows that stay slide to their new slot; the others appear or go at once.
    Reorder,
}

/// Every change slides for now, search keystrokes included.
pub fn motion_for(_change: LayoutChange) -> Motion {
    Motion::Slide
}

/// A tile or row as it was last on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed<K = i64> {
    pub id: K,
    pub x: f32,
    pub y: f32,
}

/// How to draw a tile relative to its slot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shift {
    pub dx: f32,
    pub dy: f32,
    pub opacity: f32,
}

impl Shift {
    pub const NONE: Shift = Shift {
        dx: 0.,
        dy: 0.,
        opacity: 1.,
    };
}

/// Top left corner of slot `index`.
pub fn slot(index: usize, grid: Grid, scrolled: f32) -> (f32, f32) {
    let col = (index % grid.cols) as f32;
    let row = (index / grid.cols) as f32;
    (PAD + col * (grid.tile_w + GAP), row * grid.row_h() + GAP - scrolled)
}

/// The slot indices that show in a viewport `height` px high, so work does not grow with the library.
pub fn visible(len: usize, grid: Grid, scrolled: f32, height: f32) -> std::ops::Range<usize> {
    let first = (scrolled / grid.row_h()).max(0.) as usize;
    let end = ((scrolled + height) / grid.row_h()).max(0.).ceil() as usize;
    (first * grid.cols).min(len)..(end * grid.cols).min(len)
}

/// Eased progress (ease-out cubic) after `elapsed`; `1.0` means done.
pub fn progress(elapsed: Duration) -> f32 {
    eased(elapsed, DURATION)
}

/// [`progress`] of a movement that takes `total`.
pub fn eased(elapsed: Duration, total: Duration) -> f32 {
    let left = 1. - (elapsed.as_secs_f32() / total.as_secs_f32()).min(1.);
    1. - left * left * left
}

/// How much of the parts that fade in at the end of a swap is there, `elapsed` after it began.
pub fn swap_fade(elapsed: Duration) -> f32 {
    (elapsed.saturating_sub(SWAP - SWAP_FADE).as_secs_f32() / SWAP_FADE.as_secs_f32()).min(1.)
}

/// How a game drawn by the swap takes part in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// From its row onto the card.
    Up,
    /// From the card, or a place on the way, to its row.
    Down,
    /// As `Down`, but its row is scrolled out of the list.
    DownUnseen,
    /// It left the queue: it fades out of the card.
    Off,
}

/// Opacities and weight of one moving game in one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlightLook {
    /// Of its box; 0 lets through what fades in below it.
    pub panel: f32,
    /// Of the edge a row's cover has and the card's has not.
    pub edge: f32,
    /// The name is bold, as on the card.
    pub bold: bool,
    /// Of everything.
    pub opacity: f32,
}

impl FlightLook {
    /// How a game looks before it sets out: the chosen one in its row, the other on the card.
    pub fn resting(way: Way) -> Self {
        let in_row = way == Way::Up;
        Self {
            panel: 1.,
            edge: if in_row { 1. } else { 0. },
            bold: !in_row,
            opacity: 1.,
        }
    }
}

/// The look at progress `p` of a swap, with `fade` from [`swap_fade`]. `from` is the look when the game set out:
/// [`FlightLook::resting`], or what a swap which this one took over had left of it.
pub fn flight_look(way: Way, p: f32, fade: f32, from: FlightLook) -> FlightLook {
    let panel = (from.panel + (1. - from.panel) * p) * (1. - fade);
    let towards = |edge: f32, bold: bool| {
        (
            from.edge + (edge - from.edge) * p,
            if p >= 0.5 { bold } else { from.bold },
        )
    };
    let shown = from.opacity + (1. - from.opacity) * p;
    let gone = from.opacity * (1. - p);
    match way {
        Way::Up => {
            let (edge, bold) = towards(0., true);
            FlightLook {
                panel,
                edge,
                bold,
                opacity: shown,
            }
        }
        Way::Down | Way::DownUnseen => {
            let (edge, bold) = towards(1., false);
            FlightLook {
                panel,
                edge,
                bold,
                opacity: if way == Way::Down { shown } else { gone },
            }
        }
        Way::Off => FlightLook {
            panel: 0.,
            edge: 0.,
            bold: true,
            opacity: gone,
        },
    }
}

/// Opacity of a moving game `elapsed` after it finished or failed on its way.
pub fn leaving_opacity(elapsed: Duration) -> f32 {
    1. - (elapsed.as_secs_f32() / SWAP_FADE.as_secs_f32()).min(1.)
}

/// Above this y a game between the card and a row is not drawn. Only for a row which begins above the list.
/// Beside the cards nothing is cut. On the way down from `cards_bottom` the cut grows to the list's top.
/// It reaches that top when the game reaches its row. `top` is where the game's box is now. For a row that
/// begins beside the cards, the cut grows only on the last stretch. That stretch is twice the hidden part of the row.
pub fn flight_cut(row_top: f32, list_top: f32, cards_bottom: f32, card_top: f32, top: f32) -> Option<f32> {
    let from = if row_top > cards_bottom {
        cards_bottom
    } else {
        (row_top - 2. * (list_top - row_top)).max(card_top)
    };
    let share = ((top - from) / (row_top - from)).clamp(0., 1.);
    (row_top < list_top).then_some(top + (list_top - top) * share)
}

/// The share of a swap after which the box of a game dropped on the cards has the card's width.
const DROPPED_NARROWS: f32 = 0.25;

/// [`swap_step`] of a game whose box is as wide as a row only below the cards. So it does not cover the speed
/// graph beside the card. Going up, it has the card's width when its top reaches `cards_bottom`. Going down,
/// it widens from there. Towards a row that begins beside the cards it does not widen. Its cover and names go evenly.
pub fn flight_pose(way: Way, from: Pose, to: Pose, cards_bottom: f32, p: f32) -> Pose {
    let mut pose = swap_step(from, to, p);
    let (from_y, to_y) = (from.panel.y, to.panel.y);
    // Where on the way the top of the box passes the bottom of the cards, if it does.
    let crosses =
        ((from_y - cards_bottom) * (to_y - cards_bottom) < 0.).then(|| (cards_bottom - from_y) / (to_y - from_y));
    let widened = if way == Way::Up {
        let arrives = crosses.unwrap_or(DROPPED_NARROWS);
        let left = 1. - (p / arrives).min(1.);
        1. - left * left
    } else if to_y <= cards_bottom {
        // A row that begins beside the cards: the box keeps the card's width and fades with it.
        0.
    } else {
        let leaves = crosses.unwrap_or(0.);
        let q = ((p - leaves) / (1. - leaves)).clamp(0., 1.);
        q * q * (3. - 2. * q)
    };
    pose.panel.w = (from.panel.w + (to.panel.w - from.panel.w) * widened).round();
    pose
}

/// A rectangle in px.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Where the parts of one game are: its box, cover, name and platform. A row and the card each have one.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pose {
    pub panel: Area,
    pub cover: Area,
    pub name: Area,
    pub platform: Area,
}

impl Pose {
    /// The same pose with the top left corner of its box at `(x, y)`.
    pub fn at(self, x: f32, y: f32) -> Pose {
        let (dx, dy) = (x - self.panel.x, y - self.panel.y);
        let moved = |a: Area| Area {
            x: a.x + dx,
            y: a.y + dy,
            ..a
        };
        Pose {
            panel: moved(self.panel),
            cover: moved(self.cover),
            name: moved(self.name),
            platform: moved(self.platform),
        }
    }
}

/// The pose at progress `p` of a swapping game, on whole pixels so that text does not shimmer.
pub fn swap_step(from: Pose, to: Pose, p: f32) -> Pose {
    let at = |a: f32, b: f32| (a + (b - a) * p).round();
    let area = |a: Area, b: Area| Area {
        x: at(a.x, b.x),
        y: at(a.y, b.y),
        w: at(a.w, b.w),
        h: at(a.h, b.h),
    };
    Pose {
        panel: area(from.panel, to.panel),
        cover: area(from.cover, to.cover),
        name: area(from.name, to.name),
        platform: area(from.platform, to.platform),
    }
}

/// One running change. `from` is what was on screen when it started, including tiles that were still
/// moving, so a second change picks them up where they are.
#[derive(Debug, Clone)]
pub struct Transition<K = i64> {
    motion: Motion,
    from: Vec<Placed<K>>,
    /// Place of each id in `from`, so a long list costs no search per row.
    index: HashMap<K, usize>,
}

impl<K: Copy + Eq + Hash> Transition<K> {
    /// `None` when there is nothing to animate.
    pub fn new(motion: Motion, from: Vec<Placed<K>>) -> Option<Self> {
        (motion != Motion::Instant).then(|| {
            let index = from.iter().enumerate().map(|(at, f)| (f.id, at)).collect();
            Self { motion, from, index }
        })
    }

    /// The tile `id` whose slot is at `(x, y)`, at progress `p`.
    pub fn shift(&self, id: K, (x, y): (f32, f32), p: f32) -> Shift {
        match self.index.get(&id).map(|at| self.from[*at]) {
            Some(f) if self.motion != Motion::Fade => Shift {
                dx: (f.x - x) * (1. - p),
                dy: (f.y - y) * (1. - p),
                opacity: 1.,
            },
            _ if self.motion == Motion::Reorder => Shift::NONE,
            _ => Shift {
                dx: 0.,
                dy: 0.,
                opacity: p,
            },
        }
    }

    /// Tiles to draw while they fade out: those of `from` which the new layout does not show.
    /// A fade moves nothing, so there every old tile leaves.
    pub fn leaving<'a>(&'a self, stays: &'a HashSet<K>) -> impl Iterator<Item = Placed<K>> + 'a {
        self.from
            .iter()
            .copied()
            .filter(move |f| self.motion == Motion::Fade || !stays.contains(&f.id))
    }
}
