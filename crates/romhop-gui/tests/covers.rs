use std::io::Cursor;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgba, RgbaImage};
use romhop_gui::covers::{CoverCache, CoverLoader, CoverState, thumbnail};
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
fn cache_evicts_least_recently_used_past_capacity() {
    let mut cache = CoverCache::new(2);
    cache.insert(1, "a");
    cache.insert(2, "b");
    assert_eq!(cache.get(1), Some("a")); // 2 is now least recently used
    cache.insert(3, "c");
    assert_eq!(cache.get(2), None);
    assert_eq!(cache.get(1), Some("a"));
    assert_eq!(cache.get(3), Some("c"));
    assert_eq!(cache.len(), 2);
}

#[test]
fn loader_ready_for_cover_missing_for_no_or_bad_cover() {
    let lib = Arc::new(FakeLibrary::with_roms(sample_roms()));
    lib.covers.lock().unwrap().insert(1, png(8, 8, [0, 255, 0, 255]));
    lib.covers.lock().unwrap().insert(2, b"<html>".to_vec());
    let roms = sample_roms();
    let loader = CoverLoader::new(lib, 2, 16);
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
    let loader = CoverLoader::new(lib, 0, 16);
    loader.request(&roms[3]);
    loader.request(&roms[4]);
    assert!(matches!(loader.get(4), Some(CoverState::Loading)));
    loader.cancel_pending();
    assert!(loader.get(4).is_none());
    assert!(loader.get(5).is_none());
}
