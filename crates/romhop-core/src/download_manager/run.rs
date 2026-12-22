//! The run loop: takes the front of the queue, downloads it, settles it.
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::{DownloadManager, Finished, Inner, ManagerEvent, Outcome, Phase, QueueEntry, QueuedGame, Running, lock};
use crate::cancel::CancelToken;
use crate::config::Settings;
use crate::download::{GameOptions, GameOutcome, download_game, partial_size};
use crate::error::{Error, Result};
use crate::mapping_cache::MappingCache;
use crate::model::Rom;
use crate::romm_client::RommClient;

/// How long `run` sleeps without a command, so it sees its cancel token.
const TICK: Duration = Duration::from_secs(1);
/// Progress events are at least this far apart.
const EMIT_EVERY: Duration = Duration::from_millis(100);

/// The claimed game and the tokens that stop it.
struct Job {
    game: Arc<QueuedGame>,
    cancel: CancelToken,
    pause: CancelToken,
}

enum Step {
    Wait,
    Game(Job),
    /// Find out how far the stopped front game got.
    Measure(Box<Rom>),
}

impl DownloadManager {
    /// Works through the queue until `quit` is set, sleeping while there is nothing to do. A game that is
    /// downloading then stays first in the queue, with its partial file.
    pub fn run(&self, quit: &CancelToken) {
        let restored = std::mem::take(&mut lock(&self.inner).restored);
        if restored > 0 {
            self.post(ManagerEvent::Restored { count: restored });
            self.deliver();
        }
        while !quit.is_cancelled() {
            match self.next_step() {
                Step::Wait => {}
                Step::Game(job) => self.run_game(job, quit),
                Step::Measure(rom) => self.measure(&rom),
            }
        }
    }

    /// Claim what comes next, or sleep until a command or the next tick. Checking and going to sleep happen
    /// under one lock, so no wake-up gets lost.
    fn next_step(&self) -> Step {
        let step = {
            let mut inner = lock(&self.inner);
            let unmeasured = inner
                .stopped_game()
                .filter(|g| inner.partial.is_none_or(|p| p.0 != g.rom.id))
                .map(|g| Box::new(g.rom.clone()));
            match inner.entries.first() {
                _ if unmeasured.is_some() => unmeasured.map_or(Step::Wait, Step::Measure),
                Some(QueueEntry::Game(game)) if !inner.halted() => {
                    let game = Arc::new(game.clone());
                    let job = Job {
                        game: game.clone(),
                        cancel: CancelToken::new(),
                        pause: CancelToken::new(),
                    };
                    inner.partial = None;
                    inner.running = Some(Running {
                        done: 0,
                        total: game.rom.fs_size_bytes,
                        game,
                        phase: Phase::Connecting,
                        cancel: job.cancel.clone(),
                        pause: job.pause.clone(),
                        again: false,
                    });
                    inner.queue_changed();
                    self.post_changed(&mut inner);
                    Step::Game(job)
                }
                _ => {
                    drop(self.wake.wait_timeout(inner, TICK));
                    Step::Wait
                }
            }
        };
        self.deliver();
        step
    }

    fn measure(&self, rom: &Rom) {
        let partial = (self.deps.connect)()
            .ok()
            .and_then(|(settings, _)| partial_size(rom, &settings));
        {
            let mut inner = lock(&self.inner);
            inner.partial = Some((rom.id, partial));
            self.post_changed(&mut inner);
        }
        self.deliver();
    }

    fn run_game(&self, job: Job, quit: &CancelToken) {
        // Partial files being deleted right now may be this game's.
        drop(lock(&self.files));
        let connection = (self.deps.connect)();
        let result = match &connection {
            Ok((settings, client)) => self.download(&job, settings, client, quit),
            Err(e) => Err(Error::Config(e.to_string())),
        };
        self.settle(&job, result, connection.ok().map(|c| c.0), quit);
    }

    fn download(&self, job: &Job, settings: &Settings, client: &RommClient, quit: &CancelToken) -> Result<GameOutcome> {
        let game = if job.game.needs_lookup {
            self.look_up(&job.game, client)?
        } else {
            job.game.clone()
        };
        let stopped = || {
            if job.cancel.is_cancelled() {
                Some(Error::Cancelled)
            } else if job.pause.is_cancelled() || quit.is_cancelled() {
                Some(Error::Paused)
            } else {
                None
            }
        };
        if let Some(stop) = stopped() {
            return Err(stop);
        }
        // What is on disk already is not speed.
        let mut before = partial_size(&game.rom, settings).map_or(0, |p| p.0);
        let mut first = true;
        let mut emitted: Option<Duration> = None;
        let mut progress = |done: u64, total: Option<u64>| {
            // `run` cannot return in the middle of a game, so quitting stops it like a pause.
            if quit.is_cancelled() {
                job.pause.cancel();
            }
            let now = (self.deps.clock)();
            if std::mem::take(&mut first) && done <= before {
                before = 0; // the server sent the whole file again
            }
            {
                let mut inner = lock(&self.inner);
                inner.speed.set_downloading(now, true);
                inner.speed.add(now, done.saturating_sub(before));
                let Some(running) = inner.running.as_mut() else { return };
                running.done = done;
                running.total = total;
                let phase = match running.phase {
                    _ if total == Some(done) => Phase::Finishing,
                    Phase::Connecting => Phase::Downloading,
                    other => other,
                };
                let changed = phase != running.phase;
                running.phase = phase;
                if changed || emitted.is_none_or(|at| now.saturating_sub(at) >= EMIT_EVERY) {
                    emitted = Some(now);
                    self.post_changed(&mut inner);
                }
            }
            before = done;
            self.deliver();
        };
        let mut cache = MappingCache::load(&self.deps.mapping_cache_path)?;
        let outcome = download_game(
            &game.rom,
            client,
            settings,
            &mut cache,
            GameOptions {
                rate_limit_kbps: self.deps.rate_limit.clone(),
                cancel: Some(&job.cancel),
                pause: Some(&job.pause),
                on_progress: &mut progress,
            },
        )?;
        cache.save()?;
        Ok(outcome)
    }

    /// Fill in the games of an old queue from the server list, all at once: listing takes seconds.
    fn look_up(&self, game: &QueuedGame, client: &RommClient) -> Result<Arc<QueuedGame>> {
        let listed = client.list_roms(None)?;
        let found = {
            let mut inner = lock(&self.inner);
            for entry in &mut inner.entries {
                let QueueEntry::Game(queued) = entry else { continue };
                if queued.needs_lookup
                    && queued.server == game.server
                    && let Some(rom) = listed.iter().find(|r| r.id == queued.rom.id)
                {
                    queued.rom = rom.clone();
                    queued.needs_lookup = false;
                }
            }
            let found = inner.entries.iter().find_map(|e| match e {
                QueueEntry::Game(g) if g.rom.id == game.rom.id && !g.needs_lookup => Some(Arc::new(g.clone())),
                _ => None,
            });
            if let (Some(found), Some(running)) = (&found, inner.running.as_mut()) {
                running.game = found.clone();
                running.total = found.rom.fs_size_bytes;
                inner.queue_changed();
                self.post_changed(&mut inner);
            }
            found
        };
        self.save();
        self.deliver();
        found.ok_or(Error::NotOnServer)
    }

    fn settle(&self, job: &Job, result: Result<GameOutcome>, settings: Option<Settings>, quit: &CancelToken) {
        let cancelled = job.cancel.is_cancelled() && result.is_err();
        // Still the game being settled, so nothing else can download to this file.
        if cancelled && let Some(settings) = &settings {
            self.discard(settings, std::slice::from_ref(&job.game.rom));
        }
        // Stopped, not failed: the game stays first in the queue.
        let stopped = (job.pause.is_cancelled() || quit.is_cancelled())
            && matches!(
                result,
                Err(Error::Paused | Error::Network(_) | Error::Http { status: 500..600, .. })
            );
        let partial = match &settings {
            Some(settings) if !cancelled && result.is_err() => partial_size(&job.game.rom, settings),
            _ => None,
        };
        {
            let mut inner = lock(&self.inner);
            let now = (self.deps.clock)();
            inner.speed.set_downloading(now, false);
            let Some(running) = inner.running.take() else { return };
            inner.queue_changed();
            match result {
                Ok(outcome) => {
                    let outcome = match outcome {
                        GameOutcome::Downloaded(path) => {
                            log::info!("rom {} downloaded to {}", running.game.rom.id, path.display());
                            inner.counts.downloaded += 1;
                            Outcome::Downloaded
                        }
                        GameOutcome::AlreadyLocal(path) => {
                            log::info!("rom {} already local: {}", running.game.rom.id, path.display());
                            inner.counts.already_local += 1;
                            Outcome::AlreadyLocal
                        }
                    };
                    self.finish(&mut inner, running.game, outcome);
                }
                Err(_) if cancelled => {
                    inner.remove_front(&running.game);
                    inner.counts.cancelled += 1;
                    if running.again {
                        inner.entries.push(QueueEntry::Game(Arc::unwrap_or_clone(running.game)));
                    }
                }
                Err(_) if stopped => {
                    let total = running.total;
                    let partial = partial.map(|(done, size)| (done, total.or(size)));
                    inner.partial = Some((running.game.rom.id, partial));
                }
                Err(error) => {
                    log::warn!("rom {} failed: {error}", running.game.rom.id);
                    inner.counts.failed += 1;
                    self.finish(&mut inner, running.game, Outcome::Failed(Arc::new(error)));
                }
            }
            self.post_changed(&mut inner);
        }
        self.save();
        self.deliver();
    }

    /// Move the front game to "Finished".
    fn finish(&self, inner: &mut Inner, game: Arc<QueuedGame>, outcome: Outcome) {
        inner.remove_front(&game);
        self.post(ManagerEvent::GameSettled {
            rom: game.rom.clone(),
            outcome: outcome.clone(),
        });
        inner.settle_row(Finished {
            game,
            outcome,
            at: SystemTime::now(),
        });
    }
}

impl Inner {
    fn remove_front(&mut self, game: &QueuedGame) {
        if self
            .entries
            .first()
            .is_some_and(|e| e.id() == super::EntryId::Game(game.rom.id))
        {
            self.entries.remove(0);
        }
    }
}
