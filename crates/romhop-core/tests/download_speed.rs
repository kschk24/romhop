//! Speed history and time left, with a hand-driven clock.
use std::time::Duration;

use romhop_core::download_manager::SpeedHistory;

fn at(secs: f64) -> Duration {
    Duration::from_secs_f64(secs)
}

/// One second of downloading per element, starting at second `from`.
fn feed(history: &mut SpeedHistory, from: u64, bytes: &[u64]) {
    for (i, bytes) in bytes.iter().enumerate() {
        let second = from + i as u64;
        history.set_downloading(at(second as f64), true);
        history.add(at(second as f64 + 0.5), *bytes);
    }
    let end = (from + bytes.len() as u64) as f64;
    history.set_downloading(at(end - 0.1), false);
    history.advance(at(end));
}

#[test]
fn seconds_without_a_download_are_zero_and_left_out_of_the_average() {
    let mut history = SpeedHistory::new(at(0.0));
    history.advance(at(2.0));
    feed(&mut history, 2, &[100, 300]);
    history.advance(at(6.0));
    feed(&mut history, 6, &[0]); // a stalled second is part of a download
    let view = history.view();
    assert_eq!(&*view.samples, &[0, 0, 100, 300, 0, 0, 0]);
    assert_eq!(view.average, 133);
    assert_eq!(view.peak, 300);
}

#[test]
fn history_keeps_300_seconds() {
    let mut history = SpeedHistory::new(at(0.0));
    feed(&mut history, 0, &[999]);
    history.advance(at(300.0));
    assert_eq!(history.view().samples.len(), 300);
    assert_eq!(history.view().peak, 999);
    history.advance(at(301.0));
    assert_eq!(history.view().samples.len(), 300);
    assert_eq!(history.view().peak, 0);
    // A clock far ahead does not count every second it passed.
    history.advance(at(1e9));
    assert_eq!(history.view().samples.len(), 300);
}

#[test]
fn speed_is_the_mean_of_three_samples() {
    let mut history = SpeedHistory::new(at(0.0));
    assert_eq!(history.view().now, 0);
    feed(&mut history, 0, &[600]);
    assert_eq!(history.view().now, 600);
    feed(&mut history, 1, &[30, 60, 90]);
    assert_eq!(history.view().now, 60);
}

#[test]
fn time_left_needs_three_samples_and_disappears_when_stalled() {
    let mut history = SpeedHistory::new(at(0.0));
    let left = |h: &SpeedHistory| h.remaining(Some((0, Some(1000))), []);
    feed(&mut history, 0, &[100, 100]);
    assert_eq!((left(&history).current_time, left(&history).total_time), (None, None));
    feed(&mut history, 2, &[100]);
    assert_eq!(left(&history).current_time, Some(at(10.0)));
    assert_eq!(left(&history).total_time, Some(at(10.0)));
    feed(&mut history, 3, &[0, 0]);
    assert_eq!(left(&history).current_time, Some(at(10.0)), "zeros are not speed");
    feed(&mut history, 5, &[0]);
    assert_eq!((left(&history).current_time, left(&history).total_time), (None, None));
}

#[test]
fn time_uses_the_last_10_samples_for_the_game_and_the_last_60_for_all() {
    let mut history = SpeedHistory::new(at(0.0));
    feed(&mut history, 0, &[100; 50]);
    feed(&mut history, 50, &[400; 10]);
    let left = history.remaining(Some((200, Some(1000))), [Some(1000)]);
    assert_eq!(left.current_time, Some(at(2.0)));
    assert_eq!(left.total_time, Some(at(12.0)));
}

#[test]
fn unknown_size_makes_the_amount_inexact_and_hides_the_total_time() {
    let mut history = SpeedHistory::new(at(0.0));
    feed(&mut history, 0, &[100; 3]);
    let known = history.remaining(Some((100, Some(400))), [Some(700)]);
    assert_eq!((known.games, known.bytes, known.exact), (2, 1000, true));
    assert_eq!(known.total_time, Some(at(10.0)));

    let waiting = history.remaining(Some((100, Some(400))), [None, Some(700)]);
    assert_eq!((waiting.games, waiting.bytes, waiting.exact), (3, 1000, false));
    assert_eq!(waiting.total_time, None);
    assert_eq!(waiting.current_time, Some(at(3.0)));

    let current = history.remaining(Some((100, None)), [Some(700)]);
    assert_eq!((current.bytes, current.exact), (700, false));
    assert_eq!((current.current_time, current.total_time), (None, None));

    let idle = history.remaining(None, [Some(700)]);
    assert_eq!((idle.games, idle.bytes), (1, 700));
    assert_eq!((idle.current_time, idle.total_time), (None, None));
}
