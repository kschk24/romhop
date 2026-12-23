//! Downloads screen (spec §4): every text and row comes from the queue's `DownloadsState`. The screen
//! only lays it out.
//!
//! - The top card shows the running game, or the front entry while nothing runs. A front game on the card
//!   is not repeated in "Up next".
//! - Finished rows: failed first, then newest first.
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Local};
use romhop_core::Rom;
use romhop_core::download_manager::{
    Current, DownloadsState, EntryId, Finished, Halt, Outcome, Phase, Problem, QueueEntry, QueuedGame, SPEED_SAMPLES,
};

use super::download::{front_entry, switching_to};
use super::failure;
use super::motion::{Motion, QueueCause, motion_for_queue};
use crate::{human_progress, human_size, human_speed};

pub const TITLE: &str = "Downloads";
pub const UP_NEXT: &str = "Up next";
/// Empties "Up next".
pub const CLEAR_QUEUE: &str = "Clear queue";
/// On the card: removes the games of another address.
pub const REMOVE_ALL: &str = "Remove all";
pub const FINISHED: &str = "Finished";
pub const CLEAR: &str = "Clear";
pub const MOVE_TO_TOP: &str = "Move to top";
pub const REMOVE: &str = "Remove from queue";
pub const TRY_AGAIN: &str = "Try again";
pub const EMPTY_TITLE: &str = "No downloads yet";
pub const EMPTY_TEXT: &str = "Select games in the library to download them.";
pub const GO_TO_LIBRARY: &str = "Go to library";
const INSTALLING: &str = "Installing the update\u{2026}";
const PAUSED: &str = "Paused";
const STARTING: &str = "Starting\u{2026}";
/// On the row of the game that follows the one being unpacked.
const STARTS_NEXT: &str = "Starts next";
/// On the card while a row is dragged over it, and the same on a paused queue.
pub const DROP_HERE: &str = "Drop to download now";
pub const DROP_PAUSED: &str = "Drop to download first";
const DRAG_HINT: &str = "Drag to change the order";
const GRAPH_LABEL: &str = "Speed, last 5 minutes";
/// How close to the top or bottom of the list a drag scrolls it, in px.
const EDGE: f32 = 40.;
/// Scroll speed at the very edge, in px per second.
const EDGE_SPEED: f32 = 600.;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAction {
    Pause,
    Resume,
    /// The game with this rom id.
    Cancel(i64),
    TryAgain,
    OpenSettings,
    /// Keep the games of another address.
    Continue,
    /// Remove the games of another address.
    RemoveOtherServer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardButton {
    pub action: CardAction,
    pub label: &'static str,
    pub enabled: bool,
}

/// What stands in the cover's place.
#[derive(Debug, Clone, PartialEq)]
pub enum Art {
    /// `None` while only the game's name is known.
    Cover(Option<Box<Rom>>),
    Update,
}

/// The top card. Parts that are `None` are left out.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub art: Art,
    /// Rom id of the game on the card.
    pub game: Option<i64>,
    /// Bold first line.
    pub title: Option<String>,
    pub platform: String,
    /// The bar; `Some(None)` is a moving segment (size unknown).
    pub bar: Option<Option<f32>>,
    /// Why the queue stopped.
    pub problem: Option<String>,
    /// What the update at the front does.
    pub note: Option<String>,
    /// Line under the bar.
    pub line: Option<String>,
    time_left: Option<String>,
    pub buttons: Vec<CardButton>,
}

impl Card {
    /// Time left of the game; `narrow` is the card of a small window.
    pub fn time_text(&self, narrow: bool) -> Option<String> {
        let time = self.time_left.as_ref()?;
        Some(if narrow { time.clone() } else { format!("{time} left") })
    }
}

/// Texts of the speed history beside the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Graph {
    pub label: &'static str,
    pub now: String,
    pub average: String,
    pub peak: String,
    /// What a screen reader says for the curve.
    pub aria: String,
}

/// A row of "Up next".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingRow {
    pub id: EntryId,
    /// The game's name, or what the update does.
    pub text: String,
    pub platform: String,
    pub size: String,
    /// The row has "Move to top".
    pub to_top: bool,
    /// The game which is making way for another: nothing can be done with its row.
    pub locked: bool,
    /// Stands where the size does: the game follows the one being unpacked.
    pub note: Option<&'static str>,
    /// Its place in the waiting list; `None` for the current game.
    at: Option<usize>,
}

/// A row of "Finished".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinishedRow {
    pub rom_id: i64,
    pub name: String,
    /// Reason of a failure, else the size or "Already local".
    pub info: String,
    /// A failed row has "Try again" instead of the time.
    pub time: Option<String>,
    /// When the game was done with; with the rom id it tells the rows apart.
    pub settled: SystemTime,
    at: usize,
}

impl FinishedRow {
    pub fn failed(&self) -> bool {
        self.time.is_none()
    }

    pub fn key(&self) -> RowKey {
        RowKey::Finished(self.rom_id, self.settled)
    }
}

/// What stands in one place of the list, told apart across changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowKey {
    Waiting(EntryId),
    FinishedHeader,
    /// Rom id and when it was done with.
    Finished(i64, SystemTime),
}

#[derive(Debug, Default)]
pub struct DownloadsVm {
    state: Option<Arc<DownloadsState>>,
    /// Display names by platform slug.
    platforms: HashMap<String, String>,
    asked: HashSet<String>,
    card: Option<Card>,
    waiting: Vec<WaitingRow>,
    finished: Vec<FinishedRow>,
    built: Option<Built>,
}

/// What the rows were built from. Progress changes none of it.
#[derive(Debug)]
struct Built {
    waiting: Arc<[QueueEntry]>,
    finished: Arc<[Finished]>,
    running: bool,
    /// The front entry is on the card.
    on_card: bool,
    /// A problem or the installing update: the card takes no drop.
    blocked: bool,
    partials: Arc<HashMap<i64, (u64, Option<u64>)>>,
    /// The size on the interrupted game's row, which follows its bytes until it stops.
    interrupted: Option<String>,
    current: Option<i64>,
    chosen: Option<i64>,
    switching: bool,
}

impl DownloadsVm {
    pub fn new() -> Self {
        Self::default()
    }

    /// `true`: rows came, went or changed places.
    pub fn apply(&mut self, state: &Arc<DownloadsState>) -> bool {
        self.state = Some(state.clone());
        self.rebuild()
    }

    /// Platform slugs in the queue whose display name has not been asked for yet; each comes once.
    pub fn unnamed_platforms(&mut self) -> Vec<String> {
        let Some(state) = &self.state else {
            return Vec::new();
        };
        let games = state.current.iter().map(|c| &*c.game);
        let games = games.chain(state.waiting.iter().filter_map(game));
        let games = games.chain(state.finished.iter().map(|f| &*f.game));
        let mut slugs = Vec::new();
        for slug in games.map(|g| &g.rom.platform_slug) {
            if !slug.is_empty() && !self.asked.contains(slug) {
                self.asked.insert(slug.clone());
                slugs.push(slug.clone());
            }
        }
        slugs
    }

    pub fn set_platform_names(&mut self, names: HashMap<String, String>) {
        self.platforms.extend(names);
        self.built = None;
        self.rebuild();
    }

    /// "6 games left · 4.9 GB · about 20 min"; empty when no game is left.
    pub fn header(&self) -> String {
        let Some(remaining) = self.state.as_ref().map(|s| s.remaining) else {
            return String::new();
        };
        let games = match remaining.games {
            0 => return String::new(),
            1 => "1 game left".into(),
            n => format!("{n} games left"),
        };
        let size = human_size(remaining.bytes);
        if !remaining.exact {
            // No size is known at all.
            if remaining.bytes == 0 {
                return games;
            }
            return format!("{games} \u{b7} more than {size}");
        }
        match remaining.total_time {
            Some(time) => format!("{games} \u{b7} {size} \u{b7} {}", about(time)),
            None => format!("{games} \u{b7} {size}"),
        }
    }

    pub fn card(&self) -> Option<&Card> {
        self.card.as_ref()
    }

    pub fn graph(&self, narrow: bool) -> Graph {
        let (now, average, peak) = self
            .state
            .as_ref()
            .map_or((0, 0, 0), |s| (s.speed.now, s.speed.average, s.speed.peak));
        let speed = |bytes: u64| match bytes {
            0 => "0.0 MB/s".into(),
            b => human_speed(b as f64),
        };
        // The narrow card has no room for units: both are MB/s.
        let mb = |bytes: u64| format!("{:.1}", bytes as f64 / f64::from(1 << 20));
        let (label, average, peak) = if narrow {
            (
                "Last 5 min",
                format!("Avg {}", mb(average)),
                format!("Peak {}", mb(peak)),
            )
        } else {
            (
                GRAPH_LABEL,
                format!("Average {}", speed(average)),
                format!("Peak {}", speed(peak)),
            )
        };
        let now = speed(now);
        Graph {
            label,
            aria: format!("{GRAPH_LABEL}: {now}"),
            now,
            average,
            peak,
        }
    }

    /// The samples of the curve and the highest of them, for [`graph_points`].
    pub fn history(&self) -> (Arc<[u64]>, u64) {
        self.state
            .as_ref()
            .map_or_else(|| (Arc::from([]), 0), |s| (s.speed.samples.clone(), s.speed.peak))
    }

    pub fn waiting_rows(&self) -> &[WaitingRow] {
        &self.waiting
    }

    pub fn finished_rows(&self) -> &[FinishedRow] {
        &self.finished
    }

    /// The game whose cover a row shows; `None` for the update and while only the name is known.
    pub fn waiting_cover(&self, row: &WaitingRow) -> Option<&Rom> {
        let state = self.state.as_ref()?;
        let game = match row.at {
            Some(at) => game(state.waiting.get(at)?)?,
            None => &state.current.as_ref()?.game,
        };
        (!game.needs_lookup).then_some(&game.rom)
    }

    pub fn finished_cover(&self, row: &FinishedRow) -> Option<&Rom> {
        let game = &self.state.as_ref()?.finished.get(row.at)?.game;
        (!game.needs_lookup).then_some(&game.rom)
    }

    /// Another game takes the card from the running one, which has not stopped yet.
    pub fn switching(&self) -> bool {
        self.built.as_ref().is_some_and(|b| b.switching)
    }

    /// The rom id of the game which is downloading; `None` while another takes the card from it.
    pub fn downloading(&self) -> Option<i64> {
        self.built.as_ref().filter(|b| !b.switching).and_then(|b| b.current)
    }

    /// When each run of `rom_id` in "Finished" ended.
    pub fn finished_runs(&self, rom_id: i64) -> Vec<SystemTime> {
        let runs = self.finished.iter().filter(|r| r.rom_id == rom_id);
        runs.map(|r| r.settled).collect()
    }

    /// The card was taken from `up` while it was on its way there; `was` is [`downloading`](Self::downloading)
    /// and `runs` [`finished_runs`](Self::finished_runs) before that. `true`: `up` really had the card, so the
    /// two swap back. `false`: the switch never happened.
    pub fn swaps_back(&self, up: i64, was: Option<i64>, runs: &[SystemTime]) -> bool {
        was == Some(up) || self.finished_runs(up) != runs
    }

    /// The rom id of the game whose row says "Starts next".
    pub fn starts_next(&self) -> Option<i64> {
        self.built.as_ref().filter(|b| !b.switching).and_then(|b| b.chosen)
    }

    pub fn paused(&self) -> bool {
        self.state.as_ref().is_some_and(|s| s.halt == Halt::Paused)
    }

    /// The game's cover and names for drawing it apart from the card and the rows.
    pub fn game(&self, rom_id: i64) -> Option<(Option<&Rom>, &str, String)> {
        let state = self.state.as_ref()?;
        let waiting = state.waiting.iter().filter_map(game);
        let found = state
            .current
            .iter()
            .map(|c| &*c.game)
            .chain(waiting)
            .chain(state.finished.iter().map(|f| &*f.game))
            .find(|g| g.rom.id == rom_id)?;
        let cover = (!found.needs_lookup).then_some(&found.rom);
        Some((cover, &found.rom.name, self.platform(&found.rom)))
    }

    pub fn drag_hint(&self) -> Option<&'static str> {
        (self.waiting.len() >= 2).then_some(DRAG_HINT)
    }

    /// The place of `entry` in "Up next".
    pub fn row_of(&self, entry: EntryId) -> Option<usize> {
        self.waiting.iter().position(|r| r.id == entry)
    }

    /// Whether the row of `entry` has "Move to top", which Enter and Alt+Home stand for.
    pub fn can_move_to_top(&self, entry: EntryId) -> bool {
        self.waiting.iter().any(|r| r.id == entry && r.to_top)
    }

    /// Whether the card takes `entry` as a drop.
    pub fn can_drop_on_card(&self, entry: EntryId) -> bool {
        self.built.as_ref().is_some_and(|b| !b.blocked) && self.can_move_to_top(entry)
    }

    /// What the card says while a row is dragged over it.
    pub fn drop_label(&self) -> &'static str {
        if self.paused() { DROP_PAUSED } else { DROP_HERE }
    }

    /// Whether "Clear queue" counts: during a switch it would drop the chosen game, which the card shows.
    pub fn can_clear_queue(&self) -> bool {
        !self.switching()
    }

    /// The rom id which "Try again" on the finished row `key` would try; `None`: the row did not fail.
    pub fn retry_of(&self, key: RowKey) -> Option<i64> {
        self.finished
            .iter()
            .find(|r| r.key() == key && r.failed())
            .map(|r| r.rom_id)
    }

    /// Items of the list that "Up next" takes, its header included; 0 while it is left out.
    pub fn up_next_items(&self) -> usize {
        if self.waiting.is_empty() {
            0
        } else {
            self.waiting.len() + 1
        }
    }

    /// The gap before which the dragged row would land (0 is above the first row) while the pointer is
    /// over `row`; rows past the end mean below the last. `None`: the dragged entry left "Up next".
    pub fn drop_gap(&self, dragged: EntryId, row: usize, lower_half: bool) -> Option<usize> {
        self.row_of(dragged)?;
        // Nothing lands above the interrupted game.
        let first = usize::from(self.waiting.first().is_some_and(|r| r.locked));
        Some(
            row.saturating_add(usize::from(lower_half))
                .clamp(first, self.waiting.len()),
        )
    }

    /// What a drop does, for [`move_before`](crate::DownloadService::move_before): `None` is no move,
    /// `Some(None)` to the end.
    pub fn drop_target(&self, dragged: EntryId, row: usize, lower_half: bool) -> Option<Option<EntryId>> {
        let gap = self.drop_gap(dragged, row, lower_half)?;
        let from = self.row_of(dragged)?;
        // Just above and just below itself is where it is.
        (gap != from && gap != from + 1).then(|| self.waiting.get(gap).map(|r| r.id))
    }

    /// What Alt+Up (`up`) or Alt+Down does with `entry`, as [`drop_target`](Self::drop_target).
    pub fn step_target(&self, entry: EntryId, up: bool) -> Option<Option<EntryId>> {
        let from = self.row_of(entry)?;
        if up {
            self.drop_target(entry, from.checked_sub(1)?, false)
        } else {
            self.drop_target(entry, from + 1, true)
        }
    }

    /// The row of "Up next" that takes the focus when the focused row `row` is gone: the next one, else
    /// the one before. `None`: no row is left.
    pub fn focus_after_remove(&self, row: usize) -> Option<usize> {
        nearest(row, self.waiting.len())
    }

    /// Whether the queue change which `cause` led to slides. `was` is the row of `entry` before it: an
    /// entry that stayed put means the action changed nothing.
    pub fn motion_after(&self, cause: QueueCause, entry: EntryId, was: Option<usize>) -> Motion {
        if self.row_of(entry) == was {
            Motion::Instant
        } else {
            motion_for_queue(cause)
        }
    }

    /// Every row and the "Finished" header with its place in the list, the "Up next" header being 0.
    pub fn slots(&self) -> impl Iterator<Item = (RowKey, usize)> + '_ {
        let upper = self.up_next_items();
        let waiting = self.waiting.iter().map(|r| RowKey::Waiting(r.id)).zip(1..);
        let header = (!self.finished.is_empty()).then_some((RowKey::FinishedHeader, upper));
        let finished = self.finished.iter().map(FinishedRow::key).zip(upper + 1..);
        waiting.chain(header).chain(finished)
    }

    /// "1 failed, 2 done".
    pub fn finished_counts(&self) -> String {
        let failed = self.finished.iter().filter(|r| r.failed()).count();
        match (failed, self.finished.len() - failed) {
            (0, done) => format!("{done} done"),
            (failed, 0) => format!("{failed} failed"),
            (failed, done) => format!("{failed} failed, {done} done"),
        }
    }

    /// Nothing to show at all.
    pub fn empty(&self) -> bool {
        self.card.is_none() && self.waiting.is_empty() && self.finished.is_empty()
    }

    fn platform(&self, rom: &Rom) -> String {
        self.platforms
            .get(&rom.platform_slug)
            .cloned()
            .or_else(|| rom.platform_name.clone())
            .unwrap_or_else(|| rom.platform_slug.clone())
    }

    /// The card every time, the rows only when what they show changed.
    fn rebuild(&mut self) -> bool {
        let Some(state) = self.state.clone() else {
            return false;
        };
        let front = self.front_card(&state);
        let on_card = front.is_some();
        let switching = switching_to(&state);
        self.card = match (&state.current, &state.halt) {
            (Some(current), _) => Some(match switching {
                Some(chosen) => self.starting_card(chosen, state.halt == Halt::Paused),
                None => self.current_card(&state, current),
            }),
            (None, Halt::InstallingUpdate) => Some(Card {
                title: Some(INSTALLING.into()),
                ..blank(Art::Update)
            }),
            (None, _) => front,
        };
        let interrupted = state.current.as_ref().filter(|_| switching.is_some()).map(|c| {
            let there = c.resumes.then_some((c.done, c.total));
            size_text(there, c.game.rom.fs_size_bytes)
        });
        let now = Built {
            waiting: state.waiting.clone(),
            finished: state.finished.clone(),
            running: state.current.is_some(),
            on_card,
            blocked: matches!(state.halt, Halt::Problem(_) | Halt::InstallingUpdate),
            partials: state.partials.clone(),
            interrupted,
            current: state.current.as_ref().map(|c| c.game.rom.id),
            chosen: state.chosen,
            switching: switching.is_some(),
        };
        let same = self.built.as_ref().is_some_and(|b| {
            Arc::ptr_eq(&b.waiting, &now.waiting)
                && Arc::ptr_eq(&b.finished, &now.finished)
                && Arc::ptr_eq(&b.partials, &now.partials)
                && b.interrupted == now.interrupted
                && (b.running, b.on_card, b.blocked, b.current, b.chosen, b.switching)
                    == (
                        now.running,
                        now.on_card,
                        now.blocked,
                        now.current,
                        now.chosen,
                        now.switching,
                    )
        });
        if same {
            return false;
        }
        let before: Vec<_> = self.slots().collect();
        let switching = now.switching;
        let starts_next = now.chosen.filter(|_| !switching).map(EntryId::Game);
        let size = now.interrupted.clone();
        self.built = Some(now);
        // The interrupted game leads; the chosen one is on the card.
        let interrupted = state.current.as_ref().filter(|_| switching).map(|c| WaitingRow {
            locked: true,
            size: size.clone().unwrap_or_default(),
            ..self.game_row(&c.game, None)
        });
        let skip = usize::from(on_card || switching);
        let waiting = state
            .waiting
            .iter()
            .enumerate()
            .skip(skip)
            .map(|(at, entry)| match entry {
                QueueEntry::Game(game) => {
                    let next = starts_next == Some(entry.id());
                    WaitingRow {
                        to_top: !next,
                        note: next.then_some(STARTS_NEXT),
                        size: size_text(state.partials.get(&game.rom.id).copied(), game.rom.fs_size_bytes),
                        ..self.game_row(game, Some(at))
                    }
                }
                QueueEntry::Update { version } => WaitingRow {
                    id: entry.id(),
                    text: update_text(version.as_deref(), &state.waiting[at + 1..]),
                    platform: String::new(),
                    size: String::new(),
                    to_top: false,
                    locked: false,
                    note: None,
                    at: Some(at),
                },
            });
        self.waiting = interrupted.into_iter().chain(waiting).collect();
        let mut finished: Vec<FinishedRow> = state
            .finished
            .iter()
            .enumerate()
            .map(|(at, done)| {
                let rom = &done.game.rom;
                let (info, time) = match &done.outcome {
                    Outcome::Failed(error) => (failure::download(&rom.name, rom.id, error), None),
                    Outcome::AlreadyLocal => ("Already local".into(), Some(clock_time(done.at))),
                    Outcome::Downloaded => (
                        rom.fs_size_bytes.map(human_size).unwrap_or_default(),
                        Some(clock_time(done.at)),
                    ),
                };
                FinishedRow {
                    rom_id: rom.id,
                    name: rom.name.clone(),
                    info,
                    time,
                    settled: done.at,
                    at,
                }
            })
            .collect();
        // Stable: newest first within each half.
        finished.sort_by_key(|r| !r.failed());
        self.finished = finished;
        !self.slots().eq(before)
    }

    /// The card of the front entry while nothing runs. `None`: no entry belongs on the card.
    fn front_card(&self, state: &DownloadsState) -> Option<Card> {
        let entry = front_entry(state)?;
        let problem = match &state.halt {
            Halt::Problem(problem) => Some(problem),
            _ => None,
        };
        let paused = state.halt == Halt::Paused;
        let mut card = match entry {
            QueueEntry::Game(game) => self.game_card(game),
            QueueEntry::Update { version } => Card {
                note: Some(update_text(version.as_deref(), &state.waiting[1..])),
                ..blank(Art::Update)
            },
        };
        let id = match entry.id() {
            EntryId::Game(id) => Some(id),
            EntryId::Update => None,
        };
        if let Some(problem) = problem {
            card.note = None;
            card.problem = Some(failure::problem(problem));
            card.buttons = problem_buttons(problem);
        } else if paused {
            card.line = Some(PAUSED.into());
            card.buttons = vec![primary_resume()];
            if let Some(id) = id {
                let there = state.partials.get(&id).and_then(|&(done, total)| fraction(done, total));
                card.bar = Some(Some(there.unwrap_or(0.)));
                card.buttons.push(button(CardAction::Cancel(id), "Cancel", true));
            }
        } else {
            // Between two games: the next one is about to start.
            card.bar = Some(Some(0.));
            card.line = Some("Connecting\u{2026}".into());
            card.buttons = vec![button(CardAction::Pause, "Pause", true)];
            if let Some(id) = id {
                card.buttons.push(button(CardAction::Cancel(id), "Cancel", false));
            }
        }
        Some(card)
    }

    /// The card of the chosen game while the running one has not stopped yet.
    fn starting_card(&self, game: &QueuedGame, paused: bool) -> Card {
        let toggle = if paused {
            button(CardAction::Resume, "Resume", false)
        } else {
            button(CardAction::Pause, "Pause", false)
        };
        Card {
            bar: Some(Some(0.)),
            line: Some(if paused { PAUSED } else { STARTING }.into()),
            buttons: vec![toggle, button(CardAction::Cancel(game.rom.id), "Cancel", false)],
            ..self.game_card(game)
        }
    }

    /// A row without any button.
    fn game_row(&self, game: &QueuedGame, at: Option<usize>) -> WaitingRow {
        WaitingRow {
            id: EntryId::Game(game.rom.id),
            text: game.rom.name.clone(),
            platform: self.platform(&game.rom),
            size: String::new(),
            to_top: false,
            locked: false,
            note: None,
            at,
        }
    }

    fn current_card(&self, state: &DownloadsState, current: &Current) -> Card {
        let total = current.total.filter(|t| *t > 0);
        let done = fraction(current.done, total);
        let (bar, line) = match current.phase {
            Phase::Connecting => (Some(0.), "Connecting\u{2026}".into()),
            Phase::Finishing => (Some(1.), "Finishing\u{2026}".into()),
            Phase::Pausing => (done.or(Some(0.)), "Pausing\u{2026}".into()),
            Phase::Cancelling => (done.or(Some(0.)), "Cancelling\u{2026}".into()),
            // The chosen game is gone, so this one asks the server again.
            Phase::Switching => (done.or(Some(0.)), "Connecting\u{2026}".into()),
            Phase::Downloading => (done, amounts(current.done, total)),
        };
        let stopping = matches!(current.phase, Phase::Pausing | Phase::Cancelling);
        let time_left = (current.phase == Phase::Downloading && total.is_some())
            .then_some(state.remaining.current_time)
            .flatten()
            .map(about);
        Card {
            bar: Some(bar),
            line: Some(line),
            time_left,
            buttons: vec![
                // Unpacking is finished first: a pause taken then shows nothing but this.
                button(CardAction::Pause, "Pause", !stopping && state.halt != Halt::Paused),
                button(
                    CardAction::Cancel(current.game.rom.id),
                    "Cancel",
                    !stopping && current.phase != Phase::Finishing,
                ),
            ],
            ..self.game_card(&current.game)
        }
    }

    fn game_card(&self, game: &QueuedGame) -> Card {
        Card {
            game: Some(game.rom.id),
            title: Some(game.rom.name.clone()),
            platform: self.platform(&game.rom),
            ..blank(Art::Cover((!game.needs_lookup).then(|| Box::new(game.rom.clone()))))
        }
    }
}

/// The curve of the speed history in an area `w` by `h` px, from its top left corner. The right edge is
/// now and the width is five minutes, so a shorter history starts further right. `peak` touches the top.
/// One point per sample.
pub fn graph_points(samples: &[u64], peak: u64, w: f32, h: f32) -> Vec<(f32, f32)> {
    if samples.is_empty() || peak == 0 {
        return vec![(0., h), (w, h)];
    }
    let step = w / (SPEED_SAMPLES - 1) as f32;
    let newest = samples.len() - 1;
    samples
        .iter()
        .enumerate()
        .map(|(i, &s)| (w - (newest - i) as f32 * step, h - h * (s as f32 / peak as f32)))
        .collect()
}

/// `row`, or the last of `len` rows when the list got shorter; `None` in an empty list.
pub fn nearest(row: usize, len: usize) -> Option<usize> {
    len.checked_sub(1).map(|last| row.min(last))
}

/// The row of "Up next" under a pointer `y` px below the top of the list's content, and whether it is in
/// the lower half. The first item is the header: above the rows.
pub fn pointed_row(y: f32, item_h: f32) -> (usize, bool) {
    if y < item_h {
        return (0, false);
    }
    let item = (y / item_h) as usize;
    (item - 1, y - item as f32 * item_h >= item_h / 2.)
}

/// How fast a drag scrolls, in px per second, `distance` px inside an edge of the list.
pub fn edge_speed(distance: f32) -> f32 {
    EDGE_SPEED * ((EDGE - distance) / EDGE).clamp(0., 1.)
}

/// The scroll position that shows `top..bottom` of the content in a viewport `height` px high, moving
/// as little as needed from `scrolled`.
pub fn reveal(scrolled: f32, height: f32, top: f32, bottom: f32) -> f32 {
    scrolled.max(bottom - height).min(top).max(0.)
}

/// "less than a minute", "about 20 min", "about 1 h 20 min".
pub fn about(time: Duration) -> String {
    let minutes = time.as_secs() / 60;
    match (minutes / 60, minutes % 60) {
        (0, 0) => "less than a minute".into(),
        (0, m) => format!("about {m} min"),
        (h, 0) => format!("about {h} h"),
        (h, m) => format!("about {h} h {m} min"),
    }
}

fn blank(art: Art) -> Card {
    Card {
        art,
        game: None,
        title: None,
        platform: String::new(),
        bar: None,
        problem: None,
        note: None,
        line: None,
        time_left: None,
        buttons: Vec::new(),
    }
}

fn game(entry: &QueueEntry) -> Option<&QueuedGame> {
    match entry {
        QueueEntry::Game(game) => Some(game),
        QueueEntry::Update { .. } => None,
    }
}

fn button(action: CardAction, label: &'static str, enabled: bool) -> CardButton {
    CardButton { action, label, enabled }
}

fn primary_resume() -> CardButton {
    button(CardAction::Resume, "Resume", true)
}

fn problem_buttons(problem: &Problem) -> Vec<CardButton> {
    let again = button(CardAction::TryAgain, TRY_AGAIN, true);
    match problem {
        Problem::Unreachable | Problem::DiskFull => vec![again],
        Problem::TokenRejected | Problem::LoginMissing(_) | Problem::RomsRoot(_) => {
            vec![again, button(CardAction::OpenSettings, "Open Settings", true)]
        }
        Problem::OtherServer => vec![
            button(CardAction::Continue, "Continue", true),
            button(CardAction::RemoveOtherServer, REMOVE_ALL, true),
        ],
    }
}

fn update_text(version: Option<&str>, after: &[QueueEntry]) -> String {
    let mut text = match version {
        Some(v) => format!("romhop v{} installs here and restarts.", v.trim_start_matches('v')),
        None => "The romhop update installs here and restarts.".into(),
    };
    if after.iter().any(|e| game(e).is_some()) {
        text += " Later games continue after that.";
    }
    text
}

/// The size column of a waiting game: with a part that is there and a known total, both amounts.
fn size_text(there: Option<(u64, Option<u64>)>, size: Option<u64>) -> String {
    match there.map(|(done, total)| (done, total.or(size))) {
        Some((done, Some(total))) if done > 0 && total > 0 => human_progress(done, total),
        _ => size.map(human_size).unwrap_or_default(),
    }
}

fn fraction(done: u64, total: Option<u64>) -> Option<f32> {
    total
        .filter(|t| *t > 0)
        .map(|t| (done as f64 / t as f64).min(1.) as f32)
}

/// "62% · 1.3 of 2.1 GB"; only the bytes so far when the size is unknown.
fn amounts(done: u64, total: Option<u64>) -> String {
    let Some(total) = total else {
        return human_size(done);
    };
    let percent = (u128::from(done) * 100 / u128::from(total)).min(100);
    let (done, total) = (human_size(done), human_size(total));
    // One unit is enough when both have the same.
    let done = match (done.split_once(' '), total.split_once(' ')) {
        (Some((value, a)), Some((_, b))) if a == b => value.to_string(),
        _ => done,
    };
    format!("{percent}% \u{b7} {done} of {total}")
}

/// Local time of day.
fn clock_time(at: SystemTime) -> String {
    DateTime::<Local>::from(at).format("%H:%M").to_string()
}
