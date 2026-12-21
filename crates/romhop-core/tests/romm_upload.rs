#![allow(clippy::drop_non_drop)] // drop(opts) ends the callback borrows before asserting
use std::sync::{Arc, Mutex};

use romhop_core::cancel::CancelToken;
use romhop_core::error::Error;
use romhop_core::romm_client::RommClient;
use romhop_core::romm_upload::UploadRomOptions;

#[derive(Clone, Debug)]
struct Seen {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Seen {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

fn fake(
    respond: impl Fn(&Seen) -> (u16, String) + Send + 'static,
) -> (RommClient, Arc<Mutex<Vec<Seen>>>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for mut req in server.incoming_requests() {
            let mut body = Vec::new();
            req.as_reader().read_to_end(&mut body).unwrap();
            let rec = Seen {
                method: req.method().to_string(),
                path: req.url().to_string(),
                headers: req
                    .headers()
                    .iter()
                    .map(|h| (h.field.to_string(), h.value.to_string()))
                    .collect(),
                body,
            };
            let (status, body) = respond(&rec);
            log.lock().unwrap().push(rec);
            let _ = req.respond(tiny_http::Response::from_string(body).with_status_code(status));
        }
    });
    (
        RommClient::new(&format!("http://127.0.0.1:{port}"), "tok"),
        seen,
    )
}

fn ok_upload(rec: &Seen) -> (u16, String) {
    if rec.path == "/api/roms/upload/start" {
        (200, r#"{"upload_id":"u1"}"#.into())
    } else {
        (201, String::new())
    }
}

fn rom_file(bytes: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("g.bin");
    std::fs::write(&p, bytes).unwrap();
    (dir, p)
}

#[test]
fn create_platform_reuses_or_creates_and_maps_scopes() {
    let (c, seen) = fake(|r| match (r.method.as_str(), r.path.as_str()) {
        ("GET", _) => (
            200,
            r#"[{"id":1,"fs_slug":"snes","slug":"snes"},{"id":2,"fs_slug":"x","slug":"gba"}]"#
                .into(),
        ),
        _ => (200, r#"{"id":9,"fs_slug":"nes"}"#.into()),
    });
    assert_eq!(c.create_platform("snes").unwrap()["id"], 1);
    assert_eq!(c.create_platform("gba").unwrap()["id"], 2);
    assert!(seen.lock().unwrap().iter().all(|s| s.method == "GET"));
    assert_eq!(c.create_platform("nes").unwrap()["id"], 9);
    let last = seen.lock().unwrap().last().unwrap().clone();
    assert_eq!(
        (last.method.as_str(), last.path.as_str()),
        ("POST", "/api/platforms")
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&last.body).unwrap(),
        serde_json::json!({"fs_slug": "nes"})
    );

    let (c, _) = fake(|_| (403, "{}".into()));
    assert!(
        matches!(c.create_platform("nes"), Err(Error::InsufficientScope { scope }) if scope == "platforms.read")
    );
    let (c, _) = fake(|r| {
        if r.method == "GET" {
            (200, "[]".into())
        } else {
            (403, "{}".into())
        }
    });
    assert!(
        matches!(c.create_platform("nes"), Err(Error::InsufficientScope { scope }) if scope == "platforms.write")
    );
}

#[test]
fn upload_rom_chunks_headers_progress_and_session_hooks() {
    let (c, seen) = fake(ok_upload);
    let (_d, p) = rom_file(b"abcdefghij");
    let (mut progress, mut started, mut ended) = (Vec::new(), Vec::new(), Vec::new());
    let mut pf = |n: u64| progress.push(n);
    let mut st = |id: &str| started.push(id.to_string());
    let mut en = |id: &str| ended.push(id.to_string());
    let mut opts = UploadRomOptions {
        chunk_size: 4,
        progress: Some(&mut pf),
        on_session_start: Some(&mut st),
        on_session_end: Some(&mut en),
        ..Default::default()
    };
    c.upload_rom(7, &p, "g.bin", &mut opts).unwrap();
    drop(opts);
    assert_eq!(
        (progress, started, ended),
        (
            vec![4, 4, 2],
            vec!["u1".to_string()],
            vec!["u1".to_string()]
        )
    );

    let seen = seen.lock().unwrap();
    let start = &seen[0];
    assert_eq!(start.header("x-upload-platform"), Some("7"));
    assert_eq!(start.header("x-upload-filename"), Some("g.bin"));
    assert_eq!(start.header("x-upload-total-size"), Some("10"));
    assert_eq!(start.header("x-upload-total-chunks"), Some("3"));
    assert_eq!(start.header("authorization"), Some("Bearer tok"));
    let puts: Vec<_> = seen.iter().filter(|s| s.method == "PUT").collect();
    assert_eq!(puts.len(), 3);
    assert_eq!(puts[2].header("x-chunk-index"), Some("2"));
    assert_eq!(puts[0].path, "/api/roms/upload/u1");
    let joined: Vec<u8> = puts.iter().flat_map(|s| s.body.clone()).collect();
    assert_eq!(joined, b"abcdefghij");
    assert_eq!(seen.last().unwrap().path, "/api/roms/upload/u1/complete");
}

#[test]
fn upload_rom_empty_file_sends_one_chunk() {
    let (c, seen) = fake(ok_upload);
    let (_d, p) = rom_file(b"");
    c.upload_rom(1, &p, "g.bin", &mut UploadRomOptions::default())
        .unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(seen[0].header("x-upload-total-chunks"), Some("1"));
    assert_eq!(seen.iter().filter(|s| s.method == "PUT").count(), 1);
}

#[test]
fn upload_rom_start_errors() {
    let (_d, p) = rom_file(b"abc");
    let (c, _) = fake(|_| (400, r#"{"detail":"File g.bin already exists"}"#.into()));
    assert!(
        matches!(c.upload_rom(1, &p, "g.bin", &mut UploadRomOptions::default()), Err(Error::AlreadyExists(n)) if n == "g.bin")
    );
    let (c, _) = fake(|_| (400, r#"{"detail":"bad"}"#.into()));
    assert!(matches!(
        c.upload_rom(1, &p, "g.bin", &mut UploadRomOptions::default()),
        Err(Error::Http { status: 400, .. })
    ));
    let (c, _) = fake(|_| (403, "{}".into()));
    assert!(
        matches!(c.upload_rom(1, &p, "g.bin", &mut UploadRomOptions::default()),
        Err(Error::InsufficientScope { scope }) if scope == "roms.write")
    );
}

#[test]
fn upload_rom_failure_cancels_session_and_ends_it() {
    let (c, seen) = fake(|r| {
        if r.method == "PUT" {
            (500, "boom".into())
        } else {
            ok_upload(r)
        }
    });
    let (_d, p) = rom_file(b"abc");
    let mut ended = Vec::new();
    let mut en = |id: &str| ended.push(id.to_string());
    let mut opts = UploadRomOptions {
        on_session_end: Some(&mut en),
        ..Default::default()
    };
    assert!(matches!(
        c.upload_rom(1, &p, "g.bin", &mut opts),
        Err(Error::Http { status: 500, .. })
    ));
    drop(opts);
    assert_eq!(ended, vec!["u1".to_string()]);
    assert_eq!(
        seen.lock().unwrap().last().unwrap().path,
        "/api/roms/upload/u1/cancel"
    );
}

#[test]
fn upload_rom_cancel_between_chunks() {
    let (c, seen) = fake(ok_upload);
    let (_d, p) = rom_file(b"abcdefgh");
    let token = CancelToken::new();
    let t2 = token.clone();
    let mut ended = Vec::new();
    let mut en = |id: &str| ended.push(id.to_string());
    let mut pf = move |_n: u64| t2.cancel();
    let mut opts = UploadRomOptions {
        chunk_size: 4,
        cancel: Some(&token),
        progress: Some(&mut pf),
        on_session_end: Some(&mut en),
        ..Default::default()
    };
    assert!(matches!(
        c.upload_rom(1, &p, "g.bin", &mut opts),
        Err(Error::Cancelled)
    ));
    drop(opts);
    assert_eq!(ended, vec!["u1".to_string()]);
    let seen = seen.lock().unwrap();
    assert_eq!(seen.iter().filter(|s| s.method == "PUT").count(), 1);
    assert_eq!(seen.last().unwrap().path, "/api/roms/upload/u1/cancel");
}

#[test]
fn cancel_upload_returns_failure() {
    let (c, _) = fake(|_| (404, String::new()));
    assert!(c.cancel_upload("nope").is_err());
    assert!(
        RommClient::new("http://127.0.0.1:1", "t")
            .cancel_upload("x")
            .is_err()
    );
    let (ok, _) = fake(|_| (200, String::new()));
    assert!(ok.cancel_upload("fine").is_ok());
}
