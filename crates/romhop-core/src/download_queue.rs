//! Persistent download queue (TASK-072.26). JSON in the data dir, written atomically after every change.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::model::Rom;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum QueueItem {
    /// Re-resolved to a full `Rom` from the server at run time.
    Rom { rom_id: i64, name: String },
    /// The updater runs when the queue reaches it; items behind it run after the restart.
    UpdateBarrier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadQueue {
    pub path: PathBuf,
    items: Vec<QueueItem>,
}

impl DownloadQueue {
    /// Missing file = empty queue; unreadable/corrupt file = empty queue too (never blocks startup).
    pub fn load(_path: &Path) -> Result<Self> {
        todo!("queue-core")
    }
    /// Atomic write (tmp + rename).
    pub fn save(&self) -> Result<()> {
        todo!("queue-core")
    }
    pub fn push_roms(&mut self, _roms: &[Rom]) {
        todo!("queue-core")
    }
    /// `false` if a barrier is already queued.
    pub fn push_update_barrier(&mut self) -> bool {
        todo!("queue-core")
    }
    pub fn pop_front(&mut self) -> Option<QueueItem> {
        todo!("queue-core")
    }
    pub fn items(&self) -> &[QueueItem] {
        &self.items
    }
    /// Number of rom items (barrier not counted).
    pub fn pending_roms(&self) -> usize {
        todo!("queue-core")
    }
    pub fn has_barrier(&self) -> bool {
        todo!("queue-core")
    }
    pub fn clear(&mut self) {
        todo!("queue-core")
    }
}
