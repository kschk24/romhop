//! Cover fetching with realistic RomM list JSON: RomM's `url_cover` is often an absolute third-party
//! (IGDB) url, while `path_cover_small` is its own cached copy under `/assets`.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use romhop_ui_model::real::{MemoryTokens, RealPaths, services_with};

/// Third-party image host: serves /img.jpg, records whether a bearer token reached it.
fn image_host(saw_auth: Arc<AtomicBool>) -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    thread::spawn(move || {
        for req in server.incoming_requests() {
            if req.headers().iter().any(|h| h.field.equiv("Authorization")) {
                saw_auth.store(true, Ordering::SeqCst);
            }
            let _ = req.respond(tiny_http::Response::from_data(b"EXTERNAL".to_vec()));
        }
    });
    base
}

/// RomM: list with an absolute `url_cover` (rom 1) and a local `path_cover_small` (rom 2).
fn romm(ext: &str) -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    let ext = ext.to_string();
    thread::spawn(move || {
        for req in server.incoming_requests() {
            let url = req.url().to_string();
            if url.starts_with("/api/roms") {
                let item = |id: i64, small: &str| {
                    format!(
                        r#"{{"id":{id},"name":"G{id}","platform_slug":"gb","fs_name":"G{id}.gb","fs_name_no_ext":"G{id}","files":[],"url_cover":"{ext}/img.jpg","path_cover_small":{small}}}"#
                    )
                };
                let body = format!(
                    r#"{{"items":[{},{}],"total":2}}"#,
                    item(1, "null"),
                    item(2, r#""/assets/romm/resources/roms/1/2/cover/small.png?ts=1""#)
                );
                let _ = req.respond(tiny_http::Response::from_string(body));
            } else if url.starts_with("/assets/romm/resources/roms/1/2/cover/small.png") {
                let _ = req.respond(tiny_http::Response::from_data(b"LOCAL".to_vec()));
            } else {
                let _ = req.respond(tiny_http::Response::empty(404));
            }
        }
    });
    base
}

#[test]
fn covers_load_from_absolute_url_cover_and_local_path() {
    let saw_auth = Arc::new(AtomicBool::new(false));
    let ext = image_host(saw_auth.clone());
    let base = romm(&ext);
    let dir = tempfile::tempdir().unwrap();
    let paths = RealPaths {
        settings_path: dir.path().join("config/settings.ini"),
        mapping_cache_path: dir.path().join("data/mapping_cache.json"),
        platform_names_path: dir.path().join("data/platform_names.json"),
        cache_dir: dir.path().join("cache"),
        log_dir: Default::default(),
    };
    let svc = services_with(paths, Arc::new(MemoryTokens::new(Some("good"))));
    let mut s = svc.settings.load();
    s.romm_url = base;
    s.roms_root = dir.path().join("roms");
    std::fs::create_dir_all(&s.roms_root).unwrap();
    svc.settings.save(&s).unwrap();

    let roms = svc.library.list_roms().unwrap();
    // No local copy: the absolute url is fetched as is.
    let bytes = svc.library.cover_bytes(&roms[0]).unwrap().unwrap();
    assert_eq!(bytes, b"EXTERNAL");
    // RomM's own copy is preferred over the external url.
    let bytes = svc.library.cover_bytes(&roms[1]).unwrap().unwrap();
    assert_eq!(bytes, b"LOCAL");
    assert!(
        !saw_auth.load(Ordering::SeqCst),
        "RomM token leaked to the third-party host"
    );
}
