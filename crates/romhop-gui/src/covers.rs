//! Cover thumbnails (unit covers, TASK-072.02). Never keep full-res decoded images (spike: 210 covers
//! ≈ 1.1 GB). Decode + downscale to 2x tile (`model::vm::gallery::{TILE_W, COVER_H}`) off-thread,
//! convert RGBA -> BGRA for `RenderImage`, keep a bounded LRU. Bytes come from
//! `LibraryService::cover_bytes` (core keeps the on-disk cache). Fixed pool of ~8 threads, bounded
//! queue, pending requests for tiles that left the view can be cancelled.
use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;

use gpui::RenderImage;
use image::{Frame, imageops::FilterType};
use romhop_ui_model::LibraryService;
use romhop_ui_model::Rom;
use romhop_ui_model::vm::gallery::{COVER_H, TILE_W};

/// Requests beyond this are dropped; the gallery asks again on a later frame.
const MAX_QUEUE: usize = 256;

/// Decode `bytes` and resize-to-fill `(w, h)` px. `Err` for undecodable bodies (e.g. HTML error pages).
pub fn thumbnail(bytes: &[u8], w: u32, h: u32) -> anyhow::Result<Arc<RenderImage>> {
    let img = image::load_from_memory(bytes)?;
    let mut rgba = img.resize_to_fill(w, h, FilterType::Triangle).into_rgba8();
    for px in rgba.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    Ok(Arc::new(RenderImage::new([Frame::new(rgba)])))
}

/// Bounded LRU keyed by rom id. Inserting past `capacity` evicts the least recently used.
pub struct CoverCache<T> {
    capacity: usize,
    /// Least recently used first, most recently used last.
    entries: Vec<(i64, T)>,
}

impl<T: Clone> CoverCache<T> {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            entries: Vec::new(),
        }
    }
    /// Marks as most recently used.
    pub fn get(&mut self, rom_id: i64) -> Option<T> {
        let pos = self.entries.iter().position(|(id, _)| *id == rom_id)?;
        let entry = self.entries.remove(pos);
        let value = entry.1.clone();
        self.entries.push(entry);
        Some(value)
    }
    pub fn insert(&mut self, rom_id: i64, value: T) {
        self.entries.retain(|(id, _)| *id != rom_id);
        self.entries.push((rom_id, value));
        while self.entries.len() > self.capacity {
            self.entries.remove(0);
        }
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

struct State {
    /// Requested, not yet picked up by a worker.
    queue: VecDeque<Rom>,
    /// Queued or being loaded.
    pending: HashSet<i64>,
    cache: CoverCache<CoverState>,
    /// Finished since the last `poll_ready`.
    ready: Vec<i64>,
    /// First load failure not yet taken by `take_first_error` (later failures are dropped).
    first_error: Option<String>,
    /// A failure was already recorded: report once, not per tile.
    error_seen: bool,
    shutdown: bool,
}

struct Shared {
    state: Mutex<State>,
    work: Condvar,
}

fn lock(shared: &Shared) -> MutexGuard<'_, State> {
    shared.state.lock().unwrap_or_else(|e| e.into_inner())
}

/// Worker pool + cache. The gallery calls `request` for visible tiles each frame and `get` to render;
/// finished loads are reported through `poll_ready` (rom ids whose state changed since last poll).
pub struct CoverLoader {
    shared: Arc<Shared>,
}

impl CoverLoader {
    /// `threads` workers, cache of `capacity` thumbnails.
    pub fn new(library: Arc<dyn LibraryService>, threads: usize, capacity: usize) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                queue: VecDeque::new(),
                pending: HashSet::new(),
                cache: CoverCache::new(capacity),
                ready: Vec::new(),
                first_error: None,
                error_seen: false,
                shutdown: false,
            }),
            work: Condvar::new(),
        });
        for _ in 0..threads {
            let shared = Arc::clone(&shared);
            let library = Arc::clone(&library);
            thread::spawn(move || worker(&shared, library.as_ref()));
        }
        Self { shared }
    }
    /// Queue a load if not cached or pending. Cheap to call every frame.
    pub fn request(&self, rom: &Rom) {
        let mut st = lock(&self.shared);
        if st.pending.contains(&rom.id) || st.cache.get(rom.id).is_some() {
            return;
        }
        if st.queue.len() >= MAX_QUEUE {
            return;
        }
        st.pending.insert(rom.id);
        st.queue.push_back(rom.clone());
        drop(st);
        self.shared.work.notify_one();
    }
    /// `None` = never requested.
    pub fn get(&self, rom_id: i64) -> Option<CoverState> {
        let mut st = lock(&self.shared);
        if let Some(state) = st.cache.get(rom_id) {
            return Some(state);
        }
        if st.pending.contains(&rom_id) {
            return Some(CoverState::Loading);
        }
        None
    }
    /// Drop queued (not yet started) requests, e.g. on platform switch.
    pub fn cancel_pending(&self) {
        let mut st = lock(&self.shared);
        let State { queue, pending, .. } = &mut *st;
        for rom in queue.drain(..) {
            pending.remove(&rom.id);
        }
    }
    /// The first cover failure of this session (once), for the Activity log.
    pub fn take_first_error(&self) -> Option<String> {
        lock(&self.shared).first_error.take()
    }
    pub fn poll_ready(&self) -> Vec<i64> {
        std::mem::take(&mut lock(&self.shared).ready)
    }
}

impl Drop for CoverLoader {
    fn drop(&mut self) {
        lock(&self.shared).shutdown = true;
        self.shared.work.notify_all();
    }
}

fn worker(shared: &Shared, library: &dyn LibraryService) {
    loop {
        let rom = {
            let mut st = lock(shared);
            loop {
                if st.shutdown {
                    return;
                }
                if let Some(rom) = st.queue.pop_front() {
                    break rom;
                }
                st = shared.work.wait(st).unwrap_or_else(|e| e.into_inner());
            }
        };
        let (cover, error) = load(library, &rom);
        let mut st = lock(shared);
        if let Some(e) = error
            && !st.error_seen
        {
            st.error_seen = true;
            st.first_error = Some(format!(
                "Cover for \"{}\" failed: {e} (further cover errors are not logged)",
                rom.name
            ));
        }
        st.pending.remove(&rom.id);
        st.cache.insert(rom.id, cover);
        st.ready.push(rom.id);
    }
}

fn load(library: &dyn LibraryService, rom: &Rom) -> (CoverState, Option<String>) {
    let w = (TILE_W * 2.0).round() as u32;
    let h = (COVER_H * 2.0).round() as u32;
    match library.cover_bytes(rom) {
        Ok(Some(bytes)) => match thumbnail(&bytes, w, h) {
            Ok(img) => (CoverState::Ready(img), None),
            Err(e) => (CoverState::Missing, Some(format!("not a decodable image ({e})"))),
        },
        Ok(None) => (CoverState::Missing, None),
        Err(e) => (CoverState::Missing, Some(e.to_string())),
    }
}
