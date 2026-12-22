//! Persistent download queue (TASK-072.26). JSON in the data dir, written atomically after every change.
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::cancel::CancelToken;
use crate::download::DownloadBatchSummary;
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
    /// Drop this rom wherever it sits in the queue.
    pub fn remove_rom(&mut self, id: i64) {
        self.items
            .retain(|i| !matches!(i, QueueItem::Rom { rom_id, .. } if *rom_id == id));
    }
    /// Drop every rom ahead of the update barrier (the running batch).
    pub fn drop_before_barrier(&mut self) {
        let end = self.items.iter().position(|i| *i == QueueItem::UpdateBarrier);
        self.items.drain(..end.unwrap_or(self.items.len()));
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

/// Serializes queue file access: the runner and enqueue/clear run on different threads.
static LOCK: Mutex<()> = Mutex::new(());

/// Queue size at one moment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QueueCounts {
    pub pending: usize,
    pub update_queued: bool,
}

/// Load the queue at `path`, run `f`, save it (a failed save only costs persistence), all under the process-wide lock.
pub fn with_queue<T>(path: &Path, f: impl FnOnce(&mut DownloadQueue) -> T) -> (T, QueueCounts) {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut q = DownloadQueue::load(path).unwrap_or_else(|_| DownloadQueue {
        path: path.to_path_buf(),
        items: Vec::new(),
    });
    let out = f(&mut q);
    let _ = q.save();
    let counts = QueueCounts {
        pending: q.pending_roms(),
        update_queued: q.has_barrier(),
    };
    (out, counts)
}

/// Runs one batch; calls the given `settled(rom_id)` per settled item.
pub type BatchRunner<'a> = dyn FnMut(Vec<Rom>, &mut dyn FnMut(i64)) -> DownloadBatchSummary + 'a;

/// What `run` reports to its caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueRunEvent {
    /// The queue came from a previous run and has `count` roms.
    Restored { count: usize },
    /// The queue changed (item settled, dropped or barrier popped).
    Changed(QueueCounts),
    /// The queue reached the update barrier (already removed from it): the caller runs the updater now.
    BarrierReached,
    /// The rom is gone from the server: dropped from the queue, counts as failed.
    MissingOnServer { rom_id: i64 },
    /// Server unreachable or listing failed: the queue is kept for a later run.
    ResolveFailed(String),
}

/// Drop the front item when it is this rom (items settle in FIFO order).
fn pop_rom(q: &mut DownloadQueue, id: i64) {
    if matches!(q.items().first(), Some(QueueItem::Rom { rom_id, .. }) if *rom_id == id) {
        q.pop_front();
    }
}

/// Run the persisted queue at `path` up to the update barrier (or the end).
///
/// `restored`: the queue was inherited from a previous run, report it once up front.
/// `list` returns the server's roms (ids are resolved against it); `download` runs one batch and calls the
/// given `settled(rom_id)` for every item that finished, was already local or failed (the item then leaves the queue).
pub fn run(
    path: &Path,
    restored: bool,
    cancel: &CancelToken,
    list: &mut dyn FnMut() -> std::result::Result<Vec<Rom>, String>,
    download: &mut BatchRunner<'_>,
    on_event: &mut dyn FnMut(QueueRunEvent),
) -> DownloadBatchSummary {
    let mut total = DownloadBatchSummary::default();
    if restored {
        let count = with_queue(path, |_| ()).1.pending;
        if count > 0 {
            on_event(QueueRunEvent::Restored { count });
        }
    }
    loop {
        if cancel.is_cancelled() {
            total.cancelled = true;
            return total;
        }
        // Leading roms up to the first barrier; the barrier itself when it is at the front.
        let ((segment, barrier_next), _) = with_queue(path, |q| {
            let mut segment = Vec::new();
            for item in q.items() {
                match item {
                    QueueItem::Rom { rom_id, .. } => segment.push(*rom_id),
                    QueueItem::UpdateBarrier => break,
                }
            }
            (segment, q.has_barrier())
        });
        if segment.is_empty() {
            if barrier_next {
                let (_, counts) = with_queue(path, |q| q.pop_front());
                on_event(QueueRunEvent::Changed(counts));
                on_event(QueueRunEvent::BarrierReached);
            }
            return total;
        }
        // Failure keeps the queue so a later run can retry.
        let listed = match list() {
            Ok(l) => l,
            Err(message) => {
                on_event(QueueRunEvent::ResolveFailed(message));
                return total;
            }
        };
        let mut roms = Vec::new();
        for id in &segment {
            match listed.iter().find(|r| r.id == *id) {
                Some(r) => roms.push(r.clone()),
                None => {
                    let (_, counts) = with_queue(path, |q| q.remove_rom(*id));
                    on_event(QueueRunEvent::Changed(counts));
                    on_event(QueueRunEvent::MissingOnServer { rom_id: *id });
                    total.failed += 1;
                }
            }
        }
        if roms.is_empty() {
            continue;
        }
        let mut settled = false;
        let sum = download(roms, &mut |id| {
            settled = true;
            let (_, counts) = with_queue(path, |q| pop_rom(q, id));
            on_event(QueueRunEvent::Changed(counts));
        });
        total.downloaded += sum.downloaded;
        total.skipped += sum.skipped;
        total.failed += sum.failed;
        if sum.cancelled {
            total.cancelled = true;
            return total;
        }
        // A setup error settles nothing: the same batch would run forever. It stays queued for later.
        if !settled {
            return total;
        }
    }
}
