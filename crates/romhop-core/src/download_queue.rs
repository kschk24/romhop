//! Persistent download queue (TASK-072.26). JSON in the data dir, written atomically after every change.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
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
    pub fn load(path: &Path) -> Result<Self> {
        let items = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<QueueItem>>(&b).ok())
            .unwrap_or_default();
        Ok(Self {
            path: path.to_path_buf(),
            items,
        })
    }
    /// Atomic write (tmp + rename).
    pub fn save(&self) -> Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        }
        let mut tmp = self.path.clone().into_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        std::fs::write(&tmp, serde_json::to_vec_pretty(&self.items)?).map_err(|e| Error::io(&tmp, e))?;
        std::fs::rename(&tmp, &self.path).map_err(|e| Error::io(&self.path, e))
    }
    pub fn push_roms(&mut self, roms: &[Rom]) {
        self.items.extend(roms.iter().map(|r| QueueItem::Rom {
            rom_id: r.id,
            name: r.name.clone(),
        }));
    }
    /// `false` if a barrier is already queued.
    pub fn push_update_barrier(&mut self) -> bool {
        if self.has_barrier() {
            return false;
        }
        self.items.push(QueueItem::UpdateBarrier);
        true
    }
    pub fn pop_front(&mut self) -> Option<QueueItem> {
        (!self.items.is_empty()).then(|| self.items.remove(0))
    }
    pub fn items(&self) -> &[QueueItem] {
        &self.items
    }
    /// Number of rom items (barrier not counted).
    pub fn pending_roms(&self) -> usize {
        self.items.iter().filter(|i| matches!(i, QueueItem::Rom { .. })).count()
    }
    pub fn has_barrier(&self) -> bool {
        self.items.contains(&QueueItem::UpdateBarrier)
    }
    pub fn clear(&mut self) {
        self.items.clear();
    }
}
