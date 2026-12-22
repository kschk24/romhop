//! What is in the download queue.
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
