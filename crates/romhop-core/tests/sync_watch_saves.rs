//! `watch_saves`: setup + `Started` announcement; no network needed when there is nothing to watch.
use romhop_core::CancelToken;
use romhop_core::config::default_settings;
use romhop_core::romm_client::RommClient;
use romhop_core::sync_watch::{SyncEvent, watch_saves};

#[test]
fn announces_started_with_existing_dirs_only_and_returns_when_none() {
    let dir = tempfile::tempdir().unwrap();
    let client = RommClient::new("http://127.0.0.1:1", "tok");
    let cache = dir.path().join("mapping_cache.json");
    let mut settings = default_settings();
    settings.saves_dir = dir.path().join("saves-missing");
    settings.states_dir = dir.path().join("states-missing");

    let mut started = Vec::new();
    let mut on_event = |e: SyncEvent| {
        if let SyncEvent::Started { watching } = e {
            started.push(watching);
        }
    };
    watch_saves(&settings, &client, &cache, &CancelToken::new(), &mut on_event).unwrap();
    assert_eq!(started, [Vec::<std::path::PathBuf>::new()]);

    // One dir exists; a pre-cancelled token ends the watch right away.
    std::fs::create_dir_all(&settings.saves_dir).unwrap();
    let cancel = CancelToken::new();
    cancel.cancel();
    started.clear();
    let mut on_event = |e: SyncEvent| {
        if let SyncEvent::Started { watching } = e {
            started.push(watching);
        }
    };
    watch_saves(&settings, &client, &cache, &cancel, &mut on_event).unwrap();
    assert_eq!(started, [vec![settings.saves_dir.clone()]]);
}
