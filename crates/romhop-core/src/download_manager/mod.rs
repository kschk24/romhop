//! The download queue and what works through it.
mod queue_file;
mod state;

pub use queue_file::QueueFile;
pub use state::{EntryId, QueueEntry, QueuedGame};
