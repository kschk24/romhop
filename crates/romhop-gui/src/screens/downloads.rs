//! Screen `downloads`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::downloads`.
//! Look: docs/design/screens/downloads.svg. The title and the top card stay; "Up next" and "Finished" are
//! one virtualized list of equally high rows below them.
//!
//! Each section of the list is one tab stop. Rows of "Up next" are reordered by dragging or with keys;
//! everything that is remembered about a row (focus, drag, hover, slide) goes by its key, never its place.
//! A row dropped on the card starts that game at once; two games changing places there is [`swap`].
mod swap;

use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, DragMoveEvent, Entity, FocusHandle, FontWeight, IntoElement,
    KeyDownEvent, MouseButton, Pixels, Point, Render, Role, SharedString, Stateful, UniformListScrollHandle, Window,
    deferred, div, point, prelude::*, px, relative, uniform_list,
};
use romhop_ui_model::vm::downloads::{
    Art, CLEAR, CLEAR_QUEUE, Card, CardAction, DownloadsVm, EMPTY_TEXT, EMPTY_TITLE, FINISHED, FinishedRow,
    GO_TO_LIBRARY, MOVE_TO_TOP, REMOVE, RowKey, TITLE, TRY_AGAIN, UP_NEXT, WaitingRow, edge_speed, nearest,
    pointed_row, reveal,
};
use romhop_ui_model::vm::gallery::{GridMove, grid_move};
use romhop_ui_model::vm::motion::{self, FlightLook, Placed, Pose, QueueCause, SWAP, Shift, Transition, Way};
use romhop_ui_model::{AppEvent, DownloadService, DownloadsState, EntryId, Rom, Route};

use self::swap::{Flight, Layout, Moving, Part, Swap};
use crate::Ui;
use crate::covers::{CoverLoader, CoverState};
use crate::screens::gallery::GalleryView;
use crate::theme::{text_root, theme};
use crate::widgets::cover::cover_box;
use crate::widgets::focus::ring;
use crate::widgets::glyph::{Icon, icon, icon_stroked};
use crate::widgets::progress::progress_bar;
use crate::widgets::speed_graph::speed_graph;
use crate::widgets::tooltip::{tooltip, truncated};
use crate::widgets::{Button, Scrollable, Scrollbar};

/// Below this window width the card is the narrow one.
const NARROW_BELOW: f32 = 1000.;
/// Every item of the list, section headers included; a row leaves 2 px below itself.
const ITEM_H: f32 = 40.;
const ROW_H: f32 = 38.;
const CARD_H: f32 = 124.;
/// Between the download's card and the speed graph's.
const CARD_GAP: f32 = 8.;
/// Left and right of everything, inside the content panel.
const SIDE: f32 = 16.;
const GRIP_STROKE: f32 = 2.6;
/// How far the focus ring reaches around a row.
const RING: f32 = 4.;
/// The drop line, in the gap between two rows.
const LINE_H: f32 = 2.;

/// What a click on this screen does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Card(CardAction),
    MoveToTop(EntryId),
    Remove(EntryId),
    ClearQueue,
    Retry(i64),
    Clear,
    GoToLibrary,
}

/// Element id of a card button: another action or another game is another button.
fn card_key(action: CardAction, game: Option<i64>) -> SharedString {
    format!("card-{action:?}-{game:?}").into()
}

/// What a dragged row carries.
struct Dragged(EntryId);

/// The running drag of a row.
struct Drag {
    entry: EntryId,
    /// Where on the row it was taken.
    grab: Point<Pixels>,
    /// The pointer, while it is over the list.
    pointer: Option<Point<Pixels>>,
    /// While the pointer is over the card: it is in the upper half.
    on_card: Option<bool>,
    /// When the list was last scrolled because the pointer is near its edge.
    ticked: Option<Instant>,
}

/// The copy of a row that follows the pointer, up and down only. It keeps what the row showed when the drag
/// began, so it stays right when the queue changes. It draws the drop line too: the line would be hidden
/// under it.
struct Ghost {
    view: Entity<DownloadsView>,
    row: WaitingRow,
    cover: Option<Rom>,
}

impl Render for Ghost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let accent = theme(cx).accent;
        let mouse = window.mouse_position();
        let (row, line, shift, width) = self.view.update(cx, |view, cx| {
            let row = view.ghost_row(&self.row, self.cover.as_ref(), cx);
            // GPUI puts this view at the pointer, less where the row was taken: the row moves back from there.
            let shift = view.drag.as_ref().map_or_else(Default::default, |drag| {
                view.copy_origin(mouse, drag.grab) - (mouse - drag.grab)
            });
            (row, view.drop_line(mouse), shift, view.row_width())
        });
        let line = line.map(|at| {
            div()
                .debug_selector(|| "drop-line".into())
                .absolute()
                .left(at.x)
                .top(at.y)
                .w(width)
                .h(px(LINE_H))
                .bg(accent)
        });
        let row = div().relative().left(shift.x).top(shift.y).child(row);
        text_root(div(), cx).relative().w(width).child(row).children(line)
    }
}

/// The focused row of a section, and its place for when the row is gone.
#[derive(Debug, Clone, Copy)]
struct Cursor<K> {
    key: K,
    at: usize,
}

/// A section's cursor on the rows `keys`. `entered`: the section just got the focus. `ringed`: it shows
/// its focus ring. `next` gives the row that takes over from the one at a place. `true`: a focused row
/// left and the focus moved on.
fn follow<K: Copy + PartialEq>(
    cursor: Option<Cursor<K>>,
    keys: &[K],
    entered: bool,
    ringed: bool,
    next: impl Fn(usize) -> Option<usize>,
) -> (Option<Cursor<K>>, bool) {
    let on = |at: usize| keys.get(at).map(|&key| Cursor { key, at });
    match cursor {
        Some(c) => match keys.iter().position(|k| *k == c.key) {
            Some(at) => (on(at), false),
            None if ringed => (next(c.at).and_then(on), true),
            // Nobody saw where the focus was, so it does not move on to another row.
            None => (None, false),
        },
        None if entered => (on(0), false),
        None => (None, false),
    }
}

/// Where an arrow key puts a section's lost cursor: the first row, or the last one for End.
fn cursor_from_nothing<K: Copy>(step: GridMove, keys: &[K]) -> Option<Cursor<K>> {
    let step = if step == GridMove::End { step } else { GridMove::Home };
    let at = grid_move(0, keys.len(), 1, 0, step);
    keys.get(at).map(|&key| Cursor { key, at })
}

/// Rows sliding to new places.
struct Slide {
    rows: Transition<RowKey>,
    start: Instant,
    takes: Duration,
    /// The row which was acted on: painted above the others.
    acted: RowKey,
}

/// What was on screen before a command, for the swap it may start.
struct Before {
    card: Option<i64>,
    card_pose: Option<Pose>,
    /// Where the chosen game is.
    up: Option<Pose>,
    /// That is its place in the list, not one in the air.
    in_row: bool,
    /// Where the games of a running swap are: the command which follows may end it.
    flying: Vec<Moving>,
}

/// What to draw for the game's cover, asking for it if nobody has yet.
fn cover_state(covers: &CoverLoader, rom: Option<&Rom>) -> CoverState {
    rom.map_or(CoverState::Missing, |rom| {
        covers.request_passing(rom);
        covers.get(rom.id).unwrap_or(CoverState::Loading)
    })
}

/// The Downloads screen (Route::Downloads). Handles `Downloads`; every click is one command of
/// `services.downloads`.
pub struct DownloadsView {
    pub ui: Ui,
    vm: DownloadsVm,
    /// The gallery's loader, so a cover is loaded once.
    covers: Arc<CoverLoader>,
    scroll: UniformListScrollHandle,
    /// Rows built for the last frame.
    drawn: usize,
    /// Row under the pointer: its dim texts take the normal color. (A text color set by GPUI's
    /// hover styles does not reach text.)
    hovered: Option<RowKey>,
    drag: Option<Drag>,
    moving: Option<Slide>,
    /// The screen is open: only then can a swap start.
    shown: bool,
    /// Progress of the slide in this frame.
    slid: f32,
    swap: Option<Swap>,
    /// Progress of the swap in this frame, and how far the parts that fade in at its end are.
    swapped: (f32, f32),
    /// Where the parts of the card and the rows were laid out.
    layout: Layout,
    /// The moving games as they were drawn last: a second swap starts from there.
    flying: Vec<Moving>,
    /// Games that finished or failed on their way, fading out where they were since then.
    leaving: Vec<(Moving, Instant)>,
    /// When the panel has slid open.
    rests_at: Option<Instant>,
    /// When a game was last put on the card by the user's hand.
    chose: Option<Instant>,
    /// The two tab stops of the list, and the card's first button.
    up_focus: FocusHandle,
    done_focus: FocusHandle,
    card_focus: FocusHandle,
    up_cursor: Option<Cursor<EntryId>>,
    done_cursor: Option<Cursor<RowKey>>,
    /// The stops that had the focus in the last frame.
    had_focus: (bool, bool),
    /// The focused row is to be scrolled into view.
    reveal: bool,
}

impl DownloadsView {
    pub fn new(ui: Ui, covers: Arc<CoverLoader>, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            ui,
            vm: DownloadsVm::new(),
            covers,
            scroll: UniformListScrollHandle::new(),
            drawn: 0,
            hovered: None,
            drag: None,
            moving: None,
            shown: false,
            slid: 1.,
            swap: None,
            swapped: (1., 1.),
            layout: Layout::default(),
            flying: Vec::new(),
            leaving: Vec::new(),
            rests_at: None,
            chose: None,
            up_focus: cx.focus_handle().tab_stop(true).tab_index(2),
            done_focus: cx.focus_handle().tab_stop(true).tab_index(4),
            card_focus: cx.focus_handle().tab_stop(true),
            up_cursor: None,
            done_cursor: None,
            had_focus: (false, false),
            reveal: false,
        };
        view.refresh(cx);
        view
    }

    /// The gallery repaints when covers arrive: so does this screen.
    pub fn watch_covers(&mut self, gallery: &Entity<GalleryView>, cx: &mut Context<Self>) {
        cx.observe(gallery, |_, _, cx| cx.notify()).detach();
    }

    pub fn vm(&self) -> &DownloadsVm {
        &self.vm
    }

    /// Rows built for the last frame (tests).
    pub fn drawn_rows(&self) -> usize {
        self.drawn
    }

    /// Above this y the moving game `id` is not drawn, if it is cut at all (tests).
    pub fn cut_above(&self, id: i64) -> Option<f32> {
        self.flying.iter().find(|m| m.id == id)?.cut.0
    }

    /// How far the list is scrolled, in px (tests).
    pub fn scrolled(&self) -> f32 {
        self.scroll.scrolled().into()
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        if let AppEvent::Downloads(state) = event {
            self.apply(state, cx);
        }
    }

    fn apply(&mut self, state: &Arc<DownloadsState>, cx: &mut Context<Self>) {
        // The game behind the one being unpacked rises to the card when its turn comes.
        let next = self.vm.starts_next();
        let mut before = next.map(|id| (id, self.before(id)));
        let was = (self.card_game(), self.swap.as_ref().map(|s| s.up));
        let rows = (before.is_some() || was.1.is_some()).then(|| self.positions(cx));
        let downloading = self.vm.downloading();
        let runs = was.1.map_or_else(Vec::new, |up| self.vm.finished_runs(up));
        let changed = self.vm.apply(state);
        let card = self.card_game();
        // Another game took the card from the one on its way.
        if let Some(up) = was.1.filter(|up| card != Some(*up)) {
            // Back from where they are, or show what is.
            let back = self.vm.swaps_back(up, downloading, &runs);
            match card.filter(|id| back && self.flying.iter().any(|m| m.id == *id)) {
                Some(id) => {
                    before = Some((
                        id,
                        Before {
                            card: was.0,
                            ..self.before(id)
                        },
                    ))
                }
                None => {
                    self.end_swap();
                    self.moving = None;
                }
            }
        }
        if changed {
            // The queue moved on: at once. (A click starts its slide after this.)
            self.moving = None;
            // A row that stays keeps its hover; GPUI reports the ones that move under the pointer.
            self.hovered = self.hovered.filter(|h| self.vm.slots().any(|(key, _)| key == *h));
        }
        if let Some(((id, before), rows)) = before.zip(rows)
            && card == Some(id)
            && before.card != card
        {
            self.begin_swap(id, before, cx);
            if self.swap.is_some() {
                self.slide(motion::Motion::Reorder, rows, RowKey::Waiting(EntryId::Game(id)), cx);
            }
        }
        self.drop_the_gone(cx);
        self.load_names(cx);
        cx.notify();
    }

    /// The screen is shown: events may be behind, and none comes while nothing happens.
    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.refresh(cx);
        // Nothing moved while nobody looked.
        self.shown = true;
        self.rests_at = Some(cx.background_executor().now() + motion::PANEL_OPEN);
        self.moving = None;
        self.end_swap();
        self.leaving.clear();
    }

    /// Ends a running drag of a row, when the list cannot take the drop any more.
    pub fn end_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            cx.stop_active_drag(window);
        }
    }

    fn card_game(&self) -> Option<i64> {
        self.vm.card().and_then(|c| c.game)
    }

    fn before(&self, up: i64) -> Before {
        let entry = EntryId::Game(up);
        let row = self.layout.row(up).or_else(|| {
            let at = self.vm.row_of(entry)?;
            self.layout.edge_row(self.slot(at + 1).1 < 0.)
        });
        let flying = self.flying.iter().find(|m| m.id == up).map(|m| m.pose);
        Before {
            card: self.card_game(),
            card_pose: self.layout.card(),
            up: flying.or(row),
            in_row: flying.is_none(),
            flying: self.flying.clone(),
        }
    }

    /// `up` took the card from what `before` shows. Not while the panel is still opening: what was measured is
    /// where the parts are in the window now, not where they will be.
    fn begin_swap(&mut self, up: i64, before: Before, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let resting = self.shown && self.rests_at.is_none_or(|at| now >= at);
        let (Some(from), false) = (before.up.filter(|_| resting), cx.reduce_motion()) else {
            return;
        };
        let in_rows = |id| self.vm.row_of(EntryId::Game(id)).is_some();
        // Games still on their way go on from where they are, under the two which change places now.
        let mut moving = before.flying;
        let take = |moving: &mut Vec<Moving>, id| {
            let at = moving.iter().position(|m| m.id == id)?;
            Some(moving.remove(at))
        };
        let fresh = |id, pose, way| Moving {
            id,
            pose,
            look: FlightLook::resting(way),
            cut: (None, None),
        };
        let from_row = before.in_row;
        let risen = take(&mut moving, up).map_or_else(|| fresh(up, from, Way::Up), |m| Moving { pose: from, ..m });
        let flown = before.card.and_then(|id| take(&mut moving, id));
        // A third game which ended on its way fades out where it is.
        moving.retain(|m| {
            let stays = in_rows(m.id);
            if !stays {
                self.leaving.push((*m, now));
            }
            stays
        });
        let mut old = None;
        if let Some((down, card)) = before.card.zip(before.card_pose) {
            let flying = flown.is_some();
            let down = flown.unwrap_or_else(|| fresh(down, card, Way::Down));
            if in_rows(down.id) {
                moving.push(down);
            } else if flying {
                // It ended on its way: it goes with the box it has, where it is.
                self.leaving.push((down, now));
            } else {
                old = Some((down.id, down.pose));
            }
        }
        moving.push(risen);
        self.flying = moving.clone();
        self.swap = Some(Swap {
            start: now,
            up,
            from_row,
            from: moving,
            old,
        });
    }

    fn end_swap(&mut self) {
        self.swap = None;
        self.flying.clear();
    }

    /// A moving game which finished or failed has no row to go to: it fades out where it is.
    fn drop_the_gone(&mut self, cx: &mut Context<Self>) {
        let card = self.card_game();
        let Some(swap) = &mut self.swap else {
            return;
        };
        let now = cx.background_executor().now();
        let vm = &self.vm;
        let gone = |id| Some(id) != card && vm.row_of(EntryId::Game(id)).is_none();
        self.leaving
            .extend(self.flying.iter().filter(|m| gone(m.id)).map(|m| (*m, now)));
        self.flying.retain(|m| !gone(m.id));
        swap.from.retain(|m| !gone(m.id));
    }

    /// The game is drawn by the swap: nothing on its card or row counts until it has arrived.
    fn in_flight(&self, id: i64, cx: &mut Context<Self>) -> bool {
        let now = cx.background_executor().now();
        self.swap
            .as_ref()
            .is_some_and(|s| s.moves(id) && now.duration_since(s.start) < SWAP)
    }

    /// Whether `action` is one on such a card or row.
    fn on_the_way(&self, action: Action, cx: &mut Context<Self>) -> bool {
        let id = match action {
            Action::Card(_) => self.card_game(),
            Action::MoveToTop(EntryId::Game(id)) | Action::Remove(EntryId::Game(id)) => Some(id),
            _ => None,
        };
        id.is_some_and(|id| self.in_flight(id, cx))
    }

    /// Another screen takes its place.
    pub fn leave(&mut self) {
        self.shown = false;
        self.hovered = None;
        self.moving = None;
        self.end_swap();
        self.leaving.clear();
        self.layout.clear();
    }

    /// The panel is gone from view: its covers do not have to load any more.
    pub fn cancel_covers(&self) {
        self.covers.cancel_passing();
    }

    /// Covers are still loading (tests).
    pub fn covers_loading(&self) -> bool {
        self.covers.busy()
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let state = self.ui.services.downloads.state();
        self.apply(&state, cx);
    }

    fn load_names(&mut self, cx: &mut Context<Self>) {
        let slugs = self.vm.unnamed_platforms();
        if slugs.is_empty() {
            return;
        }
        let library = self.ui.services.library.clone();
        crate::run_bg(
            cx,
            move || {
                slugs
                    .into_iter()
                    .map(|slug| {
                        let name = library.platform_name(&slug);
                        (slug, name)
                    })
                    .collect()
            },
            |this, names, _| this.vm.set_platform_names(names),
        );
    }

    /// One click (public for tests).
    pub fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        let refused = match action {
            Action::MoveToTop(entry) => !self.vm.can_move_to_top(entry),
            Action::ClearQueue => !self.vm.can_clear_queue(),
            _ => false,
        };
        if refused || self.on_the_way(action, cx) {
            return;
        }
        let downloads = self.ui.services.downloads.clone();
        match action {
            Action::Card(CardAction::Pause) => downloads.pause(),
            Action::Card(CardAction::Resume) => downloads.resume(),
            Action::Card(CardAction::Cancel(id)) => downloads.cancel_current(id),
            Action::Card(CardAction::TryAgain) => downloads.retry_problem(),
            Action::Card(CardAction::OpenSettings) => self.ui.events.emit(AppEvent::Navigate(Route::Settings)),
            Action::Card(CardAction::Continue) => downloads.accept_server(),
            Action::Card(CardAction::RemoveOtherServer) => downloads.remove_other_server(),
            Action::MoveToTop(entry) => {
                return self.change(QueueCause::MoveToTop, entry, None, |d| d.move_to_top(entry), cx);
            }
            Action::Remove(entry) => {
                return self.change(QueueCause::Remove, entry, None, |d| d.remove(entry), cx);
            }
            Action::ClearQueue => downloads.remove_waiting(),
            Action::Retry(id) => downloads.retry(id),
            Action::Clear => downloads.clear_finished(),
            Action::GoToLibrary => self.ui.events.emit(AppEvent::Navigate(Route::Library)),
        }
        self.refresh(cx);
    }

    /// One command which moves or removes `entry`, with the motion its cause asks for. `released` is the top
    /// left corner of the dragged copy where it was let go.
    fn change(
        &mut self,
        cause: QueueCause,
        entry: EntryId,
        released: Option<Point<Pixels>>,
        command: impl FnOnce(&dyn DownloadService),
        cx: &mut Context<Self>,
    ) {
        let was = self.vm.row_of(entry);
        if cause.swaps() {
            self.chose = Some(cx.background_executor().now());
        }
        let before = match entry {
            EntryId::Game(id) if cause.swaps() => Some((id, self.before(id))),
            _ => None,
        };
        let mut from = self.positions(cx);
        if let Some(at) = released {
            let rows = self.scroll.0.borrow().base_handle.bounds().origin + point(px(SIDE), px(0.));
            let at_rows = at - rows;
            for placed in from.iter_mut().filter(|p| p.id == RowKey::Waiting(entry)) {
                (placed.x, placed.y) = (at_rows.x.into(), at_rows.y.into());
            }
        }
        command(&*self.ui.services.downloads);
        self.refresh(cx);
        if let Some((id, mut before)) = before
            && self.card_game() == Some(id)
            && before.card != Some(id)
        {
            // A drop on the card: the game starts where the copy was.
            if let (Some(at), Some(row)) = (released, before.up) {
                before.up = Some(row.at(at.x.into(), at.y.into()));
                before.in_row = false;
            }
            self.begin_swap(id, before, cx);
        }
        let motion = match cause {
            // A swap moves the rows too, also when a key started it.
            _ if self.swap.is_some() => motion::Motion::Reorder,
            _ => self.vm.motion_after(cause, entry, was),
        };
        self.slide(motion, from, RowKey::Waiting(entry), cx);
    }

    /// Lets the rows go from `from` to where they are now. `acted` is painted above the others.
    fn slide(&mut self, motion: motion::Motion, mut from: Vec<Placed<RowKey>>, acted: RowKey, cx: &mut Context<Self>) {
        let mut takes = motion::DURATION;
        if let Some(swap) = &self.swap {
            takes = SWAP;
            // A moving game's row is its target: it does not slide as well.
            from.retain(|p| !matches!(p.id, RowKey::Waiting(EntryId::Game(id)) if swap.moves(id)));
        }
        if let Some(rows) = Transition::new(motion, from)
            && !cx.reduce_motion()
        {
            self.moving = Some(Slide {
                rows,
                start: cx.background_executor().now(),
                takes,
                acted,
            });
        }
    }

    /// Where the row in list item `item` belongs, from the top of the list's viewport.
    fn slot(&self, item: usize) -> (f32, f32) {
        (0., item as f32 * ITEM_H - f32::from(self.scroll.scrolled()))
    }

    /// How far from its place the row `key` in item `item` is drawn.
    fn shift(&self, key: RowKey, item: usize, p: f32) -> Shift {
        self.moving
            .as_ref()
            .map_or(Shift::NONE, |slide| slide.rows.shift(key, self.slot(item), p))
    }

    /// Where every row is on screen now, sliding ones included.
    fn positions(&self, cx: &mut Context<Self>) -> Vec<Placed<RowKey>> {
        let p = self.slide_progress(cx);
        self.vm
            .slots()
            .map(|(id, item)| {
                let (x, y) = self.slot(item);
                let shift = self.shift(id, item, p);
                Placed {
                    id,
                    x: x + shift.dx,
                    y: y + shift.dy,
                }
            })
            .collect()
    }

    /// Progress of the running slide; 1 while none runs.
    fn slide_progress(&self, cx: &mut Context<Self>) -> f32 {
        let now = cx.background_executor().now();
        self.moving
            .as_ref()
            .map_or(1., |slide| motion::eased(now.duration_since(slide.start), slide.takes))
    }

    fn step_motion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.slid = self.slide_progress(cx);
        if self.slid >= 1. {
            self.moving = None;
        }
        let now = cx.background_executor().now();
        let elapsed = self.swap.as_ref().map_or(SWAP, |s| now.duration_since(s.start));
        self.swapped = (motion::eased(elapsed, SWAP), motion::swap_fade(elapsed));
        if elapsed >= SWAP {
            self.end_swap();
        }
        self.leaving
            .retain(|(_, since)| motion::leaving_opacity(now.duration_since(*since)) > 0.);
        if self.moving.is_some() || self.swap.is_some() || !self.leaving.is_empty() {
            window.request_animation_frame();
        }
    }

    /// The moving games of this frame. Asked while it is laid out, after the card and the rows.
    fn flights(&mut self, cx: &App) -> Vec<Flight> {
        let now = cx.background_executor().now();
        let list = self.layout.get(Part::List);
        let card = self.layout.card();
        let cards_bottom = card.map_or(0., |c| c.panel.y + c.panel.h);
        let cut = |row: Option<Pose>, now: Pose| {
            let list = list?;
            let top = motion::flight_cut(row?.panel.y, list.y, cards_bottom, card?.panel.y, now.panel.y);
            Some((top, Some(list.y + list.h)))
        };
        let mut drawn: Vec<Moving> = Vec::new();
        // Those which left go under the others.
        for &(mut game, since) in &self.leaving {
            game.look.opacity *= motion::leaving_opacity(now.duration_since(since));
            drawn.push(game);
        }
        let mut moved = Vec::new();
        if let Some(swap) = &self.swap {
            let (p, fade) = self.swapped;
            if let Some((id, pose)) = swap.old {
                let look = motion::flight_look(Way::Off, p, fade, FlightLook::resting(Way::Off));
                drawn.push(Moving {
                    id,
                    pose,
                    look,
                    cut: (None, None),
                });
            }
            for &Moving {
                id, pose: from, look, ..
            } in &swap.from
            {
                // Where it goes, how, and the row whose place in the list may cut it.
                let (to, way, row) = if id == swap.up {
                    // Its row may begin above the list.
                    (card, Way::Up, swap.from_row.then_some(from))
                } else {
                    // A row that is scrolled out of the list is aimed at its edge, and fades on the way there.
                    let row = self
                        .layout
                        .row(id)
                        .filter(|row| list.is_some_and(|l| row.panel.y + row.panel.h > l.y && row.panel.y < l.y + l.h));
                    match (row, self.vm.row_of(EntryId::Game(id))) {
                        (Some(row), _) => (Some(row), Way::Down, Some(row)),
                        (None, Some(at)) => {
                            let edge = self.layout.edge_row(self.slot(at + 1).1 < 0.);
                            (edge, Way::DownUnseen, edge)
                        }
                        (None, None) => continue,
                    }
                };
                let pose = motion::flight_pose(way, from, to.unwrap_or(from), cards_bottom, p);
                let cuts = cut(row, pose);
                let game = Moving {
                    id,
                    pose,
                    look: motion::flight_look(way, p, fade, look),
                    cut: match way {
                        // The chosen game rises out of the list: only its top is cut.
                        Way::Up => (cuts.and_then(|c| c.0), None),
                        _ => cuts.unwrap_or((None, None)),
                    },
                };
                moved.push(game);
                drawn.push(game);
            }
        }
        self.flying = moved;
        drawn
            .into_iter()
            .filter_map(|game| {
                let (rom, name, platform) = self.vm.game(game.id)?;
                let cover = cover_state(&self.covers, rom);
                Some(Flight {
                    game,
                    name: name.to_string(),
                    platform,
                    cover,
                })
            })
            .collect()
    }

    /// Forgets an ended drag, and scrolls while the pointer of a running one is near an edge of the list.
    fn step_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A drag ends by a drop, a release anywhere or Escape; GPUI redraws after each.
        if !cx.has_active_drag() {
            self.drag = None;
        }
        let Some(drag) = &mut self.drag else {
            return;
        };
        let bounds = self.scroll.0.borrow().base_handle.bounds();
        let speed = drag.pointer.map_or(0., |at| {
            edge_speed(f32::from(bounds.bottom() - at.y)) - edge_speed(f32::from(at.y - bounds.top()))
        });
        let (scrolled, max) = (f32::from(self.scroll.scrolled()), f32::from(self.scroll.max_scroll()));
        if speed == 0. || (speed < 0. && scrolled <= 0.) || (speed > 0. && scrolled >= max) {
            drag.ticked = None;
            return;
        }
        let now = cx.background_executor().now();
        let elapsed = drag.ticked.map_or(0., |t| now.duration_since(t).as_secs_f32());
        drag.ticked = Some(now);
        self.scroll.scroll_to_y(px((scrolled + speed * elapsed).clamp(0., max)));
        window.request_animation_frame();
    }

    /// The row and half of it under `at`, a point of the window.
    fn pointed(&self, at: Point<Pixels>) -> (usize, bool) {
        let top = self.scroll.0.borrow().base_handle.bounds().top();
        pointed_row(f32::from(at.y - top) + f32::from(self.scroll.scrolled()), ITEM_H)
    }

    /// Where the drop line is, seen from the top left corner of the copy that follows `mouse`.
    fn drop_line(&self, mouse: Point<Pixels>) -> Option<Point<Pixels>> {
        let drag = self.drag.as_ref()?;
        let (row, lower) = self.pointed(drag.pointer?);
        let gap = self.vm.drop_gap(drag.entry, row, lower)?;
        // The header comes before the rows.
        let y = px((gap + 1) as f32 * ITEM_H - LINE_H - f32::from(self.scroll.scrolled()));
        let bounds = self.scroll.0.borrow().base_handle.bounds();
        // A gap that is scrolled out of the list has no line.
        (y >= px(0.) && y < bounds.size.height).then(|| bounds.origin + point(px(SIDE), y) - (mouse - drag.grab))
    }

    fn row_width(&self) -> Pixels {
        self.scroll.0.borrow().base_handle.bounds().size.width - px(2. * SIDE)
    }

    /// Top left corner of the copy of a row taken at `grab`: in line with the rows, and between the top of the
    /// cards and the bottom of the list.
    fn copy_origin(&self, mouse: Point<Pixels>, grab: Point<Pixels>) -> Point<Pixels> {
        let list = self.scroll.0.borrow().base_handle.bounds();
        let top = self.layout.get(Part::Card).map_or(list.top(), |card| px(card.y));
        let y = (mouse.y - grab.y).max(top).min(list.bottom() - px(ROW_H));
        point(list.left() + px(SIDE), y)
    }

    /// Where a pointer at the height of `at` drops: in the list, or on the download card, then `Some(true)` in
    /// its upper half. Only the height counts, as the copy does not move sideways. Everything below the cards
    /// is the list: the gaps around it drop at its first and last row in view.
    fn drop_area(&self, at: Point<Pixels>) -> (Option<Point<Pixels>>, Option<bool>) {
        let y = f32::from(at.y);
        let card = self.layout.get(Part::Card);
        let on_card = card.filter(|c| y >= c.y && y < c.y + c.h).map(|c| y < c.y + c.h / 2.);
        let in_list = self.layout.get(Part::List).and_then(|list| {
            let from = card.map_or(list.y, |c| c.y + c.h);
            let y = y.max(list.y).min(list.y + list.h - 1.);
            (f32::from(at.y) >= from).then(|| point(at.x, px(y)))
        });
        (in_list, on_card)
    }

    /// The row is let go on the panel.
    fn drop_row(&mut self, entry: EntryId, at: Point<Pixels>, cx: &mut Context<Self>) {
        // The drag was ended meanwhile.
        let Some(Drag { grab, .. }) = self.drag.take() else {
            return;
        };
        let released = Some(self.copy_origin(at, grab));
        match self.drop_area(at) {
            (Some(at), _) => {
                let (row, lower) = self.pointed(at);
                let Some(before) = self.vm.drop_target(entry, row, lower) else {
                    return cx.notify();
                };
                let command = |d: &dyn DownloadService| d.move_before(entry, before);
                self.change(QueueCause::Drop, entry, released, command, cx);
            }
            // "Move to top". A game that started or left meanwhile cannot be chosen.
            (_, Some(_)) if self.vm.can_drop_on_card(entry) => {
                let top = |d: &dyn DownloadService| d.move_to_top(entry);
                self.change(QueueCause::MoveToTop, entry, released, top, cx);
            }
            _ => cx.notify(),
        }
    }

    /// Keeps each section's cursor on its row. A focused row that is gone hands the focus to the next one,
    /// else the one before, else the card; without a ring on it the section just loses its cursor.
    fn follow_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let up = self.up_focus.is_focused(window);
        let done = self.done_focus.is_focused(window);
        // Tabbing into a section shows its focused row.
        let entered = (up && !self.had_focus.0, done && !self.had_focus.1);
        self.had_focus = (up, done);
        let keyboard = window.last_input_was_keyboard();
        let keys = self.up_keys();
        let (cursor, moved_up) = follow(self.up_cursor, &keys, entered.0, up && keyboard, |at| {
            self.vm.focus_after_remove(at)
        });
        self.up_cursor = cursor;
        let keys = self.done_keys();
        let (cursor, moved_done) = follow(self.done_cursor, &keys, entered.1, done && keyboard, |at| {
            nearest(at, keys.len())
        });
        self.done_cursor = cursor;
        if (moved_up && self.up_cursor.is_none()) || (moved_done && self.done_cursor.is_none()) {
            window.focus(&self.card_focus, cx);
        }
        self.reveal |= entered.0 || entered.1 || moved_up || moved_done;
        // For the keyboard only: the list never jumps under the pointer.
        if std::mem::take(&mut self.reveal) && keyboard {
            self.reveal_cursor(up, done);
        }
    }

    fn reveal_cursor(&self, up: bool, done: bool) {
        let cursor = match (up, done) {
            (true, _) => self.up_cursor.map(|c| (RowKey::Waiting(c.key), c.at)),
            (_, true) => self.done_cursor.map(|c| (c.key, c.at)),
            _ => None,
        };
        let Some((key, at)) = cursor else {
            return;
        };
        let height = f32::from(self.scroll.viewport_height());
        let Some((_, item)) = self.vm.slots().find(|(k, _)| *k == key) else {
            return;
        };
        // The first row of a section brings its header along.
        let top = if at == 0 {
            (item - 1) as f32 * ITEM_H
        } else {
            item as f32 * ITEM_H - RING
        };
        let bottom = item as f32 * ITEM_H + ROW_H + RING;
        if height > 0. {
            self.scroll
                .scroll_to_y(px(reveal(f32::from(self.scroll.scrolled()), height, top, bottom)));
        }
    }

    /// The keys of the two sections. `true`: handled.
    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let m = ev.keystroke.modifiers;
        if m.control || m.shift || m.platform {
            return false;
        }
        let key = ev.keystroke.key.as_str();
        let step = match key {
            "up" => Some(GridMove::Up),
            "down" => Some(GridMove::Down),
            "home" => Some(GridMove::Home),
            "end" => Some(GridMove::End),
            _ => None,
        };
        if self.up_focus.is_focused(window) {
            let Some(cursor) = self.up_cursor else {
                let Some(step) = step.filter(|_| !m.alt) else {
                    return false;
                };
                self.up_cursor = cursor_from_nothing(step, &self.up_keys());
                return self.keyed(cx);
            };
            let entry = cursor.key;
            match (m.alt, key, step) {
                (true, "up" | "down", _) => {
                    if let Some(before) = self.vm.step_target(entry, key == "up") {
                        self.change(QueueCause::Key, entry, None, |d| d.move_before(entry, before), cx);
                    }
                }
                (true, "home", _) | (false, "enter", _) => {
                    // Not while held: each repeat would put another game on the card. Nor right after one,
                    // whether anything moves or not: the focus is on a row nobody chose.
                    let now = cx.background_executor().now();
                    let just = self.chose.is_some_and(|at| now.duration_since(at) < SWAP);
                    if !ev.is_held && !just && self.vm.can_move_to_top(entry) {
                        self.change(QueueCause::MoveToTop, entry, None, |d| d.move_to_top(entry), cx);
                    }
                }
                (false, "delete", _) => {
                    // Not while held: it would empty the list.
                    if !ev.is_held {
                        self.change(QueueCause::Key, entry, None, |d| d.remove(entry), cx);
                    }
                }
                (false, _, Some(step)) => {
                    let rows = self.vm.waiting_rows();
                    let at = grid_move(cursor.at, rows.len(), 1, 0, step);
                    self.up_cursor = rows.get(at).map(|r| Cursor { key: r.id, at });
                }
                _ => return false,
            }
        } else if self.done_focus.is_focused(window) && !m.alt {
            let Some(cursor) = self.done_cursor else {
                let Some(step) = step else {
                    return false;
                };
                self.done_cursor = cursor_from_nothing(step, &self.done_keys());
                return self.keyed(cx);
            };
            let rows = self.vm.finished_rows();
            match (key, step) {
                ("enter", _) => {
                    if let Some(id) = self.vm.retry_of(cursor.key) {
                        self.act(Action::Retry(id), cx);
                    }
                }
                (_, Some(step)) => {
                    let at = grid_move(cursor.at, rows.len(), 1, 0, step);
                    self.done_cursor = rows.get(at).map(|r| Cursor { key: r.key(), at });
                }
                _ => return false,
            }
        } else {
            return false;
        }
        self.keyed(cx)
    }

    /// After a key that was handled: the focused row is scrolled into view.
    fn keyed(&mut self, cx: &mut Context<Self>) -> bool {
        self.reveal = true;
        cx.notify();
        true
    }

    fn up_keys(&self) -> Vec<EntryId> {
        self.vm.waiting_rows().iter().map(|r| r.id).collect()
    }

    fn done_keys(&self) -> Vec<RowKey> {
        self.vm.finished_rows().iter().map(FinishedRow::key).collect()
    }

    fn hover(&mut self, key: RowKey, over: bool, cx: &mut Context<Self>) {
        if over {
            self.hovered = Some(key);
        } else if self.hovered == Some(key) {
            self.hovered = None;
        }
        cx.notify();
    }

    fn button(
        &self,
        id: impl Into<gpui::ElementId>,
        label: &'static str,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new(id, label).on_click(cx.listener(move |this, _, _, cx| this.act(action, cx)))
    }

    /// The cover in a box, or the gallery's placeholder.
    fn cover(&self, rom: Option<&Rom>, w: f32, h: f32, cx: &mut Context<Self>) -> Div {
        cover_box(cover_state(&self.covers, rom), w, h, false, &theme(cx))
    }

    /// The cover of a row. Its edge keeps the placeholder visible on the row's hover fill, which is the
    /// placeholder's color in the light theme.
    fn row_cover(&self, rom: Option<&Rom>, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let cover = self.cover(rom, 24., 32., cx);
        cover.relative().child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(t.radius))
                .border_1()
                .border_color(t.border_strong),
        )
    }

    /// The card takes the dragged row; `true`: the pointer is in its upper half.
    fn drop_offer(&self) -> Option<bool> {
        let drag = self.drag.as_ref()?;
        drag.on_card.filter(|_| self.vm.can_drop_on_card(drag.entry))
    }

    fn card(&self, card: &Card, narrow: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = theme(cx);
        // The game which is drawn by the swap, and how much of the rest is there.
        let arriving = self.swap.as_ref().is_some_and(|s| card.game == Some(s.up));
        let (own, extras) = if arriving { (0., self.swapped.1) } else { (1., 1.) };
        let graph_w = if narrow { 200. } else { 380. };
        let art = match &card.art {
            Art::Cover(rom) => self.cover(rom.as_deref(), 75., 100., cx).into_any_element(),
            Art::Update => div()
                .w(px(75.))
                .h(px(100.))
                .rounded(px(t.radius))
                .bg(t.control)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(Icon::Update, t.accent))
                .into_any_element(),
        };
        let art = div()
            .absolute()
            .left(px(12.))
            .top(px(12.))
            .opacity(own)
            .child(art)
            .child(self.layout.measure(Part::CardCover));
        let line = |top: f32| div().absolute().left_0().right_0().top(px(top));
        let small = |top: f32| line(top).h(px(16.)).flex().items_center().text_size(px(t.font_size_sm));
        let problem = card.problem.clone();
        let stopped = problem.is_some();
        let title = card.title.clone().map(|title| {
            line(if stopped { 8. } else { 12. })
                .h(px(16.))
                .flex()
                .items_center()
                .gap_3()
                .opacity(own)
                .child(
                    div()
                        .relative()
                        .min_w_0()
                        .child(truncated("card-title", title).font_weight(FontWeight::BOLD))
                        .child(self.layout.measure(Part::CardName)),
                )
                .child(
                    div()
                        .relative()
                        .flex_none()
                        .text_size(px(t.font_size_sm))
                        .text_color(t.text_dim)
                        .child(card.platform.clone())
                        .child(self.layout.measure(Part::CardPlatform)),
                )
        });
        let bar = card.bar.map(|fraction| {
            let label = card.title.clone().unwrap_or_default();
            line(38.)
                .opacity(extras)
                .child(progress_bar("card-bar", label, fraction, 8., cx))
        });
        let status = card.line.clone().map(|text| {
            small(54.).justify_between().opacity(extras).child(text).children(
                card.time_text(narrow)
                    .map(|time| div().text_color(t.text_dim).child(time)),
            )
        });
        let problem = problem.map(|text| {
            line(27.)
                .opacity(extras)
                .flex()
                .items_start()
                .gap(px(6.))
                .text_size(px(t.font_size_sm))
                .text_color(t.error)
                .child(icon(Icon::Alert, t.error))
                .child(
                    div()
                        .id("card-problem")
                        .flex_1()
                        .min_w_0()
                        .line_height(px(15.))
                        .line_clamp(4)
                        .text_ellipsis()
                        .tooltip(tooltip(text.clone()))
                        .child(text),
                )
        });
        let note = card.note.clone().map(|text| {
            line(11.)
                .opacity(extras)
                .id("card-note")
                .text_size(px(t.font_size_sm))
                .line_height(px(18.))
                .line_clamp(2)
                .text_ellipsis()
                .tooltip(tooltip(text.clone()))
                .child(text)
        });
        let buttons: Vec<Button> = card
            .buttons
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let button = self
                    .button(card_key(b.action, card.game), b.label, Action::Card(b.action), cx)
                    .on_surface(t.raised)
                    .disabled(!b.enabled);
                // Where the focus goes when the last row is gone.
                let button = if i == 0 {
                    button.focus_handle(&self.card_focus)
                } else {
                    button
                };
                match b.action {
                    CardAction::Resume => button.primary(),
                    _ => button,
                }
            })
            .collect();
        let speed = self.vm.graph(narrow);
        let (samples, peak) = self.vm.history();
        let dim = |top: f32| small(top).justify_between().text_color(t.text_dim);
        let offer = self.drop_offer().map(|upper| {
            // Away from the dragged copy, which is under the pointer.
            div()
                .debug_selector(|| "card-drop".into())
                .absolute()
                .inset_0()
                .rounded(px(t.radius))
                .border_2()
                .border_color(t.accent)
                .bg(t.raised)
                .flex()
                .flex_col()
                .items_center()
                .map(|s| if upper { s.justify_end() } else { s.justify_start() })
                .py(px(14.))
                .font_weight(FontWeight::BOLD)
                .child(self.vm.drop_label())
        });
        let download = div()
            .debug_selector(|| "card".into())
            .relative()
            .flex_1()
            .min_w_0()
            .h(px(CARD_H))
            .rounded(px(t.radius))
            .bg(t.raised)
            .child(self.layout.measure(Part::Card))
            .child(art)
            .child(
                div()
                    .absolute()
                    .left(px(103.))
                    .right(px(SIDE))
                    .top_0()
                    .bottom_0()
                    .children(title)
                    .children(bar)
                    .children(status)
                    .children(problem)
                    .children(note)
                    .child(
                        line(if stopped { 90. } else { 84. })
                            .opacity(extras)
                            .flex()
                            .gap_2()
                            .children(buttons.into_iter().zip(&card.buttons).map(|(button, b)| {
                                let label = b.label;
                                div().debug_selector(move || format!("card-{label}")).child(button)
                            })),
                    ),
            )
            .children(offer);
        let graph = div()
            .debug_selector(|| "graph-card".into())
            .flex_none()
            .h(px(CARD_H))
            .w(px(graph_w + 2. * SIDE))
            .rounded(px(t.radius))
            .bg(t.raised)
            .child(
                div()
                    .relative()
                    .mx(px(SIDE))
                    .h_full()
                    .child(
                        dim(12.).child(speed.label).child(
                            div()
                                .text_size(px(t.font_size))
                                .font_weight(FontWeight::BOLD)
                                .text_color(t.text)
                                .child(speed.now),
                        ),
                    )
                    .child(line(92.).h(px(1.)).bg(t.border))
                    // After the base line: a speed of 0 is drawn on it.
                    .child(line(35.).h(px(57.)).child(speed_graph(samples, peak, speed.aria, cx)))
                    .child(dim(98.).child(speed.average).child(speed.peak)),
            );
        div().flex().gap(px(CARD_GAP)).child(download).child(graph)
    }

    /// `order` is the header button's place in the tab order, between the two lists.
    fn section(
        &self,
        title: &'static str,
        note: Option<String>,
        action: Button,
        order: isize,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = theme(cx);
        div()
            .h(px(36.))
            .flex()
            .items_center()
            .gap_3()
            .child(div().font_weight(FontWeight::BOLD).child(title))
            .children(note.map(|n| div().text_size(px(t.font_size_sm)).text_color(t.text_dim).child(n)))
            .child(div().flex_1())
            // The label, not the button's padding, ends at the edge.
            .child(
                div()
                    .tab_group()
                    .tab_index(order)
                    .mr(px(-12.))
                    .text_size(px(t.font_size_sm))
                    .child(action.ghost()),
            )
    }

    /// The box of a row in the list: hover, focus ring, slide, and a click that moves the cursor here.
    fn row_box(&self, id: SharedString, key: RowKey, item: usize, at: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme(cx);
        let shift = self.shift(key, item, self.slid);
        div()
            .id(id)
            .on_hover(cx.listener(move |this, over: &bool, _, cx| this.hover(key, *over, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    let stop = if let RowKey::Waiting(entry) = key {
                        this.up_cursor = Some(Cursor { key: entry, at });
                        &this.up_focus
                    } else {
                        this.done_cursor = Some(Cursor { key, at });
                        &this.done_focus
                    };
                    window.focus(stop, cx);
                    cx.notify();
                }),
            )
            .relative()
            .left(px(shift.dx))
            .top(px(shift.dy))
            .h(px(ROW_H))
            .flex()
            .items_center()
            .rounded(px(t.radius_sm))
            // Rows pass over each other while they slide.
            .when(self.moving.is_some(), |s| s.bg(t.panel))
            .hover(move |s| s.bg(t.control))
    }

    /// The ring of the focused row. It needs an opaque fill under it.
    fn ringed(&self, row: Stateful<Div>, on: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme(cx);
        row.when(on, |s| s.bg(t.panel).shadow(ring(&t, t.panel)))
    }

    /// A button inside a row: a press on it is neither a drag of the row nor a move of the cursor.
    fn row_button(button: Button) -> Div {
        div()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(button.skip_tab())
    }

    /// What a row of "Up next" shows. `lit`: on the hover fill, where the dim color gets the normal one.
    /// `placed`: the row in the list, which reports where its parts are.
    fn waiting_content(
        &self,
        base: Stateful<Div>,
        row: &WaitingRow,
        cover: Option<&Rom>,
        lit: bool,
        placed: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let t = theme(cx);
        let entry = row.id;
        // Named after the entry, not the place: a press must not end on whatever moved there.
        let key = |part: &str| SharedString::from(format!("{part}-{entry:?}"));
        let dim = || {
            div()
                .text_size(px(t.font_size_sm))
                .text_color(if lit { t.text } else { t.text_dim })
        };
        let rom_id = match entry {
            EntryId::Game(id) => placed.then_some(id),
            EntryId::Update => None,
        };
        let measure = |part: fn(i64) -> Part| rom_id.map(|id| self.layout.measure(part(id)));
        // A moving game is drawn by the swap; the rest of its row fades in at the end.
        let moving = rom_id.is_some_and(|id| self.swap.as_ref().is_some_and(|s| s.moves(id)));
        let (own, extras) = if moving { (0., self.swapped.1) } else { (1., 1.) };
        let grip = div()
            .flex_none()
            .ml(px(4.5))
            // A row that cannot be dragged has no cue for it.
            .opacity(if row.locked { 0. } else { extras })
            .child(icon_stroked(Icon::Grip, t.text_dim, GRIP_STROKE));
        let remove = self
            .button(key("queue-remove"), REMOVE, Action::Remove(entry), cx)
            .ghost()
            .icon_only(Icon::Close);
        let remove = if row.locked {
            div().flex_none().w(px(28.))
        } else {
            Self::row_button(remove).debug_selector(move || format!("remove-{entry:?}"))
        };
        let remove = remove.mr(px(2.)).opacity(extras);
        let top = div()
            .flex_none()
            .w(px(28.))
            .opacity(extras)
            .children(row.to_top.then(|| {
                let top = Button::new(key("queue-top"), MOVE_TO_TOP)
                    .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                        // The second click of a double click lands on the game that took this one's place.
                        if ev.click_count() <= 1 {
                            this.act(Action::MoveToTop(entry), cx);
                        }
                    }))
                    .ghost()
                    .icon_only(Icon::ToTop);
                Self::row_button(top).debug_selector(move || format!("top-{entry:?}"))
            }));
        if entry == EntryId::Update {
            return base
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(2.))
                        .h(px(34.))
                        .rounded(px(t.radius_sm))
                        .border_1()
                        .border_dashed()
                        .border_color(t.border_strong),
                )
                .child(grip)
                .child(div().flex_none().ml(px(10.5)).child(icon(Icon::Update, t.accent)))
                .child(
                    dim()
                        .flex_1()
                        .min_w_0()
                        .ml(px(15.))
                        .child(truncated(key("queue-name"), row.text.clone())),
                )
                .child(remove);
        }
        let cover = self.row_cover(cover, cx).children(measure(Part::RowCover));
        let size = match row.note {
            Some(note) => div().text_size(px(t.font_size_sm)).child(note),
            None => dim().child(row.size.clone()),
        };
        base.children(measure(Part::Row))
            .child(
                div()
                    .flex_none()
                    .w(relative(0.52))
                    .flex()
                    .items_center()
                    .child(grip)
                    .child(div().flex_none().ml(px(7.5)).opacity(own).child(cover))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .ml(px(10.))
                            .mr_3()
                            .opacity(own)
                            .child(truncated(key("queue-name"), row.text.clone()))
                            .children(measure(Part::RowName)),
                    ),
            )
            .child(
                dim()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .opacity(own)
                    .child(div().truncate().child(row.platform.clone()))
                    .children(measure(Part::RowPlatform)),
            )
            .child(size.flex_none().mx(px(14.)).opacity(extras))
            .child(top)
            .child(remove)
    }

    /// The copy under the pointer: the row as it looks on the hover fill.
    fn ghost_row(&self, row: &WaitingRow, cover: Option<&Rom>, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme(cx);
        let base = div()
            .id("drag-copy")
            .debug_selector(|| "drag-copy".into())
            .relative()
            .h(px(ROW_H))
            .flex()
            .items_center()
            .rounded(px(t.radius_sm))
            .bg(t.control);
        self.waiting_content(base, row, cover, true, false, cx)
    }

    /// `ix` is the row's place in "Up next".
    fn waiting_row(&self, row: &WaitingRow, ix: usize, ringed: bool, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let entry = row.id;
        let key = RowKey::Waiting(entry);
        let dragged = self.drag.as_ref().is_some_and(|d| d.entry == entry);
        // The header comes before the rows.
        let base = self.row_box(format!("queue-row-{entry:?}").into(), key, ix + 1, ix, cx);
        let view = cx.entity();
        let (copy, cover) = (row.clone(), self.vm.waiting_cover(row).cloned());
        let base = self
            .ringed(base, ringed, cx)
            .when(dragged, |s| s.bg(t.control))
            .debug_selector(move || format!("row-{entry:?}"));
        let moving = matches!(entry, EntryId::Game(id) if self.in_flight(id, cx));
        let base = if row.locked || moving {
            base
        } else {
            base.on_drag(Dragged(entry), move |_, grab, _, cx| {
                view.update(cx, |this, cx| {
                    this.drag = Some(Drag {
                        entry,
                        grab,
                        pointer: None,
                        on_card: None,
                        ticked: None,
                    });
                    cx.notify();
                });
                cx.new(|_| Ghost {
                    view: view.clone(),
                    row: copy.clone(),
                    cover: cover.clone(),
                })
            })
        };
        let lit = dragged || self.hovered == Some(key);
        self.waiting_content(base, row, self.vm.waiting_cover(row), lit, true, cx)
            .into_any_element()
    }

    /// `ix` is the row's place in "Finished", `item` in the whole list.
    fn finished_row(
        &self,
        row: &FinishedRow,
        ix: usize,
        item: usize,
        ringed: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let failed = row.failed();
        let hovered = self.hovered == Some(row.key());
        let since = row.settled.duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let key = |part: &str| SharedString::from(format!("{part}-{}-{since}", row.rom_id));
        let cover = self.row_cover(self.vm.finished_cover(row), cx);
        let (glyph, color) = if failed {
            (Icon::Alert, t.error)
        } else {
            (Icon::Check, t.ok)
        };
        let dim = || {
            div()
                .text_size(px(t.font_size_sm))
                .text_color(if hovered { t.text } else { t.text_dim })
        };
        let info = if failed {
            div().text_size(px(t.font_size_sm)).text_color(t.error)
        } else {
            dim()
        };
        let end = match &row.time {
            Some(time) => dim().flex_none().mr_2().child(time.clone()),
            None => Self::row_button(self.button(key("finished-retry"), TRY_AGAIN, Action::Retry(row.rom_id), cx))
                .flex_none()
                .mr_1(),
        };
        let base = self.row_box(key("finished-row"), row.key(), item, ix, cx);
        self.ringed(base, ringed, cx)
            .child(div().flex_none().ml_1().child(icon(glyph, color)))
            .child(div().flex_none().ml_2().child(cover))
            .child(
                div()
                    .min_w_0()
                    .max_w(relative(0.5))
                    .ml(px(10.))
                    .child(truncated(key("finished-name"), row.name.clone())),
            )
            .child(
                info.flex_1()
                    .min_w_0()
                    .mx_4()
                    .child(truncated(key("finished-info"), row.info.clone())),
            )
            .child(end)
            .into_any_element()
    }

    /// Paints `row`, in list item `item`, after everything else in the list and clipped to the list, so
    /// the row that was acted on slides over the others.
    fn raised(&self, row: AnyElement, item: usize) -> AnyElement {
        let y = self.slot(item).1;
        deferred(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(-y))
                .h(self.scroll.viewport_height())
                .overflow_hidden()
                .child(div().absolute().left(px(SIDE)).right(px(SIDE)).top(px(y)).child(row)),
        )
        .into_any_element()
    }

    /// Item `ix` of the list: the "Up next" header and rows, then those of "Finished".
    fn item(&self, ix: usize, ring: Option<RowKey>, cx: &mut Context<Self>) -> AnyElement {
        let waiting = self.vm.waiting_rows();
        let finished = self.vm.finished_rows();
        let upper = self.vm.up_next_items();
        let item = if ix < upper {
            match ix.checked_sub(1) {
                None => {
                    let all = self.button("clear-queue", CLEAR_QUEUE, Action::ClearQueue, cx);
                    let hint = self.vm.drag_hint().map(Into::into);
                    self.section(UP_NEXT, hint, all, 1, cx).into_any_element()
                }
                Some(i) => {
                    let key = RowKey::Waiting(waiting[i].id);
                    let row = self.waiting_row(&waiting[i], i, ring == Some(key), cx);
                    if self.moving.as_ref().is_some_and(|slide| slide.acted == key) {
                        self.raised(row, ix)
                    } else {
                        row
                    }
                }
            }
        } else {
            match (ix - upper).checked_sub(1) {
                None => {
                    let clear = self.button("clear-finished", CLEAR, Action::Clear, cx);
                    let dy = self.shift(RowKey::FinishedHeader, ix, self.slid).dy;
                    self.section(FINISHED, Some(self.vm.finished_counts()), clear, 3, cx)
                        .relative()
                        .top(px(dy))
                        .into_any_element()
                }
                Some(i) => {
                    let ringed = ring == Some(finished[i].key());
                    self.finished_row(&finished[i], i, ix, ringed, cx)
                }
            }
        };
        div()
            .relative()
            .h(px(ITEM_H))
            .w_full()
            .px(px(SIDE))
            .child(item)
            .into_any_element()
    }

    fn items(&self) -> usize {
        let finished = self.vm.finished_rows().len();
        self.vm.up_next_items() + if finished == 0 { 0 } else { finished + 1 }
    }

    /// The tab stop of a section. It stands beside the list, so it is there whichever rows are drawn.
    fn stop(id: &'static str, label: &'static str, focus: &FocusHandle) -> Stateful<Div> {
        div()
            .id(id)
            .absolute()
            .size_0()
            .track_focus(focus)
            .role(Role::ListBox)
            .aria_label(label)
    }

    /// The row which shows the focus ring: only for the keyboard. (Public for tests.)
    pub fn ring_on(&self, window: &Window) -> Option<RowKey> {
        if !window.last_input_was_keyboard() {
            None
        } else if self.up_focus.is_focused(window) {
            self.up_cursor.map(|c| RowKey::Waiting(c.key))
        } else if self.done_focus.is_focused(window) {
            self.done_cursor.map(|c| c.key)
        } else {
            None
        }
    }
}

impl Render for DownloadsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let narrow = f32::from(window.viewport_size().width) < NARROW_BELOW;
        self.drawn = 0;
        self.layout.clear();
        self.follow_rows(window, cx);
        self.step_drag(window, cx);
        self.step_motion(window, cx);
        let ring = self.ring_on(window);
        let title = div()
            .flex_none()
            .h(px(40.))
            .px(px(SIDE))
            .pt(px(SIDE))
            .flex()
            .items_center()
            .gap_4()
            .child(
                div()
                    .text_size(px(t.font_size_title))
                    .font_weight(FontWeight::BOLD)
                    .child(TITLE),
            )
            .child(
                div()
                    .text_size(px(t.font_size_sm))
                    .text_color(t.text_dim)
                    .child(self.vm.header()),
            );
        let card = self.vm.card().cloned().map(|card| {
            div()
                .flex_none()
                .px(px(SIDE))
                .pt_3()
                .child(self.card(&card, narrow, cx))
        });
        let body = if self.vm.empty() {
            let go = self
                .button("go-to-library", GO_TO_LIBRARY, Action::GoToLibrary, cx)
                .primary();
            div()
                .px(px(SIDE))
                .pt(px(14.))
                .flex()
                .flex_col()
                .items_start()
                .gap_2()
                .child(div().font_weight(FontWeight::BOLD).child(EMPTY_TITLE))
                .child(div().text_color(t.text_dim).child(EMPTY_TEXT))
                .child(div().pt_1().child(go))
                .into_any_element()
        } else {
            let list = uniform_list(
                "downloads-rows",
                self.items(),
                cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                    this.drawn += range.len();
                    range.map(|ix| this.item(ix, ring, cx)).collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.scroll)
            // Room for the ring of a focused row at the end.
            .pb(px(RING))
            .size_full();
            let up = (!self.vm.waiting_rows().is_empty()).then(|| Self::stop("up-next", UP_NEXT, &self.up_focus));
            let done =
                (!self.vm.finished_rows().is_empty()).then(|| Self::stop("finished", FINISHED, &self.done_focus));
            div()
                .id("downloads-list")
                .debug_selector(|| "downloads-list".into())
                .relative()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .mt(px(if card.is_some() { 8. } else { 4. }))
                .mb_2()
                .children(up)
                .child(self.layout.measure(Part::List))
                .child(list)
                .children(done)
                .child(Scrollbar::new("downloads-scrollbar", &self.scroll))
                .into_any_element()
        };
        let layer = (self.swap.is_some() || !self.leaving.is_empty()).then(|| {
            let view = cx.entity();
            swap::layer(move |cx| view.update(cx, |this, cx| this.flights(cx)))
        });
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .text_size(px(t.font_size))
            .text_color(t.text)
            // Of a dragged row only the pointer's height counts, anywhere on the panel.
            .on_drag_move(cx.listener(|this, ev: &DragMoveEvent<Dragged>, _, cx| {
                let at = ev.event.position;
                let (list, card) = this.drop_area(at);
                let inside = ev.bounds.contains(&at);
                if let Some(drag) = &mut this.drag {
                    drag.pointer = list.filter(|_| inside);
                    drag.on_card = card.filter(|_| inside);
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|this, dragged: &Dragged, window, cx| {
                this.drop_row(dragged.0, window.mouse_position(), cx);
            }))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if this.key(ev, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .child(title)
            .children(card)
            .child(body)
            .children(layer)
    }
}
