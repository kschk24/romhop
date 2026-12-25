//! The run loop: takes the front of the queue, downloads it, settles it.
use std::collections::HashSet;
use std::io::ErrorKind;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::{
    DownloadManager, EntryId, Finished, Inner, ManagerEvent, Measured, Outcome, Phase, Problem, QueueEntry, QueuedGame,
    Running, blank, found_partial, lock, same_server,
};
use crate::cancel::CancelToken;
use crate::config::{Settings, roms_root_problem};
use crate::connect::LoginMissing;
use crate::download::{GameOptions, GameOutcome, download_game, partial_size};
use crate::error::{Error, Result};
use crate::mapping_cache::MappingCache;
use crate::romm_client::RommClient;

/// How long `run` sleeps without a command, so it sees its cancel token.
const TICK: Duration = Duration::from_secs(1);
/// Progress events are at least this far apart.
const EMIT_EVERY: Duration = Duration::from_millis(100);

/// How long after a failed ping of a server that was not reachable for `outage` the next one comes.
fn ping_every(outage: Duration) -> Duration {
    Duration::from_secs(if outage < Duration::from_secs(5 * 60) { 5 } else { 30 })
}

/// The claimed game and the tokens that stop it.
struct Job {
    game: Arc<QueuedGame>,
    cancel: CancelToken,
    pause: CancelToken,
    /// The report counts when the game was claimed.
    saved_settings: u64,
    restored_connections: u64,
}

enum Step {
    Wait,
    Game(Job),
    /// Look for the partial files of queued games.
    Measure,
    Ping,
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
                Step::Measure => self.measure(),
                Step::Ping => self.ping(),
            }
        }
    }

    /// Claim what comes next, or sleep until a command or the next tick. Checking and going to sleep happen
    /// under one lock, so no wake-up gets lost.
    fn next_step(&self) -> Step {
        // Reading the settings is not for under the lock, and only needed when a game is up.
        let up = {
            let inner = lock(&self.inner);
            !inner.installing && !inner.halted() && matches!(inner.entries.first(), Some(QueueEntry::Game(_)))
        };
        let server = up.then(|| (self.deps.settings)().romm_url);
        let mut filled = false;
        let step = {
            let mut inner = lock(&self.inner);
            let ping_due =
                !inner.paused && inner.problem == Some(Problem::Unreachable) && (self.deps.clock)() >= inner.next_ping;
            match inner.entries.first() {
                // Before the first download: it keeps this thread busy.
                _ if inner.unmeasured => Step::Measure,
                _ if ping_due => Step::Ping,
                Some(QueueEntry::Update { .. }) if !inner.installing && !inner.halted() => {
                    inner.entries.remove(0);
                    inner.installing = true;
                    inner.queue_changed();
                    self.post_changed(&mut inner);
                    drop(inner);
                    // Saved before the caller hears of it: the update restarts the app.
                    self.save();
                    self.post(ManagerEvent::UpdateReached);
                    Step::Wait
                }
                Some(QueueEntry::Game(game)) if !inner.installing && !inner.halted() => {
                    let mut game = game.clone();
                    match server {
                        // The queue changed since the look above: look again.
                        None => Step::Wait,
                        Some(server) if blank(&server) => {
                            inner.problem = Some(Problem::LoginMissing(LoginMissing::Url));
                            self.post_changed(&mut inner);
                            Step::Wait
                        }
                        Some(server) if !same_server(&game.server, &server) => {
                            inner.problem = Some(Problem::OtherServer);
                            inner.address = server;
                            self.post_changed(&mut inner);
                            Step::Wait
                        }
                        Some(server) => {
                            if blank(&game.server) {
                                game.server = server;
                                inner.entries[0] = QueueEntry::Game(game.clone());
                                filled = true;
                            }
                            Step::Game(self.claim(&mut inner, Arc::new(game)))
                        }
                    }
                }
                _ => {
                    drop(self.wake.wait_timeout(inner, TICK));
                    Step::Wait
                }
            }
        };
        if filled {
            self.save();
        }
        self.deliver();
        step
    }

    fn claim(&self, inner: &mut Inner, game: Arc<QueuedGame>) -> Job {
        let job = Job {
            game: game.clone(),
            cancel: CancelToken::new(),
            pause: CancelToken::new(),
            saved_settings: inner.saved_settings,
            restored_connections: inner.restored_connections,
        };
        // Where this start continues, as far as anybody looked.
        let there = inner.partials.remove(&game.rom.id).and_then(|m| m.there).map(|t| t.0);
        inner.partials_list = None;
        inner.running = Some(Running {
            done: there.map_or(0, |p| p.0),
            resumes: there.is_some(),
            total: game.rom.fs_size_bytes,
            game,
            phase: Phase::Connecting,
            cancel: job.cancel.clone(),
            pause: job.pause.clone(),
            again: false,
            switch_to: None,
            target: None,
        });
        inner.queue_changed();
        self.post_changed(inner);
        job
    }

    fn ping(&self) {
        let saved_settings = lock(&self.inner).saved_settings;
        let answer = (self.deps.connect)().map(|(_, client)| client.ping());
        {
            let mut inner = lock(&self.inner);
            if inner.problem != Some(Problem::Unreachable) {
                return;
            }
            if matches!(&answer, Ok(Ok(()))) || matches!(&answer, Ok(Err(error)) if token_rejected(error)) {
                inner.outage = None;
            }
            // Saved meanwhile: the next ping connects with the new settings.
            let current = inner.saved_settings == saved_settings;
            match answer {
                Ok(Ok(())) => inner.problem = None,
                Ok(Err(error)) if current && token_rejected(&error) => inner.problem = Some(Problem::TokenRejected),
                Err(missing) if current => inner.problem = Some(Problem::LoginMissing(missing)),
                _ => {
                    inner.schedule_ping((self.deps.clock)());
                    return;
                }
            }
            self.post_changed(&mut inner);
        }
        self.deliver();
    }

    /// Look for the partial files of queued games. Also called between chunks of a download, for games added
    /// during it: only `run` touches the disk, and never under the state lock.
    fn measure(&self) {
        let (roms, saved_settings, drops) = {
            let mut inner = lock(&self.inner);
            if !std::mem::take(&mut inner.unmeasured) {
                return;
            }
            (inner.unmeasured_games(), inner.saved_settings, inner.drops)
        };
        if roms.is_empty() {
            return;
        }
        let settings = (self.deps.settings)();
        let sizes: Vec<_> = roms.iter().map(|rom| (rom.id, found_partial(rom, &settings))).collect();
        {
            let mut inner = lock(&self.inner);
            // Measured in the old ROMs folder, or of a file that is gone: again.
            if (inner.saved_settings, inner.drops) != (saved_settings, drops) {
                inner.unmeasured = true;
                return;
            }
            let queued: HashSet<EntryId> = inner.entries.iter().map(QueueEntry::id).collect();
            let mut found = false;
            for (id, there) in sizes {
                if queued.contains(&EntryId::Game(id)) {
                    let before = inner.partials.insert(
                        id,
                        Measured {
                            at: saved_settings,
                            there,
                        },
                    );
                    found |= before.and_then(|m| m.there) != inner.partials[&id].there;
                }
            }
            // One report for all of them, and none when there is nothing to report.
            if !found {
                return;
            }
            inner.partials_list = None;
            self.post_changed(&mut inner);
        }
        self.deliver();
    }

    fn run_game(&self, job: Job, quit: &CancelToken) {
        // Partial files being deleted right now may be this game's.
        drop(lock(&self.files));
        match (self.deps.connect)() {
            Ok((settings, client)) => {
                let result = self.download(&job, &settings, &client, quit);
                self.settle(&job, result, &settings, Some(&client), quit);
            }
            Err(missing) => {
                let settings = (self.deps.settings)();
                self.settle(&job, Err(Error::LoginMissing(missing)), &settings, None, quit);
            }
        }
    }

    fn download(&self, job: &Job, settings: &Settings, client: &RommClient, quit: &CancelToken) -> Result<GameOutcome> {
        // The address may have been saved since the game was claimed; ids belong to one server. Asked of the
        // running game, which "Continue" may have moved to this address meanwhile.
        let running = lock(&self.inner).running.as_ref().map(|r| r.game.clone());
        let running = running.unwrap_or_else(|| job.game.clone());
        if !same_server(&running.server, &settings.romm_url) {
            return Err(Error::OtherServer);
        }
        if let Some(problem) = roms_root_problem(&settings.roms_root) {
            return Err(Error::RomsRoot(problem));
        }
        let game = if running.needs_lookup {
            // Bound first: the lock MUST be free again for the lookup.
            let unlisted = lock(&self.inner).unlisted.remove(&running.rom.id);
            if unlisted {
                return Err(Error::NotOnServer);
            }
            self.look_up(job, &running, settings, client)?
        } else {
            running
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
        if let Some(running) = lock(&self.inner).running.as_mut() {
            running.target = crate::download::partial_target(&game.rom, &settings.platform_overrides);
        }
        lock(&self.inner).partials_list = None;
        // Games added while this one connected.
        self.measure();
        // What is on disk already is not speed.
        let mut before = partial_size(&game.rom, settings).map_or(0, |p| p.0);
        let mut first = true;
        let mut emitted: Option<Duration> = None;
        let mut received = || {
            let now = (self.deps.clock)();
            {
                let mut inner = lock(&self.inner);
                // Unpacking is not download time.
                inner.speed.set_downloading(now, false);
                // Checked under the lock `cancel_current` takes: it came before this, or it finds `Finishing`.
                let Some(running) = inner.running.as_mut().filter(|_| !job.cancel.is_cancelled()) else {
                    return;
                };
                running.phase = Phase::Finishing;
                self.post_changed(&mut inner);
            }
            self.deliver();
        };
        let mut progress = |done: u64, total: Option<u64>| {
            // `run` cannot return in the middle of a game, so quitting stops it like a pause.
            if quit.is_cancelled() {
                job.pause.cancel();
            }
            let now = (self.deps.clock)();
            let first_chunk = std::mem::take(&mut first);
            if first_chunk && done <= before {
                before = 0; // the server sent the whole file again
            }
            // Its sidecar is written by now: only with it does a later start continue.
            let resumes = first_chunk.then(|| partial_size(&game.rom, settings).is_some());
            self.measure();
            {
                let mut inner = lock(&self.inner);
                inner.speed.set_downloading(now, true);
                inner.speed.add(now, done.saturating_sub(before));
                inner.outage = None;
                let Some(running) = inner.running.as_mut() else { return };
                running.done = done;
                running.total = total;
                if let Some(resumes) = resumes {
                    running.resumes = resumes;
                }
                let changed = running.phase == Phase::Connecting;
                if changed {
                    running.phase = Phase::Downloading;
                }
                if changed || emitted.is_none_or(|at| now.saturating_sub(at) >= EMIT_EVERY) {
                    emitted = Some(now);
                    self.post_changed(&mut inner);
                }
            }
            before = done;
            self.deliver();
        };
        // Read first so that an unreadable file fails the game before anything is fetched.
        let mut cache = MappingCache::load(&self.deps.mapping_cache_path)?;
        download_game(
            &game.rom,
            client,
            settings,
            &mut cache,
            GameOptions {
                rate_limit_kbps: self.deps.rate_limit.clone(),
                cancel: Some(&job.cancel),
                pause: Some(&job.pause),
                on_progress: &mut progress,
                on_received: Some(&mut received),
            },
        )
    }

    /// Fill in the games of an old queue from the server list, all at once: listing takes seconds.
    fn look_up(
        &self,
        job: &Job,
        game: &QueuedGame,
        settings: &Settings,
        client: &RommClient,
    ) -> Result<Arc<QueuedGame>> {
        // Where the listing comes from: "Continue" may move the queue while it is on its way.
        let server = &settings.romm_url;
        let listed = client.list_roms(None)?;
        let found = {
            let mut inner = lock(&self.inner);
            for entry in &mut inner.entries {
                let QueueEntry::Game(queued) = entry else { continue };
                if queued.needs_lookup
                    && same_server(&queued.server, server)
                    && let Some(rom) = listed.iter().find(|r| r.id == queued.rom.id)
                {
                    if blank(&queued.server) {
                        queued.server.clone_from(server);
                    }
                    queued.rom = rom.clone();
                    queued.needs_lookup = false;
                }
            }
            let unlisted: Vec<i64> = inner
                .entries
                .iter()
                .filter_map(|e| match e {
                    QueueEntry::Game(g) if g.needs_lookup && same_server(&g.server, server) => Some(g.rom.id),
                    _ => None,
                })
                // This one fails now.
                .filter(|id| *id != game.rom.id)
                .collect();
            // Another server or token may list them: a save since the claim has cleared these marks.
            if inner.saved_settings == job.saved_settings {
                inner.unlisted.extend(unlisted);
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
            // The others have their file names now.
            inner.unmeasured = true;
            found
        };
        self.save();
        self.deliver();
        found.ok_or(Error::NotOnServer)
    }

    fn settle(
        &self,
        job: &Job,
        result: Result<GameOutcome>,
        settings: &Settings,
        client: Option<&RommClient>,
        quit: &CancelToken,
    ) {
        // What follows may ping, which is not download time.
        lock(&self.inner).speed.set_downloading((self.deps.clock)(), false);
        // A pause or quit can break the request: that is no trouble with the server.
        let stopping = || job.pause.is_cancelled() || quit.is_cancelled();
        let broken = |error: &Error| {
            matches!(
                error,
                Error::Paused | Error::Network(_) | Error::Http { status: 500..600, .. }
            )
        };
        // This may ping, so the tokens are read again after it: a command can arrive meanwhile.
        let mut answered = false;
        let problem = match &result {
            Err(error) if !job.cancel.is_cancelled() && !(stopping() && broken(error)) => {
                problem_of(error, client, &mut answered)
            }
            _ => None,
        };
        // Not `job.game`: a looked-up game has its file names only here.
        let game = lock(&self.inner).running.as_ref().map(|r| r.game.clone());
        let partial = game
            .filter(|_| result.is_err())
            .and_then(|game| found_partial(&game.rom, settings));
        {
            let mut inner = lock(&self.inner);
            let now = (self.deps.clock)();
            // Also when the game turned out to be on disk already: a cancelled game is not "Finished".
            let cancelled = job.cancel.is_cancelled();
            let stopped = stopping() && result.as_ref().is_err_and(broken);
            let Some(running) = inner.running.take() else { return };
            // The partial file of a game that stays.
            let total = running.total;
            // Measured in a folder that may not be the one any more: then `run` measures again.
            let measured = (job.saved_settings == inner.saved_settings).then(|| {
                let there = partial.map(|((done, size), target)| ((done, total.or(size)), target));
                let at = job.saved_settings;
                (running.game.rom.id, Measured { at, there })
            });
            if answered {
                inner.outage = None;
            }
            let (id, switch_to) = (running.game.rom.id, running.switch_to);
            match result {
                _ if cancelled => {
                    // Under the lock: the game must be gone from the disk when it is gone from the queue.
                    let kept = inner.other_games(running.game.rom.id);
                    self.discard(settings, std::slice::from_ref(&running.game.rom), &kept);
                    inner.remove_front(&running.game);
                    inner.counts.cancelled += 1;
                    if running.again {
                        inner.entries.push(QueueEntry::Game(Arc::unwrap_or_clone(running.game)));
                    }
                }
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
                Err(_) if stopped => inner.partials.extend(measured),
                // Listed with settings that are not the current ones any more: ask again.
                Err(Error::NotOnServer) if job.saved_settings != inner.saved_settings => {}
                Err(error) => match problem {
                    // Something was saved or answered meanwhile: just try again.
                    Some(
                        Problem::TokenRejected | Problem::LoginMissing(_) | Problem::RomsRoot(_) | Problem::OtherServer,
                    ) if job.saved_settings != inner.saved_settings => {}
                    Some(Problem::Unreachable) if job.restored_connections != inner.restored_connections => {}
                    Some(problem) => {
                        log::warn!("download queue stopped at rom {}: {error}", running.game.rom.id);
                        if problem == Problem::Unreachable {
                            inner.schedule_ping(now);
                        }
                        if problem == Problem::OtherServer {
                            inner.address.clone_from(&settings.romm_url);
                        }
                        inner.problem = Some(problem);
                        inner.partials.extend(measured);
                    }
                    None => {
                        log::warn!("rom {} failed: {error}", running.game.rom.id);
                        inner.counts.failed += 1;
                        self.finish(&mut inner, running.game, Outcome::Failed(Arc::new(error)));
                    }
                },
            }
            // "Move to top": the game that stopped for it goes behind the first one waiting. That is the chosen
            // one, or what was moved above it since. With the chosen game gone, the stopped one goes on.
            if inner.problem.is_none()
                && switch_to.is_some_and(|chosen| inner.position(chosen).is_some())
                && inner.entries.first().map(QueueEntry::id) == Some(EntryId::Game(id))
                && inner.entries.len() > 1
            {
                inner.entries.swap(0, 1);
            }
            inner.queue_changed();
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

fn token_rejected(error: &Error) -> bool {
    matches!(
        error,
        Error::Http { status: 401 | 403, .. } | Error::InsufficientScope { .. }
    )
}

/// The problem that would hit every game, or `None` if `error` is this game's own. A network error or HTTP 5xx
/// only counts if a ping fails too. `answered` is set when RomM did answer, which ends an outage.
fn problem_of(error: &Error, client: Option<&RommClient>, answered: &mut bool) -> Option<Problem> {
    *answered = token_rejected(error) || matches!(error, Error::Http { status: 404, .. });
    Some(match error {
        _ if token_rejected(error) => Problem::TokenRejected,
        Error::Io { source, .. } if source.kind() == ErrorKind::StorageFull => Problem::DiskFull,
        Error::LoginMissing(missing) => Problem::LoginMissing(*missing),
        Error::OtherServer => Problem::OtherServer,
        Error::RomsRoot(issue) => Problem::RomsRoot(issue.clone()),
        Error::Network(_) | Error::Http { status: 500..600, .. } => match client.map(RommClient::ping) {
            Some(Ok(())) => {
                *answered = true;
                return None;
            }
            Some(Err(error)) if token_rejected(&error) => {
                *answered = true;
                Problem::TokenRejected
            }
            _ => Problem::Unreachable,
        },
        _ => return None,
    })
}

impl Inner {
    /// Called when RomM did not answer: the outage begins now, unless it did before.
    fn schedule_ping(&mut self, now: Duration) {
        let since = *self.outage.get_or_insert(now);
        self.next_ping = now + ping_every(now.saturating_sub(since));
    }

    fn remove_front(&mut self, game: &QueuedGame) {
        if self
            .entries
            .first()
            .is_some_and(|e| e.id() == EntryId::Game(game.rom.id))
        {
            self.entries.remove(0);
        }
    }
}
