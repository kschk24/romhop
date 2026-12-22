use romhop_core::CancelToken;
use romhop_core::download::DownloadBatchSummary;
use romhop_core::download_queue::{DownloadQueue, QueueItem, QueueRunEvent, run, with_queue};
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

fn batch(n: usize) -> DownloadBatchSummary {
    DownloadBatchSummary {
        downloaded: n,
        ..Default::default()
    }
}

#[test]
fn run_stops_at_barrier_pops_on_settle_and_drops_missing_ids() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("q.json");
    with_queue(&path, |q| {
        q.push_roms(&[rom(1, "a"), rom(9, "gone")]);
        q.push_update_barrier();
        q.push_roms(&[rom(2, "b")]);
    });
    let mut events = Vec::new();
    let mut batches = Vec::new();
    let sum = run(
        &path,
        false,
        &CancelToken::new(),
        &mut || Ok(vec![rom(1, "a"), rom(2, "b")]),
        &mut |roms, settled| {
            batches.push(roms.iter().map(|r| r.id).collect::<Vec<_>>());
            for r in &roms {
                settled(r.id);
            }
            batch(roms.len())
        },
        &mut |e| events.push(e),
    );
    assert_eq!(batches, vec![vec![1]], "only the segment before the barrier runs");
    assert_eq!((sum.downloaded, sum.failed), (1, 1));
    assert!(events.contains(&QueueRunEvent::MissingOnServer { rom_id: 9 }));
    assert_eq!(events.last(), Some(&QueueRunEvent::BarrierReached));
    assert!(!events.iter().any(|e| matches!(e, QueueRunEvent::Restored { .. })));
    // Barrier is gone, the rom behind it stays.
    let q = DownloadQueue::load(&path).unwrap();
    assert_eq!(
        q.items(),
        &[QueueItem::Rom {
            rom_id: 2,
            name: "b".into()
        }]
    );
}

#[test]
fn run_reports_restored_and_keeps_queue_when_listing_fails() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("q.json");
    with_queue(&path, |q| q.push_roms(&[rom(1, "a")]));
    let mut events = Vec::new();
    let sum = run(
        &path,
        true,
        &CancelToken::new(),
        &mut || Err("down".into()),
        &mut |_, _| unreachable!(),
        &mut |e| events.push(e),
    );
    assert_eq!(sum, DownloadBatchSummary::default());
    assert_eq!(events[0], QueueRunEvent::Restored { count: 1 });
    assert_eq!(events[1], QueueRunEvent::ResolveFailed("down".into()));
    assert_eq!(DownloadQueue::load(&path).unwrap().pending_roms(), 1);
}

#[test]
fn a_batch_that_settles_nothing_ends_the_run_and_keeps_the_queue() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("q.json");
    with_queue(&path, |q| q.push_roms(&[rom(1, "A")]));
    let mut calls = 0;
    let sum = run(
        &path,
        false,
        &CancelToken::new(),
        &mut || Ok(vec![rom(1, "A")]),
        // A setup error (bad ROMs folder): every item fails, none is settled.
        &mut |_, _| {
            calls += 1;
            assert!(calls < 3, "the same batch is run again and again");
            batch(0)
        },
        &mut |_| {},
    );
    assert_eq!((calls, sum.downloaded), (1, 0));
    assert_eq!(with_queue(&path, |_| ()).1.pending, 1);
}

#[test]
fn dropping_the_batch_keeps_the_update_barrier_and_what_is_behind_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("q.json");
    with_queue(&path, |q| {
        q.push_roms(&[rom(1, "A"), rom(2, "B")]);
        q.push_update_barrier();
        q.push_roms(&[rom(3, "C")]);
        q.drop_before_barrier();
    });
    with_queue(&path, |q| {
        assert_eq!(q.items().first(), Some(&QueueItem::UpdateBarrier));
        assert_eq!(q.pending_roms(), 1);
    });
}
