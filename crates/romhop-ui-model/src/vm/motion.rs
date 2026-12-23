//! Gallery tile and download row motion: which changes move, and where something is mid-way.
//! Positions are px relative to the top left corner of the grid or list viewport.
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::time::Duration;

use super::gallery::{GAP, Grid, PAD};

pub const DURATION: Duration = Duration::from_millis(300);

/// The Downloads panel sliding up out of the footer, and back into it.
const OPEN: Duration = Duration::from_millis(350);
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
        if self.opening { OPEN } else { CLOSE }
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
pub const SWAP: Duration = Duration::from_millis(400);
/// The bar, numbers and buttons of the two fade in during this end of [`SWAP`].
const SWAP_FADE: Duration = Duration::from_millis(150);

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
    /// A click on "Move to top".
    MoveToTop,
    /// "Download now": a click, Enter or a drop on the card.
    DownloadNow,
    /// A click on "Remove from queue".
    Remove,
    /// Alt+Up, Alt+Down, Alt+Home or Delete. Held keys would lag behind a slide.
    Key,
}

/// Changes without a cause here never slide (the queue moving on, new rows, "Clear", "Remove all"): the
/// list would never rest.
pub fn motion_for_queue(cause: QueueCause) -> Motion {
    match cause {
        QueueCause::Drop | QueueCause::MoveToTop | QueueCause::DownloadNow | QueueCause::Remove => Motion::Reorder,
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

/// Every change slides for now, search keystrokes included (TASK-075).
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

/// By this progress a rising game has its width on the card.
const NARROW_BY: f32 = 0.6;
/// From this progress on a falling game is below the card and widens to its row.
const WIDEN_FROM: f32 = 0.75;

/// The pose at progress `p` of a swapping game, on whole pixels so that text does not shimmer. Covers and
/// heights follow `p`. A row is as wide as the list and the card ends at the speed graph, which stays visible:
/// so a `rising` game takes the card's width early, and a falling one keeps it until it is below the card.
pub fn swap_step(from: Pose, to: Pose, p: f32, rising: bool) -> Pose {
    let across = if rising {
        (p / NARROW_BY).min(1.)
    } else {
        ((p - WIDEN_FROM) / (1. - WIDEN_FROM)).max(0.)
    };
    let at = |a: f32, b: f32, p: f32| (a + (b - a) * p).round();
    let area = |a: Area, b: Area, across: f32| Area {
        x: at(a.x, b.x, across),
        y: at(a.y, b.y, p),
        w: at(a.w, b.w, across),
        h: at(a.h, b.h, p),
    };
    Pose {
        panel: area(from.panel, to.panel, across),
        cover: area(from.cover, to.cover, p),
        name: area(from.name, to.name, across),
        platform: area(from.platform, to.platform, across),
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
