use romhop_core::romm_client::RommClient;
use romhop_core::upload_session::UploadSession;

#[test]
fn session_roundtrip_and_recover_cancels_orphans() {
    let dir = tempfile::tempdir().unwrap();
    let s = UploadSession::new(&dir.path().join("upload_session.json"));
    s.set_in_progress().unwrap();
    s.add_upload("a", 1, "x.gb").unwrap();
    s.add_upload("b", 1, "y.gb").unwrap();
    s.remove_upload("a").unwrap();
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&s.path).unwrap()).unwrap();
    assert_eq!(v["in_progress"], true);
    assert_eq!(v["active_uploads"].as_array().unwrap().len(), 1);
    // Unreachable server: cancel fails, so nothing is counted, but the file is still cleared.
    let client = RommClient::new("http://127.0.0.1:1", "t");
    let info = s.recover(&client).unwrap();
    assert!(info.was_dirty);
    assert_eq!(info.reaped, 0);
    assert!(!s.path.exists());
    let again = s.recover(&client).unwrap();
    assert!((!again.was_dirty) && again.reaped == 0);
}

#[test]
fn recover_counts_only_confirmed_cancels() {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let status = if req.url() == "/api/roms/upload/bad/cancel" {
                404
            } else {
                200
            };
            let _ = req.respond(tiny_http::Response::empty(status));
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let s = UploadSession::new(&dir.path().join("upload_session.json"));
    s.add_upload("bad", 1, "x.gb").unwrap();
    s.add_upload("good", 1, "y.gb").unwrap();
    let info = s
        .recover(&RommClient::new(&format!("http://127.0.0.1:{port}"), "t"))
        .unwrap();
    assert!(info.was_dirty);
    assert_eq!(info.reaped, 1);
    assert!(!s.path.exists());
}

#[test]
fn save_escapes_non_ascii_like_python_json_dumps() {
    let dir = tempfile::tempdir().unwrap();
    let s = UploadSession::new(&dir.path().join("upload_session.json"));
    s.add_upload("a", 1, "Pokémon 🎮.gb").unwrap();
    let text = std::fs::read_to_string(&s.path).unwrap();
    assert!(text.is_ascii());
    assert!(text.contains(r#""file_name": "Pok\u00e9mon \ud83c\udfae.gb""#));
    assert!(!text.contains('\n'), "compact, one line like json.dumps");
    assert!(text.contains(r#""in_progress": true"#));
    // Still loadable: a second add keeps the escaped entry.
    s.add_upload("b", 1, "y.gb").unwrap();
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&s.path).unwrap()).unwrap();
    assert_eq!(v["active_uploads"][0]["file_name"], "Pokémon 🎮.gb");
}
