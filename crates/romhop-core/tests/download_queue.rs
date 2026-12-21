use romhop_core::download_queue::{DownloadQueue, QueueItem};
use romhop_core::model::Rom;

fn rom(id: i64, name: &str) -> Rom {
    Rom {
        id,
        name: name.into(),
        ..Default::default()
    }
}

#[test]
fn fifo_barrier_and_counts() {
    let dir = tempfile::tempdir().unwrap();
    let mut q = DownloadQueue::load(&dir.path().join("q.json")).unwrap();
    assert!(q.items().is_empty());
    q.push_roms(&[rom(1, "a"), rom(2, "b")]);
    assert!(q.push_update_barrier());
    assert!(!q.push_update_barrier(), "second barrier refused");
    q.push_roms(&[rom(3, "c")]);
    assert_eq!(q.pending_roms(), 3);
    assert!(q.has_barrier());
    assert_eq!(
        q.pop_front(),
        Some(QueueItem::Rom {
            rom_id: 1,
            name: "a".into()
        })
    );
    q.clear();
    assert!(q.items().is_empty() && !q.has_barrier());
    assert_eq!(q.pop_front(), None);
}

#[test]
fn persists_and_survives_corruption() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sub/q.json");
    let mut q = DownloadQueue::load(&path).unwrap();
    q.push_roms(&[rom(7, "x")]);
    q.push_update_barrier();
    q.save().unwrap();
    assert!(!path.with_extension("json.tmp").exists());
    let again = DownloadQueue::load(&path).unwrap();
    assert_eq!(again.items(), q.items());

    std::fs::write(&path, b"{not json").unwrap();
    assert!(DownloadQueue::load(&path).unwrap().items().is_empty());
}
