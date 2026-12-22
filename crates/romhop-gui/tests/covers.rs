use std::io::Cursor;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgba, RgbaImage};
use romhop_gui::covers::{CoverCache, CoverLoader, CoverState, ThumbDisk, thumbnail};
use romhop_ui_model::fakes::{FakeLibrary, sample_roms};

fn png(w: u32, h: u32, px: [u8; 4]) -> Vec<u8> {
    let img = RgbaImage::from_pixel(w, h, Rgba(px));
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}

#[test]
fn thumbnail_fills_target_as_bgra_and_rejects_bad_bytes() {
    // Pure red source, 10x20 -> 4x4 resize-to-fill. BGRA pixel of red is [0, 0, 255, 255].
    let img = thumbnail(&png(10, 20, [255, 0, 0, 255]), 4, 4).unwrap();
    let bytes = img.as_bytes(0).unwrap();
    assert_eq!(bytes.len(), 4 * 4 * 4);
    assert_eq!(&bytes[..4], &[0, 0, 255, 255]);
    assert!(thumbnail(b"<html>error</html>", 4, 4).is_err());
}

#[test]
fn cache_evicts_least_recently_used_past_byte_budget() {
    let mut cache = CoverCache::new(20);
    cache.insert(1, "a", 10);
    cache.insert(2, "b", 10);
    assert_eq!(cache.get(1), Some("a")); // 2 is now least recently used
    cache.insert(3, "c", 10);
    assert_eq!(cache.get(2), None);
    assert_eq!(cache.get(1), Some("a"));
    assert_eq!(cache.get(3), Some("c"));
    assert_eq!((cache.len(), cache.bytes()), (2, 20));
    // Re-insert replaces the weight; an oversized newest entry stays alone.
    cache.insert(3, "c2", 5);
    assert_eq!(cache.bytes(), 15);
    cache.insert(9, "big", 100);
    assert_eq!((cache.len(), cache.get(9)), (1, Some("big")));
}

#[test]
fn loader_ready_for_cover_missing_for_no_or_bad_cover() {
    let lib = Arc::new(FakeLibrary::with_roms(sample_roms()));
    lib.covers.lock().unwrap().insert(1, png(8, 8, [0, 255, 0, 255]));
    lib.covers.lock().unwrap().insert(2, b"<html>".to_vec());
    let roms = sample_roms();
    let loader = CoverLoader::with_options(lib, 2, 1 << 30, None);
    for rom in &roms[..3] {
        loader.request(rom);
    }
    let mut done = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(10);
    while done.len() < 3 && Instant::now() < deadline {
        done.extend(loader.poll_ready());
        thread::yield_now();
    }
    assert_eq!(done.len(), 3);
    assert!(matches!(loader.get(1), Some(CoverState::Ready(_))));
    assert!(matches!(loader.get(2), Some(CoverState::Missing)));
    assert!(matches!(loader.get(3), Some(CoverState::Missing)));
    assert!(loader.get(4).is_none());
}

#[test]
fn cancel_pending_drops_queued_requests() {
    // No workers: requests stay queued, so cancelling is deterministic.
    let lib = Arc::new(FakeLibrary::with_roms(sample_roms()));
    let roms = sample_roms();
    let loader = CoverLoader::with_options(lib, 0, 1 << 30, None);
    loader.request(&roms[3]);
    loader.request(&roms[4]);
    assert!(matches!(loader.get(4), Some(CoverState::Loading)));
    loader.cancel_pending();
    assert!(loader.get(4).is_none());
    assert!(loader.get(5).is_none());
}

fn load_one(loader: &CoverLoader, id: i64) -> CoverState {
    let deadline = Instant::now() + Duration::from_secs(10);
    while loader.get(id).is_none_or(|s| matches!(s, CoverState::Loading)) && Instant::now() < deadline {
        thread::yield_now();
    }
    loader.get(id).unwrap()
}

#[test]
fn disk_thumbnail_skips_source_and_is_replaced_when_cover_url_changes() {
    let dir = tempfile::tempdir().unwrap();
    let thumbs = dir.path().join("thumbs");
    let mut rom = sample_roms().remove(0);
    rom.url_cover = Some("/cover?ts=1".into());
    let lib = Arc::new(FakeLibrary::with_roms(vec![rom.clone()]));
    lib.covers.lock().unwrap().insert(rom.id, png(8, 8, [0, 255, 0, 255]));
    let loader = CoverLoader::with_options(lib.clone(), 1, 1 << 30, Some(ThumbDisk::new(&thumbs)));
    loader.request(&rom);
    assert!(matches!(load_one(&loader, rom.id), CoverState::Ready(_)));
    let files = |d: &std::path::Path| std::fs::read_dir(d).unwrap().count();
    assert_eq!(files(&thumbs), 1);

    // Fresh loader (empty memory) + source gone: the stored thumbnail alone serves it.
    lib.covers.lock().unwrap().clear();
    let loader = CoverLoader::with_options(lib.clone(), 1, 1 << 30, Some(ThumbDisk::new(&thumbs)));
    loader.request(&rom);
    assert!(matches!(load_one(&loader, rom.id), CoverState::Ready(_)));

    // New cover url: stored thumbnail is stale, the source is read again and the old file is deleted.
    rom.url_cover = Some("/cover?ts=2".into());
    let loader = CoverLoader::with_options(lib.clone(), 1, 1 << 30, Some(ThumbDisk::new(&thumbs)));
    loader.request(&rom);
    assert!(matches!(load_one(&loader, rom.id), CoverState::Missing));
    lib.covers.lock().unwrap().insert(rom.id, png(8, 8, [255, 0, 0, 255]));
    let loader = CoverLoader::with_options(lib, 1, 1 << 30, Some(ThumbDisk::new(&thumbs)));
    loader.request(&rom);
    assert!(matches!(load_one(&loader, rom.id), CoverState::Ready(_)));
    assert_eq!(files(&thumbs), 1);
}

#[test]
fn leaving_drops_only_the_loads_nobody_else_asked_for() {
    let roms = sample_roms();
    let library = Arc::new(FakeLibrary::with_roms(roms.clone()));
    // No workers: what is queued stays queued.
    let covers = CoverLoader::with_options(library, 0, 1024, None);
    covers.request_passing(&roms[0]);
    covers.request_passing(&roms[1]);
    covers.request(&roms[1]);
    covers.request(&roms[2]);
    covers.request_passing(&roms[2]);
    covers.cancel_passing();
    let queued: Vec<bool> = roms[..3].iter().map(|r| covers.get(r.id).is_some()).collect();
    assert_eq!(queued, [false, true, true]);
}
