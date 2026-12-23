//! What is in the download queue, and what the download manager reports about it.
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use crate::config::RomsRootIssue;
use crate::connect::LoginMissing;
use crate::error::Error;
use crate::model::Rom;

/// Names one queue entry: a game by its rom id, or the single update row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryId {
    Game(i64),
    Update,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueuedGame {
    /// RomM address the game was queued from.
    pub server: String,
    pub rom: Rom,
    /// Only id and name are known so far (queue saved by an older version).
    pub needs_lookup: bool,
}

#[derive(Debug, Clone, PartialEq)]
// A queue is short and nearly all games: boxing them would only add noise for callers.
#[allow(clippy::large_enum_variant)]
pub enum QueueEntry {
    Game(QueuedGame),
    /// The app update waiting for its turn.
    Update {
        version: Option<String>,
    },
}

impl QueueEntry {
    pub fn id(&self) -> EntryId {
        match self {
            Self::Game(game) => EntryId::Game(game.rom.id),
            Self::Update { .. } => EntryId::Update,
        }
    }
}

/// What the running game is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Connecting,
    Downloading,
    /// All bytes are there; the game is being unpacked.
    Finishing,
    Pausing,
    Cancelling,
    /// Stopping to let the game of "Move to top" run.
    Switching,
}

#[derive(Debug, Clone)]
pub struct Current {
    pub game: Arc<QueuedGame>,
    pub done: u64,
    /// Before the server answered: the game's size, if known.
    pub total: Option<u64>,
    pub phase: Phase,
    /// A later start continues from `done`.
    pub resumes: bool,
}

/// A trouble that would hit every game, so the queue stops instead of failing them one by one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Unreachable,
    TokenRejected,
    /// There is nothing to connect with.
    LoginMissing(LoginMissing),
    RomsRoot(RomsRootIssue),
    DiskFull,
    /// The front game was queued from another RomM address.
    OtherServer,
}

/// Why nothing new starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Halt {
    None,
    Paused,
    Problem(Problem),
    InstallingUpdate,
}

#[derive(Debug, Clone)]
pub enum Outcome {
    Downloaded,
    AlreadyLocal,
    Failed(Arc<Error>),
}

#[derive(Debug, Clone)]
pub struct Finished {
    pub game: Arc<QueuedGame>,
    pub outcome: Outcome,
    pub at: SystemTime,
}

/// Results of one run: from the first download after the queue was empty.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RunCounts {
    pub downloaded: usize,
    pub already_local: usize,
    pub failed: usize,
    pub cancelled: usize,
}

/// Bytes per second.
#[derive(Debug, Clone)]
pub struct SpeedView {
    /// One per second, oldest first, at most five minutes.
    pub samples: Arc<[u64]>,
    pub now: u64,
    pub average: u64,
    pub peak: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Remaining {
    /// The current game included, the update row not.
    pub games: usize,
    pub bytes: u64,
    /// False if a size is unknown, so `bytes` is a lower bound.
    pub exact: bool,
    pub total_time: Option<Duration>,
    pub current_time: Option<Duration>,
}

#[derive(Debug, Clone)]
pub struct DownloadsState {
    pub current: Option<Current>,
    /// Rom id of the game that takes the card from `current` because of "Move to top": once `current` has
    /// stopped, or after it when it is being unpacked or cancelled. It is the first of `waiting` then.
    pub chosen: Option<i64>,
    /// Without the current game. While paused or stopped, the front entry is the first one here.
    pub waiting: Arc<[QueueEntry]>,
    /// Newest first.
    pub finished: Arc<[Finished]>,
    pub halt: Halt,
    pub run: RunCounts,
    pub speed: SpeedView,
    pub remaining: Remaining,
    /// How much of the waiting games is there, by rom id: bytes done and total. Only what a later start
    /// continues from, so a game without such a part is not in it.
    pub partials: Arc<HashMap<i64, (u64, Option<u64>)>>,
}
