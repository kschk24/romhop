//! Cover thumbnails (unit covers, TASK-072.02). Never keep full-res decoded images (spike: 210 covers
//! ≈ 1.1 GB). Decode + downscale to the thumbnail size (`model::vm::gallery::{THUMB_W, THUMB_H}`) off-thread,
//! convert RGBA -> BGRA for `RenderImage`, keep a byte-budgeted LRU. Bytes come from
//! `LibraryService::cover_bytes` (core keeps the on-disk cache of the full-size source). On top of that
//! the downscaled thumbnail is persisted as a small lossless WebP (`ThumbDisk`), so revisiting a platform
//! after a memory eviction skips the source read, the full decode and the resize. Fixed pool of ~8
//! threads, bounded queue, pending requests for tiles that left the view can be cancelled.
//!
//! Memory budget: one thumbnail is `THUMB_W x THUMB_H` BGRA (~480 KB). The budget is in bytes
//! (`DEFAULT_MEM_BUDGET`, 384 MiB ~ 800 thumbnails), so one platform's visible + scrolled covers stay
//! resident while large libraries cannot grow without bound; misses fall back to the cheap disk thumb.
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;

use gpui::RenderImage;
use image::{Frame, ImageFormat, RgbaImage, imageops::FilterType};
use romhop_ui_model::LibraryService;
use romhop_ui_model::Rom;
use romhop_ui_model::vm::gallery::{THUMB_H, THUMB_W};

/// Requests beyond this are dropped; the gallery asks again on a later frame.
const MAX_QUEUE: usize = 256;

/// Memory budget of the cover cache (see module docs).
pub const DEFAULT_MEM_BUDGET: usize = 384 * 1024 * 1024;

/// Decode `bytes` and resize-to-fill `(w, h)` px, still RGBA. `Err` for undecodable bodies (e.g. HTML error pages).
fn resize_rgba(bytes: &[u8], w: u32, h: u32) -> anyhow::Result<RgbaImage> {
    let img = image::load_from_memory(bytes)?;
    Ok(img.resize_to_fill(w, h, FilterType::Triangle).into_rgba8())
}

/// RGBA -> BGRA `RenderImage` (what GPUI paints).
fn to_render_image(mut rgba: RgbaImage) -> Arc<RenderImage> {
    for px in rgba.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    Arc::new(RenderImage::new([Frame::new(rgba)]))
}

/// Decode `bytes` and resize-to-fill `(w, h)` px. `Err` for undecodable bodies (e.g. HTML error pages).
pub fn thumbnail(bytes: &[u8], w: u32, h: u32) -> anyhow::Result<Arc<RenderImage>> {
    Ok(to_render_image(resize_rgba(bytes, w, h)?))
}

/// Approximate heap size of a decoded thumbnail, the weight the memory cache budgets by.
fn image_bytes(w: u32, h: u32) -> usize {
    w as usize * h as usize * 4
}

/// Weight of a `Loading`/`Missing` placeholder.
const PLACEHOLDER_BYTES: usize = 64;

/// On-disk thumbnail cache: `<dir>/<rom id>-<hash of source cover url>-<w>x<h>.webp`. A changed cover url
/// (RomM versions it) or tile size yields a new name, and storing it deletes the stale files of that rom.
#[derive(Clone, Debug)]
pub struct ThumbDisk {
    dir: PathBuf,
}

impl ThumbDisk {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn prefix(rom: &Rom) -> String {
        format!("{}-", rom.id)
    }

    fn file_name(rom: &Rom, w: u32, h: u32) -> String {
        // FNV-1a: stable across Rust versions, unlike `DefaultHasher`.
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for b in rom.url_cover.as_deref().unwrap_or("").bytes() {
            hash = (hash ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
        format!("{}{hash:016x}-{w}x{h}.webp", Self::prefix(rom))
    }

    /// The stored thumbnail, `None` when absent or unreadable (a corrupt file is treated as a miss).
    pub fn load(&self, rom: &Rom, w: u32, h: u32) -> Option<RgbaImage> {
        let bytes = fs::read(self.dir.join(Self::file_name(rom, w, h))).ok()?;
        let img = image::load_from_memory_with_format(&bytes, ImageFormat::WebP)
            .ok()?
            .into_rgba8();
        (img.dimensions() == (w, h)).then_some(img)
    }

    /// Persist `img` (atomic rename) and delete this rom's older thumbnails. Best effort: errors are ignored,
    /// the cache is an optimisation.
    pub fn store(&self, rom: &Rom, w: u32, h: u32, img: &RgbaImage) {
        let mut out = Cursor::new(Vec::new());
        if img.write_to(&mut out, ImageFormat::WebP).is_err() || fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        let name = Self::file_name(rom, w, h);
        let tmp = self.dir.join(format!("{name}.tmp"));
        if fs::write(&tmp, out.into_inner()).is_err() || fs::rename(&tmp, self.dir.join(&name)).is_err() {
            let _ = fs::remove_file(&tmp);
            return;
        }
        if let Ok(rd) = fs::read_dir(&self.dir) {
            let prefix = Self::prefix(rom);
            for entry in rd.flatten() {
                let f = entry.file_name();
                let f = f.to_string_lossy();
                if f.starts_with(&prefix) && f != name {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }
}

/// LRU keyed by rom id, bounded by total weight in bytes. Inserting past `budget` evicts the least recently
/// used entries; the newest entry always stays, even if it alone exceeds the budget.
pub struct CoverCache<T> {
    budget: usize,
    used: usize,
    /// Least recently used first, most recently used last: `(rom id, value, weight)`.
    entries: Vec<(i64, T, usize)>,
}

impl<T: Clone> CoverCache<T> {
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            budget: budget_bytes,
            used: 0,
            entries: Vec::new(),
        }
    }
    /// Marks as most recently used.
    pub fn get(&mut self, rom_id: i64) -> Option<T> {
        let pos = self.entries.iter().position(|(id, ..)| *id == rom_id)?;
        let entry = self.entries.remove(pos);
        let value = entry.1.clone();
        self.entries.push(entry);
        Some(value)
    }
    /// `bytes` = weight of `value` against the budget.
    pub fn insert(&mut self, rom_id: i64, value: T, bytes: usize) {
        if let Some(pos) = self.entries.iter().position(|(id, ..)| *id == rom_id) {
            self.used -= self.entries.remove(pos).2;
        }
        self.entries.push((rom_id, value, bytes));
        self.used += bytes;
        while self.used > self.budget && self.entries.len() > 1 {
            self.used -= self.entries.remove(0).2;
        }
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    /// Total weight currently held.
    pub fn bytes(&self) -> usize {
        self.used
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
    /// Ids only `request_passing` asked for.
    passing: HashSet<i64>,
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
    disk: Option<ThumbDisk>,
}

fn lock(shared: &Shared) -> MutexGuard<'_, State> {
    shared.state.lock().unwrap_or_else(|e| e.into_inner())
}

/// Worker pool + cache. The gallery calls `request` for visible tiles each frame and `get` to render;
/// finished loads are reported through `poll_ready` (rom ids whose state changed since last poll).
pub struct CoverLoader {
    shared: Arc<Shared>,
}

/// Cover worker threads of the app's loader.
const THREADS: usize = 8;

impl CoverLoader {
    /// The app's one loader, shared by the screens that show covers: `DEFAULT_MEM_BUDGET`, thumbnails on disk.
    pub fn app(library: Arc<dyn LibraryService>) -> Arc<Self> {
        let disk = ThumbDisk::new(romhop_ui_model::thumbs_dir());
        Arc::new(Self::with_options(library, THREADS, DEFAULT_MEM_BUDGET, Some(disk)))
    }

    /// `threads` workers; `mem_budget` in bytes (see `DEFAULT_MEM_BUDGET`); `disk` = thumbnail store
    /// (at `romhop_ui_model::thumbs_dir()` in the app), `None` disables it.
    pub fn with_options(
        library: Arc<dyn LibraryService>,
        threads: usize,
        mem_budget: usize,
        disk: Option<ThumbDisk>,
    ) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                queue: VecDeque::new(),
                pending: HashSet::new(),
                passing: HashSet::new(),
                cache: CoverCache::new(mem_budget),
                ready: Vec::new(),
                first_error: None,
                error_seen: false,
                shutdown: false,
            }),
            work: Condvar::new(),
            disk,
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
        self.enqueue(rom, false);
    }
    /// [`request`](Self::request) for a screen that drops its loads when it is left (`cancel_passing`).
    /// A load `request` asks for too stays.
    pub fn request_passing(&self, rom: &Rom) {
        self.enqueue(rom, true);
    }
    fn enqueue(&self, rom: &Rom, passing: bool) {
        let mut st = lock(&self.shared);
        if !passing {
            st.passing.remove(&rom.id);
        }
        if st.pending.contains(&rom.id) || st.cache.get(rom.id).is_some() {
            return;
        }
        if st.queue.len() >= MAX_QUEUE {
            return;
        }
        st.pending.insert(rom.id);
        if passing {
            st.passing.insert(rom.id);
        }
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
        let State {
            queue,
            pending,
            passing,
            ..
        } = &mut *st;
        for rom in queue.drain(..) {
            pending.remove(&rom.id);
            passing.remove(&rom.id);
        }
    }
    /// Drop queued requests that only `request_passing` made.
    pub fn cancel_passing(&self) {
        let mut st = lock(&self.shared);
        let State {
            queue,
            pending,
            passing,
            ..
        } = &mut *st;
        queue.retain(|rom| {
            let drop = passing.remove(&rom.id);
            if drop {
                pending.remove(&rom.id);
            }
            !drop
        });
    }
    /// Loads are queued or running.
    pub fn busy(&self) -> bool {
        !lock(&self.shared).pending.is_empty()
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
        let (cover, error) = load(library, shared.disk.as_ref(), &rom);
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
        st.passing.remove(&rom.id);
        let weight = match &cover {
            CoverState::Ready(_) => {
                let (w, h) = thumb_size();
                image_bytes(w, h)
            }
            _ => PLACEHOLDER_BYTES,
        };
        st.cache.insert(rom.id, cover, weight);
        st.ready.push(rom.id);
    }
}

/// Thumbnail pixel size: 2x the gallery tile.
fn thumb_size() -> (u32, u32) {
    (THUMB_W as u32, THUMB_H as u32)
}

fn load(library: &dyn LibraryService, disk: Option<&ThumbDisk>, rom: &Rom) -> (CoverState, Option<String>) {
    let (w, h) = thumb_size();
    if let Some(img) = disk.and_then(|d| d.load(rom, w, h)) {
        return (CoverState::Ready(to_render_image(img)), None);
    }
    match library.cover_bytes(rom) {
        Ok(Some(bytes)) => match resize_rgba(&bytes, w, h) {
            Ok(img) => {
                if let Some(d) = disk {
                    d.store(rom, w, h, &img);
                }
                (CoverState::Ready(to_render_image(img)), None)
            }
            Err(e) => (CoverState::Missing, Some(format!("not a decodable image ({e})"))),
        },
        Ok(None) => (CoverState::Missing, None),
        Err(e) => (CoverState::Missing, Some(e.to_string())),
    }
}
