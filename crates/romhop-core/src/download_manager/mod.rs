//! The download queue and what works through it.
mod queue_file;
mod speed;
mod state;

pub use queue_file::QueueFile;
pub use speed::SpeedHistory;
pub use state::{
    Current, DownloadsState, EntryId, Finished, Halt, Outcome, Phase, Problem, QueueEntry, QueuedGame, Remaining,
    RunCounts, SpeedView,
};
