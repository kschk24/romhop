//! Every network wait is bounded. Timeouts are shortened through `set_timeouts`.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use romhop_core::Rom;
use romhop_core::download::{DownloadOptions, download_rom, fixed_limit};
use romhop_core::error::Error;
use romhop_core::mapping_cache::MappingCache;
use romhop_core::romm_client::RommClient;
use romhop_core::romm_upload::UploadRomOptions;

/// How long a stalling server keeps the connection open: far beyond the client limit under test.
const STALL: Duration = Duration::from_secs(3);
const LIMIT: Duration = Duration::from_millis(300);

/// Raw HTTP server: reads each request, then lets `answer(path, socket)` write whatever it wants.
fn raw(answer: impl Fn(&str, &mut TcpStream) + Send + Sync + 'static) -> (RommClient, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = log.clone();
    let answer = Arc::new(answer);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let (answer, seen) = (answer.clone(), seen.clone());
            std::thread::spawn(move || {
                let mut r = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                r.read_line(&mut first).unwrap();
                let mut len = 0;
                loop {
                    let mut line = String::new();
                    r.read_line(&mut line).unwrap();
                    if line.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap();
                    }
                }
                r.read_exact(&mut vec![0; len]).unwrap();
                let path = first.split(' ').nth(1).unwrap_or_default().to_string();
                seen.lock().unwrap().push(path.clone());
                answer(&path, &mut stream);
            });
        }
    });
    let mut client = RommClient::new(&url, "tok");
    client.set_timeouts(LIMIT, Duration::from_secs(1));
    (client, log)
}

fn reply(s: &mut TcpStream, body: &str) {
    let _ = write!(
        s,
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

fn rom() -> Rom {
    Rom {
        id: 1,
        name: "g".into(),
        platform_slug: "gb".into(),
        fs_name: "g.gb".into(),
        fs_name_no_ext: "g".into(),
        ..Default::default()
    }
}

fn download(client: &RommClient, dir: &std::path::Path) -> romhop_core::error::Result<std::path::PathBuf> {
    let mut cache = MappingCache::load(&dir.join("cache.json")).unwrap();
    download_rom(
        &rom(),
        client,
        DownloadOptions {
            roms_root: dir,
            cache: &mut cache,
            overrides: &Default::default(),
            is_multi_file: Some(false),
            on_progress: None,
            on_received: None,
            cancel: None,
            pause: None,
            rate_limit_kbps: fixed_limit(0),
        },
    )
}

#[test]
fn stalled_download_fails_and_keeps_resume_files() {
    let (client, _) = raw(|_, s| {
        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: 100\r\nETag: \"a\"\r\n\r\nhalf");
        std::thread::sleep(STALL);
    });
    let dir = tempfile::tempdir().unwrap();
    let started = Instant::now();
    let err = download(&client, dir.path()).unwrap_err();

    assert!(started.elapsed() < STALL, "not bounded: {:?}", started.elapsed());
    assert!(matches!(err, Error::Network(_)), "{err:?}");
    assert_eq!(std::fs::read(dir.path().join("gb/g.gb.part")).unwrap(), b"half");
    assert!(dir.path().join("gb/g.gb.part.json").exists());
}

#[test]
fn slow_download_that_keeps_sending_completes() {
    let (client, _) = raw(|_, s| {
        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\n");
        // 800 ms in total, never silent for longer than 100 ms.
        for _ in 0..8 {
            std::thread::sleep(Duration::from_millis(100));
            let _ = s.write_all(b"x");
            let _ = s.flush();
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let path = download(&client, dir.path()).unwrap();
    assert_eq!(std::fs::read(path).unwrap(), b"xxxxxxxx");
}

/// `/complete` answers after `delay`; returns the upload outcome and the requested paths.
fn upload(delay: Duration) -> (romhop_core::error::Result<()>, Vec<String>) {
    let (client, log) = raw(move |path, s| {
        if path.ends_with("/complete") {
            std::thread::sleep(delay);
        }
        reply(s, r#"{"upload_id":"u1"}"#);
    });
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("g.bin");
    std::fs::write(&file, b"abc").unwrap();
    let out = client.upload_rom(1, &file, "g.bin", &mut UploadRomOptions::default());
    let paths = log.lock().unwrap().clone();
    (out, paths)
}

#[test]
fn complete_has_its_own_longer_limit() {
    let (out, _) = upload(Duration::from_millis(600)); // over LIMIT, under the /complete budget
    out.unwrap();
}

#[test]
fn complete_without_an_answer_is_unconfirmed_and_not_cancelled() {
    let (out, paths) = upload(STALL);
    assert!(matches!(&out, Err(Error::Unconfirmed(n)) if n == "g.bin"), "{out:?}");
    assert!(!paths.iter().any(|p| p.ends_with("/cancel")), "{paths:?}");
}
