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
    // Unreachable server: cancel is best effort, still counted and the file cleared.
    let client = RommClient::new("http://127.0.0.1:1", "t");
    let info = s.recover(&client).unwrap();
    assert!(info.was_dirty);
    assert_eq!(info.reaped, 1);
    assert!(!s.path.exists());
    let again = s.recover(&client).unwrap();
    assert!((!again.was_dirty) && again.reaped == 0);
}
