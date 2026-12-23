#![allow(clippy::erasing_op)]
use std::io::{Cursor, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use romhop_core::cancel::CancelToken;
use romhop_core::config::{Settings, default_settings};
use romhop_core::download::{DownloadOptions, RateLimiter, discard_partial, download_rom};
use romhop_core::mapping_cache::MappingCache;
use romhop_core::romm_client::RommClient;
use romhop_core::{Error, Overrides, Rom};

fn serve(payload: Vec<u8>) -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.server_addr().to_ip().unwrap());
    std::thread::spawn(move || {
        if let Ok(req) = server.recv() {
            let _ = req.respond(tiny_http::Response::from_data(payload));
        }
    });
    url
}

fn zip_bytes(members: &[(&str, &str)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in members {
        w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(content.as_bytes()).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn rom(id: i64, slug: &str, fs_name: &str, no_ext: &str, multi: bool) -> Rom {
    Rom {
        id,
        name: no_ext.into(),
        platform_slug: slug.into(),
        fs_name: fs_name.into(),
        fs_name_no_ext: no_ext.into(),
        has_multiple_files: multi,
        ..Default::default()
    }
}

fn run<'a>(
    rom: &Rom,
    payload: Vec<u8>,
    root: &'a std::path::Path,
    cache: &'a mut MappingCache,
    cancel: Option<&'a CancelToken>,
    on_progress: Option<&'a mut dyn FnMut(u64, Option<u64>)>,
) -> romhop_core::Result<std::path::PathBuf> {
    let client = RommClient::new(&serve(payload), "tok");
    let ov: &'static Overrides = Box::leak(Box::new(Overrides::new()));
    download_rom(
        rom,
        &client,
        DownloadOptions {
            roms_root: root,
            cache,
            overrides: ov,
            is_multi_file: None,
            on_progress,
            on_received: None,
            cancel,
            pause: None,
            rate_limit_kbps: romhop_core::download::fixed_limit(0),
        },
    )
}

fn no_part_files(root: &std::path::Path) -> bool {
    fn walk(p: &std::path::Path) -> bool {
        std::fs::read_dir(p).unwrap().all(|e| {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p)
            } else {
                p.extension().is_none_or(|x| x != "part")
            }
        })
    }
    walk(root)
}

#[test]
fn single_file_flat_cached_and_progress() {
    let dir = tempfile::tempdir().unwrap();
    let mut cache = MappingCache::load(&dir.path().join("c.json")).unwrap();
    let r = rom(7, "genesis", "Sonic (USA).md", "Sonic (USA)", false);
    let mut seen = Vec::new();
    let mut cb = |d: u64, t: Option<u64>| seen.push((d, t));
    let written = run(&r, b"MDDATA".to_vec(), dir.path(), &mut cache, None, Some(&mut cb)).unwrap();
    assert_eq!(written, dir.path().join("genesis").join("Sonic (USA).md"));
    assert_eq!(std::fs::read(&written).unwrap(), b"MDDATA");
    assert!(!dir.path().join("genesis/Sonic (USA)").exists());
    assert!(!dir.path().join("genesis/Sonic (USA).m3u").exists());
    assert!(no_part_files(dir.path()));
    assert_eq!(seen.last(), Some(&(6, Some(6))));
    let reloaded = MappingCache::load(&dir.path().join("c.json")).unwrap();
    assert_eq!(reloaded.find_by_basename("Sonic (USA)", None).unwrap().rom_id, 7);
}

#[test]
fn zip_rom_stays_flat() {
    let dir = tempfile::tempdir().unwrap();
    let mut cache = MappingCache::load(&dir.path().join("c.json")).unwrap();
    let payload = zip_bytes(&[("Sonic Advance (USA).gba", "ROM")]);
    let r = rom(8, "gba", "Sonic Advance (USA).zip", "Sonic Advance (USA)", false);
    let written = run(&r, payload.clone(), dir.path(), &mut cache, None, None).unwrap();
    assert_eq!(written, dir.path().join("gba").join("Sonic Advance (USA).zip"));
    assert_eq!(std::fs::read(&written).unwrap(), payload);
}

#[test]
fn bundle_extracted_to_subfolder_with_own_m3u() {
    let dir = tempfile::tempdir().unwrap();
    let mut cache = MappingCache::load(&dir.path().join("c.json")).unwrap();
    // RomM's bundled .m3u and noload.txt must be dropped; write_game rebuilds them.
    let payload = zip_bytes(&[
        ("FF7.m3u", "x\n"),
        ("FF7/noload.txt", ""),
        ("FF7 (Disc 1).cue", "CUE1"),
        ("FF7 (Disc 1).bin", "BIN1"),
        ("FF7 (Disc 2).cue", "CUE2"),
    ]);
    let r = rom(9, "psx", "FF7.cue", "FF7", false); // non-archive ext + PK head => bundle
    let m3u = run(&r, payload, dir.path(), &mut cache, None, None).unwrap();
    let folder = dir.path().join("psx/FF7");
    assert_eq!(m3u, dir.path().join("psx/FF7.m3u"));
    assert_eq!(
        std::fs::read_to_string(&m3u).unwrap(),
        "FF7/FF7 (Disc 1).cue\nFF7/FF7 (Disc 2).cue\n"
    );
    assert_eq!(
        std::fs::read_to_string(folder.join("FF7 (Disc 1).cue")).unwrap(),
        "CUE1"
    );
    assert!(folder.join("noload.txt").exists());
    assert!(!folder.join("FF7.m3u").exists());
    assert!(no_part_files(dir.path()));
    assert_eq!(cache.find_by_basename("FF7", None).unwrap().rom_id, 9);
}

#[test]
fn cancel_midstream_cleans_up() {
    let dir = tempfile::tempdir().unwrap();
    let mut cache = MappingCache::load(&dir.path().join("c.json")).unwrap();
    let token = CancelToken::new();
    let t2 = token.clone();
    let mut cb = move |_: u64, _: Option<u64>| t2.cancel();
    let r = rom(3, "3ds", "Big.3ds", "Big", false);
    let err = run(
        &r,
        vec![7u8; 300_000],
        dir.path(),
        &mut cache,
        Some(&token),
        Some(&mut cb),
    )
    .unwrap_err();
    assert!(matches!(err, Error::Cancelled));
    assert!(no_part_files(dir.path()));
    assert!(!dir.path().join("3ds/Big.3ds").exists());
}

#[test]
fn unusable_roms_root_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("afile");
    std::fs::write(&file, "x").unwrap();
    let mut cache = MappingCache::load(&dir.path().join("c.json")).unwrap();
    let r = rom(1, "gba", "A.gba", "A", false);
    let err = run(&r, b"D".to_vec(), &file.join("games"), &mut cache, None, None).unwrap_err();
    assert!(matches!(err, Error::RomsRoot(_)));
}

type Clock = Arc<Mutex<Duration>>;

fn limiter(kbps: Arc<Mutex<u64>>) -> (RateLimiter, Clock, Arc<Mutex<Vec<Duration>>>) {
    let t: Clock = Arc::new(Mutex::new(Duration::ZERO));
    let slept = Arc::new(Mutex::new(Vec::new()));
    let (tc, sc) = (t.clone(), slept.clone());
    let rl = RateLimiter::with_clock(
        Box::new(move || *kbps.lock().unwrap()),
        Box::new(move || *tc.lock().unwrap()),
        Box::new(move |d| sc.lock().unwrap().push(d)),
    );
    (rl, t, slept)
}

fn total(s: &Arc<Mutex<Vec<Duration>>>) -> f64 {
    s.lock().unwrap().iter().map(|d| d.as_secs_f64()).sum()
}

#[test]
fn rate_limiter_unlimited_sleeps_when_ahead_not_when_under_and_follows_live_cap() {
    // unlimited never sleeps
    let (mut rl, _, slept) = limiter(Arc::new(Mutex::new(0)));
    rl.tick(10_000_000);
    assert!(slept.lock().unwrap().is_empty());

    // ahead of cap: 200 KiB at 100 KiB/s, ~0 elapsed => ~2s
    let (mut rl, _, slept) = limiter(Arc::new(Mutex::new(100)));
    rl.tick(200 * 1024);
    assert!((total(&slept) - 2.0).abs() < 0.05);

    // under cap: 100 KiB after 10s => no sleep
    let (mut rl, t, slept) = limiter(Arc::new(Mutex::new(100)));
    *t.lock().unwrap() = Duration::from_secs(10);
    rl.tick(100 * 1024);
    assert!(slept.lock().unwrap().is_empty());

    // cap dropped mid-stream
    let cap = Arc::new(Mutex::new(0));
    let (mut rl, _, slept) = limiter(cap.clone());
    rl.tick(1_000_000);
    assert!(slept.lock().unwrap().is_empty());
    *cap.lock().unwrap() = 100;
    rl.tick(1_000_000 + 200 * 1024);
    assert!((total(&slept) - 2.0).abs() < 0.05);
}

#[test]
fn rate_limit_is_re_read_during_download() {
    use std::sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    };
    let calls = Arc::new(AtomicU64::new(0));
    let c = calls.clone();
    let source: romhop_core::download::RateLimitSource = Arc::new(move || c.fetch_add(1, Ordering::SeqCst) * 0);
    let dir = tempfile::tempdir().unwrap();
    let mut cache = MappingCache::load(&dir.path().join("c.json")).unwrap();
    let r = rom(1, "gba", "A.gba", "A", false);
    let payload = vec![1u8; 200_000]; // > 3 chunks
    let client = RommClient::new(&serve(payload), "tok");
    let ov = Overrides::new();
    download_rom(
        &r,
        &client,
        DownloadOptions {
            roms_root: dir.path(),
            cache: &mut cache,
            overrides: &ov,
            is_multi_file: None,
            on_progress: None,
            on_received: None,
            cancel: None,
            pause: None,
            rate_limit_kbps: source,
        },
    )
    .unwrap();
    assert!(calls.load(Ordering::SeqCst) >= 3, "limit consulted once per chunk");
}

// ---- HTTP Range resume (TASK-072.26) ----

/// (Range, If-Range) request headers.
type RangeHeaders = (Option<String>, Option<String>);

/// Rom `body`, 100 bytes of 0..100, served with ETag "e1" like RomM. Honors Range + If-Range.
/// Records (Range, If-Range) of each request on the channel; serves `n` requests.
fn serve_ranged(body: Vec<u8>, etag: &'static str, n: usize) -> (String, std::sync::mpsc::Receiver<RangeHeaders>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.server_addr().to_ip().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for _ in 0..n {
            let req = server.recv().unwrap();
            let h = |name: &str| {
                req.headers()
                    .iter()
                    .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
                    .map(|h| h.value.as_str().to_string())
            };
            let (range, if_range) = (h("Range"), h("If-Range"));
            tx.send((range.clone(), if_range.clone())).unwrap();
            let etag_h = tiny_http::Header::from_bytes("ETag", etag).unwrap();
            let start = range
                .as_deref()
                .and_then(|r| r.strip_prefix("bytes="))
                .and_then(|r| r.strip_suffix('-'))
                .and_then(|r| r.parse::<usize>().ok());
            let resp = match start {
                Some(s) if if_range.as_deref() == Some(etag) => {
                    let len = body.len();
                    tiny_http::Response::from_data(body[s..].to_vec())
                        .with_status_code(206)
                        .with_header(
                            tiny_http::Header::from_bytes("Content-Range", format!("bytes {s}-{}/{len}", len - 1))
                                .unwrap(),
                        )
                        .with_header(etag_h)
                }
                _ => tiny_http::Response::from_data(body.clone()).with_header(etag_h),
            };
            let _ = req.respond(resp);
        }
    });
    (url, rx)
}

fn put_part(root: &std::path::Path, system: &str, name: &str, prefix: &[u8], validator: &str, size: u64) {
    let dir = root.join(system);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{name}.part")), prefix).unwrap();
    std::fs::write(
        dir.join(format!("{name}.part.json")),
        format!(r#"{{"size":{size},"validator":{validator:?}}}"#),
    )
    .unwrap();
}

fn download_from(
    base: &str,
    r: &Rom,
    root: &std::path::Path,
) -> (romhop_core::Result<std::path::PathBuf>, Vec<(u64, Option<u64>)>) {
    let mut seen = Vec::new();
    let res = download_with(base, r, root, None, None, &mut |d, t| seen.push((d, t)));
    (res, seen)
}

fn download_with(
    base: &str,
    r: &Rom,
    root: &std::path::Path,
    cancel: Option<&CancelToken>,
    pause: Option<&CancelToken>,
    on_progress: &mut dyn FnMut(u64, Option<u64>),
) -> romhop_core::Result<std::path::PathBuf> {
    let mut cache = MappingCache::load(&root.join("c.json")).unwrap();
    let client = RommClient::new(base, "tok");
    let ov = Overrides::new();
    download_rom(
        r,
        &client,
        DownloadOptions {
            roms_root: root,
            cache: &mut cache,
            overrides: &ov,
            is_multi_file: None,
            on_progress: Some(on_progress),
            on_received: None,
            cancel,
            pause,
            rate_limit_kbps: romhop_core::download::fixed_limit(0),
        },
    )
}

#[test]
fn part_with_matching_validator_resumes_with_206() {
    let dir = tempfile::tempdir().unwrap();
    let body: Vec<u8> = (0..100).collect();
    let (base, rx) = serve_ranged(body.clone(), "\"e1\"", 1);
    put_part(dir.path(), "gba", "Big.gba", &body[..40], "\"e1\"", 100);
    let r = rom(5, "gba", "Big.gba", "Big", false);
    let (res, seen) = download_from(&base, &r, dir.path());
    let path = res.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), body);
    assert_eq!(rx.recv().unwrap(), (Some("bytes=40-".into()), Some("\"e1\"".into())));
    assert!(seen.first().unwrap().0 > 40, "progress counts the prefix");
    assert_eq!(seen.last(), Some(&(100, Some(100))));
    assert!(no_part_files(dir.path()));
    assert!(
        !dir.path().join("gba/Big.gba.part.json").exists(),
        "sidecar removed after success"
    );
}

#[test]
fn stale_validator_or_missing_range_support_restarts_from_zero() {
    let body: Vec<u8> = (0..100).collect();
    // Stale validator: the server answers a plain 200 with the whole file; the old prefix must not be kept.
    let dir = tempfile::tempdir().unwrap();
    let (base, rx) = serve_ranged(body.clone(), "\"e2\"", 1);
    put_part(dir.path(), "gba", "Big.gba", &[9u8; 40], "\"e1\"", 100);
    let (res, seen) = download_from(&base, &rom(5, "gba", "Big.gba", "Big", false), dir.path());
    assert_eq!(std::fs::read(res.unwrap()).unwrap(), body);
    assert_eq!(
        rx.recv().unwrap().1.as_deref(),
        Some("\"e1\""),
        "stale validator was offered"
    );
    assert_eq!(seen.last(), Some(&(100, Some(100))));

    // Sidecar without validator or a part without sidecar: no Range at all.
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("gba")).unwrap();
    std::fs::write(dir.path().join("gba/Big.gba.part"), [9u8; 40]).unwrap();
    let (base, rx) = serve_ranged(body.clone(), "\"e1\"", 1);
    let (res, _) = download_from(&base, &rom(5, "gba", "Big.gba", "Big", false), dir.path());
    assert_eq!(std::fs::read(res.unwrap()).unwrap(), body);
    assert_eq!(rx.recv().unwrap().0, None);
}

#[test]
fn bundles_never_resume() {
    let dir = tempfile::tempdir().unwrap();
    let payload = zip_bytes(&[("FF7 (Disc 1).cue", "CUE1")]);
    let (base, rx) = serve_ranged(payload, "\"e1\"", 1);
    put_part(dir.path(), "psx", "FF7.cue", b"PKjunk", "\"e1\"", 99);
    let (res, _) = download_from(&base, &rom(9, "psx", "FF7.cue", "FF7", true), dir.path());
    res.unwrap();
    assert_eq!(rx.recv().unwrap(), (None, None));
    assert!(dir.path().join("psx/FF7.m3u").exists());
}

#[test]
fn dropped_connection_keeps_part_then_next_attempt_resumes() {
    use std::io::Write as _;
    let dir = tempfile::tempdir().unwrap();
    let body: Vec<u8> = (0..100).collect();
    // Raw server: promise 100 bytes, send 40, hang up.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let prefix = body[..40].to_vec();
    std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut req = [0u8; 2048];
        let _ = std::io::Read::read(&mut s, &mut req);
        s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nETag: \"e1\"\r\nConnection: close\r\n\r\n")
            .unwrap();
        s.write_all(&prefix).unwrap();
    });
    let r = rom(5, "gba", "Big.gba", "Big", false);
    let (res, _) = download_from(&base, &r, dir.path());
    assert!(matches!(res, Err(Error::Network(_))), "got {res:?}");
    assert_eq!(std::fs::read(dir.path().join("gba/Big.gba.part")).unwrap(), &body[..40]);
    assert!(dir.path().join("gba/Big.gba.part.json").exists());

    let (base, rx) = serve_ranged(body.clone(), "\"e1\"", 1);
    let (res, _) = download_from(&base, &r, dir.path());
    assert_eq!(std::fs::read(res.unwrap()).unwrap(), body);
    assert_eq!(rx.recv().unwrap().0.as_deref(), Some("bytes=40-"));
}

#[test]
fn resume_answered_at_wrong_offset_discards_part_and_next_attempt_restarts() {
    let dir = tempfile::tempdir().unwrap();
    let body: Vec<u8> = (0..100).collect();
    // Server claims a 206 starting at byte 0 although byte 40 was asked for.
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    let b = body.clone();
    std::thread::spawn(move || {
        let req = server.recv().unwrap();
        let resp = tiny_http::Response::from_data(b.clone())
            .with_status_code(206)
            .with_header(tiny_http::Header::from_bytes("Content-Range", "bytes 0-99/100").unwrap())
            .with_header(tiny_http::Header::from_bytes("ETag", "\"e1\"").unwrap());
        let _ = req.respond(resp);
    });
    put_part(dir.path(), "gba", "Big.gba", &body[..40], "\"e1\"", 100);
    let r = rom(5, "gba", "Big.gba", "Big", false);
    let (res, _) = download_from(&base, &r, dir.path());
    assert!(res.is_err(), "wrong-offset 206 must fail");
    assert!(no_part_files(dir.path()), "stale .part must go");
    assert!(!dir.path().join("gba/Big.gba.part.json").exists(), "sidecar must go");

    let (base, rx) = serve_ranged(body.clone(), "\"e1\"", 1);
    let (res, _) = download_from(&base, &r, dir.path());
    assert_eq!(std::fs::read(res.unwrap()).unwrap(), body);
    assert_eq!(rx.recv().unwrap().0, None, "retry starts from zero");
}

#[test]
fn unsafe_server_names_fail_before_touching_disk() {
    for (slug, fs_name) in [
        ("..", "a.md"),
        ("../../evil", "a.md"),
        ("genesis", ".."),
        ("genesis", "x/.."),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("roms");
        std::fs::create_dir(&root).unwrap();
        let mut cache = MappingCache::load(&dir.path().join("c.json")).unwrap();
        let r = rom(7, slug, fs_name, "a", false);
        let err = run(&r, b"DATA".to_vec(), &root, &mut cache, None, None).unwrap_err();
        assert!(matches!(err, Error::UnsafeName(_)), "{slug:?}/{fs_name:?} -> {err:?}");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0, "{slug:?}/{fs_name:?}");
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            1,
            "{slug:?}/{fs_name:?}"
        );
    }
}

#[test]
fn corrupt_bundle_leaves_no_partial_game() {
    let dir = tempfile::tempdir().unwrap();
    let mut cache = MappingCache::load(&dir.path().join("c.json")).unwrap();
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, content) in [("FF7 (Disc 1).cue", "CUE1"), ("FF7 (Disc 2).cue", "CUE2")] {
        w.start_file(name, stored).unwrap();
        w.write_all(content.as_bytes()).unwrap();
    }
    let mut payload = w.finish().unwrap().into_inner();
    let at = payload.windows(4).position(|b| b == b"CUE2").unwrap();
    payload[at] = b'X'; // CRC mismatch in the second entry, after the first was extracted
    let r = rom(9, "psx", "FF7.cue", "FF7", false);
    let err = run(&r, payload, dir.path(), &mut cache, None, None).unwrap_err();
    assert!(err.to_string().contains("invalid zip bundle"), "{err}");
    assert_eq!(std::fs::read_dir(dir.path().join("psx")).unwrap().count(), 0);
}

#[test]
fn http_status_line_has_the_reason_phrase() {
    assert_eq!(Error::http_status_line(500), "500 Internal Server Error");
}

// ---- pause, keep rule, discard ----

/// Answers a resume request with `status` and expects both partial files untouched.
fn assert_resume_answer_keeps_the_part(status: u16) {
    let dir = tempfile::tempdir().unwrap();
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    std::thread::spawn(move || {
        let _ = server.recv().unwrap().respond(tiny_http::Response::empty(status));
    });
    put_part(dir.path(), "gba", "Big.gba", &[1u8; 40], "\"e1\"", 100);
    let (res, _) = download_from(&base, &rom(5, "gba", "Big.gba", "Big", false), dir.path());
    assert!(
        matches!(res, Err(Error::Http { status: s, .. }) if s == status),
        "got {res:?}"
    );
    assert_eq!(std::fs::read(dir.path().join("gba/Big.gba.part")).unwrap(), [1u8; 40]);
    assert!(dir.path().join("gba/Big.gba.part.json").exists());
}

#[test]
fn server_error_on_resume_keeps_the_part() {
    assert_resume_answer_keeps_the_part(502);
}

#[test]
fn rejected_token_on_resume_keeps_the_part() {
    assert_resume_answer_keeps_the_part(401);
}

#[test]
fn pause_keeps_part_and_next_attempt_resumes() {
    let dir = tempfile::tempdir().unwrap();
    let body = vec![7u8; 300_000];
    let (base, rx) = serve_ranged(body.clone(), "\"e1\"", 2);
    let r = rom(5, "gba", "Big.gba", "Big", false);
    let pause = CancelToken::new();
    let res = download_with(&base, &r, dir.path(), None, Some(&pause), &mut |_, _| pause.cancel());
    assert!(matches!(res, Err(Error::Paused)), "got {res:?}");
    let kept = std::fs::metadata(dir.path().join("gba/Big.gba.part")).unwrap().len();
    assert!(kept > 0 && kept < 300_000, "kept {kept}");
    assert!(dir.path().join("gba/Big.gba.part.json").exists());
    assert_eq!(rx.recv().unwrap().0, None);

    let (res, _) = download_from(&base, &r, dir.path());
    assert_eq!(std::fs::read(res.unwrap()).unwrap(), body);
    assert_eq!(rx.recv().unwrap().0, Some(format!("bytes={kept}-")));
}

#[test]
fn pause_after_the_last_byte_finishes_the_game() {
    let dir = tempfile::tempdir().unwrap();
    let body: Vec<u8> = (0..100).collect();
    let (base, _rx) = serve_ranged(body.clone(), "\"e1\"", 1);
    let r = rom(5, "gba", "Big.gba", "Big", false);
    let pause = CancelToken::new();
    let res = download_with(&base, &r, dir.path(), None, Some(&pause), &mut |done, total| {
        if Some(done) == total {
            pause.cancel();
        }
    });
    assert_eq!(std::fs::read(res.unwrap()).unwrap(), body);
    assert!(pause.is_cancelled());
}

#[test]
fn pause_of_a_bundle_leaves_nothing_behind() {
    let dir = tempfile::tempdir().unwrap();
    let (base, _rx) = serve_ranged(vec![b'P'; 300_000], "\"e1\"", 1);
    let r = rom(9, "psx", "FF7.cue", "FF7", true);
    let pause = CancelToken::new();
    let res = download_with(&base, &r, dir.path(), None, Some(&pause), &mut |_, _| pause.cancel());
    assert!(matches!(res, Err(Error::Paused)), "got {res:?}");
    assert_eq!(std::fs::read_dir(dir.path().join("psx")).unwrap().count(), 0);
}

#[test]
fn cancel_still_deletes_the_part() {
    let dir = tempfile::tempdir().unwrap();
    let (base, _rx) = serve_ranged(vec![7u8; 300_000], "\"e1\"", 1);
    let r = rom(5, "gba", "Big.gba", "Big", false);
    let (cancel, pause) = (CancelToken::new(), CancelToken::new());
    // Both set: cancel wins.
    let res = download_with(&base, &r, dir.path(), Some(&cancel), Some(&pause), &mut |_, _| {
        pause.cancel();
        cancel.cancel();
    });
    assert!(matches!(res, Err(Error::Cancelled)), "got {res:?}");
    assert_eq!(std::fs::read_dir(dir.path().join("gba")).unwrap().count(), 0);
}

#[test]
fn discard_partial_removes_both_files_and_refuses_unsafe_names() {
    let dir = tempfile::tempdir().unwrap();
    let settings = Settings {
        roms_root: dir.path().join("roms"),
        ..default_settings()
    };
    put_part(&settings.roms_root, "gba", "Big.gba", b"abc", "\"e1\"", 100);
    std::fs::write(settings.roms_root.join("gba/Big.gba.part.json.tmp"), "").unwrap();
    let r = rom(5, "gba", "Big.gba", "Big", false);
    discard_partial(&r, &settings).unwrap();
    assert_eq!(std::fs::read_dir(settings.roms_root.join("gba")).unwrap().count(), 0);
    discard_partial(&r, &settings).unwrap(); // nothing left is fine

    // `..` as platform would reach outside the ROMs folder.
    std::fs::write(dir.path().join("Big.gba.part"), "mine").unwrap();
    for (slug, fs_name) in [("..", "Big.gba"), ("gba", "..")] {
        let err = discard_partial(&rom(5, slug, fs_name, "Big", false), &settings).unwrap_err();
        assert!(matches!(err, Error::UnsafeName(_)), "{slug:?}/{fs_name:?} -> {err:?}");
    }
    assert!(dir.path().join("Big.gba.part").exists());
}

#[test]
fn resume_leaves_its_sidecar_alone() {
    let dir = tempfile::tempdir().unwrap();
    let body: Vec<u8> = (0..100).collect();
    let (base, _rx) = serve_ranged(body.clone(), "\"e1\"", 1);
    put_part(dir.path(), "gba", "Big.gba", &body[..40], "\"e1\"", 100);
    let meta = dir.path().join("gba/Big.gba.part.json");
    // Spaced differently from what a rewrite would produce.
    let written = r#"{ "size": 100, "validator": "\"e1\"" }"#;
    std::fs::write(&meta, written).unwrap();
    let pause = CancelToken::new();
    pause.cancel();
    let r = rom(5, "gba", "Big.gba", "Big", false);
    let res = download_with(&base, &r, dir.path(), None, Some(&pause), &mut |_, _| {});
    assert!(matches!(res, Err(Error::Paused)), "got {res:?}");
    assert_eq!(std::fs::read_to_string(&meta).unwrap(), written);
}

#[test]
fn a_new_sidecar_replaces_the_old_one_without_truncating_it() {
    let dir = tempfile::tempdir().unwrap();
    let body: Vec<u8> = (0..100).collect();
    let (base, _rx) = serve_ranged(body, "\"e2\"", 1);
    put_part(dir.path(), "gba", "Big.gba", &[9u8; 40], "\"e1\"", 100);
    // A second name for the old sidecar: it keeps the old bytes unless the file is rewritten in place.
    let old = dir.path().join("old.json");
    std::fs::hard_link(dir.path().join("gba/Big.gba.part.json"), &old).unwrap();
    let before = std::fs::read(&old).unwrap();
    let (res, _) = download_from(&base, &rom(5, "gba", "Big.gba", "Big", false), dir.path());
    res.unwrap();
    assert_eq!(std::fs::read(&old).unwrap(), before);
}

#[test]
fn discard_partial_without_a_roms_folder_touches_nothing() {
    // With no ROMs folder the path would start at the current directory, so the files have to be there.
    let here = tempfile::tempdir_in(".").unwrap();
    let system = here.path().file_name().unwrap().to_str().unwrap();
    put_part(std::path::Path::new("."), system, "Big.gba", b"abc", "\"e1\"", 100);
    let settings = Settings {
        roms_root: std::path::PathBuf::new(),
        ..default_settings()
    };
    discard_partial(&rom(5, system, "Big.gba", "Big", false), &settings).unwrap();
    assert!(here.path().join("Big.gba.part").exists());
    assert!(here.path().join("Big.gba.part.json").exists());
}

#[test]
fn finished_download_removes_a_leftover_sidecar_temp_file() {
    let dir = tempfile::tempdir().unwrap();
    let body: Vec<u8> = (0..100).collect();
    let (base, _rx) = serve_ranged(body.clone(), "\"e1\"", 1);
    put_part(dir.path(), "gba", "Big.gba", &body[..40], "\"e1\"", 100);
    // Left by a kill between writing and renaming the sidecar; a resume never writes it again.
    let tmp = dir.path().join("gba/Big.gba.part.json.tmp");
    std::fs::write(&tmp, "").unwrap();
    let (res, _) = download_from(&base, &rom(5, "gba", "Big.gba", "Big", false), dir.path());
    res.unwrap();
    assert!(!tmp.exists());
}
