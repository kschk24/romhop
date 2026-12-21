//! Cover thumbnails (unit covers, TASK-072.02). Never keep full-res decoded images (spike: 210 covers
//! ≈ 1.1 GB). Decode + downscale to 2x tile (`model::vm::gallery::{TILE_W, COVER_H}`) off-thread,
//! convert RGBA -> BGRA for `RenderImage`, keep a bounded LRU. Bytes come from
//! `LibraryService::cover_bytes` (core keeps the on-disk cache). Fixed pool of ~8 threads, bounded
//! queue, pending requests for tiles that left the view can be cancelled.
use std::sync::Arc;

use gpui::RenderImage;
use romhop_ui_model::LibraryService;
use romhop_ui_model::Rom;

/// Decode `bytes` and resize-to-fill `(w, h)` px. `Err` for undecodable bodies (e.g. HTML error pages).
pub fn thumbnail(bytes: &[u8], w: u32, h: u32) -> anyhow::Result<Arc<RenderImage>> {
    let _ = (bytes, w, h);
    todo!("covers: thumbnail")
}

/// Bounded LRU keyed by rom id. Inserting past `capacity` evicts the least recently used.
pub struct CoverCache<T> {
    capacity: usize,
    entries: Vec<(i64, T)>,
}

impl<T: Clone> CoverCache<T> {
    pub fn new(capacity: usize) -> Self {
        Self { capacity, entries: Vec::new() }
    }
    /// Marks as most recently used.
    pub fn get(&mut self, rom_id: i64) -> Option<T> {
        todo!("covers: get {rom_id} {}", self.capacity)
    }
    pub fn insert(&mut self, rom_id: i64, value: T) {
        let _ = value;
        todo!("covers: insert {rom_id} {}", self.entries.len())
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// State of one tile's cover as the gallery renders it.
#[derive(Clone)]
pub enum CoverState {
    Loading,
    Ready(Arc<RenderImage>),
    /// No cover or undecodable.
    Missing,
}

/// Worker pool + cache. The gallery calls `request` for visible tiles each frame and `get` to render;
/// finished loads are reported through `poll_ready` (rom ids whose state changed since last poll).
pub struct CoverLoader {
    _private: (),
}

impl CoverLoader {
    /// `threads` workers, cache of `capacity` thumbnails.
    pub fn new(library: Arc<dyn LibraryService>, threads: usize, capacity: usize) -> Self {
        let _ = (library, threads, capacity);
        todo!("covers: CoverLoader::new")
    }
    /// Queue a load if not cached or pending. Cheap to call every frame.
    pub fn request(&self, rom: &Rom) {
        todo!("covers: request {}", rom.id)
    }
    /// `None` = never requested.
    pub fn get(&self, rom_id: i64) -> Option<CoverState> {
        todo!("covers: get {rom_id}")
    }
    /// Drop queued (not yet started) requests, e.g. on platform switch.
    pub fn cancel_pending(&self) {
        todo!("covers: cancel_pending")
    }
    pub fn poll_ready(&self) -> Vec<i64> {
        todo!("covers: poll_ready")
    }
}
