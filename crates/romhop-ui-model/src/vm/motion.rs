//! Gallery tile and download row motion: which changes move, and where something is mid-way.
//! Positions are px relative to the top left corner of the grid or list viewport.
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::time::Duration;

use super::gallery::{GAP, Grid, PAD};

pub const DURATION: Duration = Duration::from_millis(300);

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
    /// A click on "Download now".
    DownloadNow,
    /// A click on "Remove from queue".
    Remove,
    /// Alt+Up, Alt+Down, Alt+Home, Enter or Delete. Held keys would lag behind a slide.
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
    let left = 1. - (elapsed.as_secs_f32() / DURATION.as_secs_f32()).min(1.);
    1. - left * left * left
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
