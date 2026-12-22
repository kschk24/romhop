//! Bytes per second over the last five minutes, and the time left that follows from them.
use std::collections::VecDeque;
use std::time::Duration;

use super::{Remaining, SpeedView};

/// Seconds of history kept: five minutes.
pub const KEPT: usize = 300;
const SHOWN: usize = 3;
const GAME_WINDOW: usize = 10;
const RUN_WINDOW: usize = 60;
/// Samples above 0 needed before a time is worth showing.
const ENOUGH: usize = 3;
const SECOND: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy)]
struct Sample {
    bytes: u64,
    /// A download ran during this second, so it counts for the average.
    downloading: bool,
}

/// One sample per second of the caller's clock. Every method taking `now` closes the seconds that passed.
#[derive(Debug)]
pub struct SpeedHistory {
    samples: VecDeque<Sample>,
    second_start: Duration,
    open: Sample,
    downloading: bool,
}

impl SpeedHistory {
    pub fn new(now: Duration) -> Self {
        Self {
            samples: VecDeque::new(),
            second_start: now,
            open: Sample {
                bytes: 0,
                downloading: false,
            },
            downloading: false,
        }
    }

    pub fn advance(&mut self, now: Duration) {
        let passed = now.saturating_sub(self.second_start).as_secs();
        if passed == 0 {
            return;
        }
        self.samples.push_back(self.open);
        self.open = Sample {
            bytes: 0,
            downloading: self.downloading,
        };
        // More than the history holds would only push each other out.
        for _ in 0..(passed - 1).min(KEPT as u64) {
            self.samples.push_back(self.open);
        }
        while self.samples.len() > KEPT {
            self.samples.pop_front();
        }
        self.second_start += SECOND * u32::try_from(passed).unwrap_or(u32::MAX);
    }

    pub fn set_downloading(&mut self, now: Duration, downloading: bool) {
        self.advance(now);
        self.downloading = downloading;
        self.open.downloading |= downloading;
    }

    pub fn add(&mut self, now: Duration, bytes: u64) {
        self.advance(now);
        self.open.bytes += bytes;
    }

    pub fn view(&self) -> SpeedView {
        let samples = self.samples.iter().map(|s| s.bytes);
        SpeedView {
            samples: samples.clone().collect(),
            now: mean(samples.clone().rev().take(SHOWN)),
            average: mean(self.samples.iter().filter(|s| s.downloading).map(|s| s.bytes)),
            peak: samples.max().unwrap_or(0),
        }
    }

    /// `current`: bytes done and total of the game that downloads now. `waiting`: bytes left of every other game.
    /// Times are only given while a game downloads.
    pub fn remaining(
        &self,
        current: Option<(u64, Option<u64>)>,
        waiting: impl IntoIterator<Item = Option<u64>>,
    ) -> Remaining {
        let current_left = current.map(|(done, total)| total.map(|t| t.saturating_sub(done)));
        let mut left = Remaining {
            games: 0,
            bytes: 0,
            exact: true,
            total_time: None,
            current_time: None,
        };
        for size in current_left.into_iter().chain(waiting) {
            left.games += 1;
            match size {
                Some(size) => left.bytes += size,
                None => left.exact = false,
            }
        }
        if let Some(current_left) = current_left {
            left.current_time = current_left.and_then(|bytes| self.time_for(bytes, GAME_WINDOW));
            if left.exact {
                left.total_time = self.time_for(left.bytes, RUN_WINDOW);
            }
        }
        left
    }

    /// `None` before there are enough samples, and while nothing arrives.
    fn time_for(&self, bytes: u64, window: usize) -> Option<Duration> {
        let moving = self.samples.iter().rev().map(|s| s.bytes).filter(|b| *b > 0);
        let stalled = self.samples.iter().rev().take(SHOWN).all(|s| s.bytes == 0);
        if stalled || moving.clone().take(ENOUGH).count() < ENOUGH {
            return None;
        }
        Some(Duration::from_secs_f64(bytes as f64 / mean(moving.take(window)) as f64))
    }
}

fn mean(values: impl Iterator<Item = u64>) -> u64 {
    let (sum, count) = values.fold((0, 0), |(sum, count), v| (sum + v, count + 1));
    sum.checked_div(count).unwrap_or(0)
}
