//! `RealUpdate` maps the core updater to banner events. The updater itself is tested in romhop-core.
#![cfg(target_os = "linux")]
use std::sync::Arc;

use romhop_core::update::Updater;
use romhop_ui_model::AppEvent;
use romhop_ui_model::events::UpdateEvent;
use romhop_ui_model::real::update_service;

const ASSET: &str = "romhop-installer-0.3.0-x86_64.AppImage";

#[test]
fn check_and_install_report_banner_events() {
    let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").unwrap());
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    let release = serde_json::json!({
        "tag_name": "v0.3.0", "prerelease": false, "html_url": "https://example.invalid/notes",
        "assets": [
            {"name": ASSET, "browser_download_url": format!("{base}/asset")},
            {"name": "SHA256SUMS", "browser_download_url": format!("{base}/sums")},
        ],
    })
    .to_string();
    // sha256("abc")
    let sums = format!("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  {ASSET}\n");
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let body = match req.url() {
                "/releases/latest" => release.clone(),
                "/asset" => "abc".into(),
                _ => sums.clone(),
            };
            let _ = req.respond(tiny_http::Response::from_string(body));
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let install = dir.path().to_path_buf();
    let service = update_service(Updater::new(
        &base,
        "0.2.0",
        install.clone(),
        install.join("romhop"),
        dir.path().join("cache"),
    ));

    let info = service.check(false).unwrap().unwrap();
    assert_eq!(
        (info.version.as_str(), info.prerelease, info.notes_url.as_str()),
        ("0.3.0", false, "https://example.invalid/notes")
    );
    let (events, rx) = romhop_ui_model::channel();
    service.install(&info, &events).unwrap();
    let got: Vec<_> = rx
        .drain()
        .into_iter()
        .map(|e| match e {
            AppEvent::Update(ev) => ev,
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    assert_eq!(
        got,
        [UpdateEvent::Downloading { percent: 100 }, UpdateEvent::ReadyToRestart]
    );
}
