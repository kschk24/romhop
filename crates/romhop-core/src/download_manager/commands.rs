//! What the user can do with the queue. Each command changes the state, saves, wakes `run` and returns.
use std::collections::HashSet;
use std::sync::Arc;

use super::{
    DownloadManager, EntryId, Inner, Outcome, Phase, Problem, QueueEntry, QueuedGame, RunCounts, blank, folders, lock,
    same_server,
};
use crate::model::Rom;

impl DownloadManager {
    /// Run `change` on the state; if it says something changed, save, wake `run` and tell the listener.
    fn command(&self, change: impl FnOnce(&mut Inner) -> bool) {
        {
            let mut inner = lock(&self.inner);
            if !change(&mut inner) {
                return;
            }
            self.post_changed(&mut inner);
        }
        self.wake.notify_all();
        self.save();
        self.deliver();
    }

    /// A command that drops games from the queue: `change` returns them, their partial files are deleted.
    fn drop_games(&self, change: impl FnOnce(&mut Inner) -> Option<Vec<Rom>>) {
        // Not under a lock: this reads the settings file.
        let settings = (self.deps.settings)();
        {
            let _files = lock(&self.files);
            let (dropped, kept) = {
                let mut inner = lock(&self.inner);
                let Some(dropped) = change(&mut inner) else {
                    return;
                };
                inner.drops += 1;
                self.post_changed(&mut inner);
                // No id is left out: what was dropped is gone already.
                (dropped, inner.other_games(0))
            };
            self.discard(&settings, &dropped, &kept);
        }
        self.wake.notify_all();
        self.save();
        self.deliver();
    }

    pub fn add(&self, roms: Vec<Rom>) {
        let server = (self.deps.settings)().romm_url;
        self.command(|inner| inner.add(roms.into_iter().map(|rom| game(&server, rom))));
    }

    /// Queue the app update; there is only one row.
    pub fn add_update(&self, version: Option<String>) {
        self.command(|inner| {
            if inner.installing || inner.position(EntryId::Update).is_some() {
                return false;
            }
            if inner.entries.is_empty() {
                inner.counts = RunCounts::default();
            }
            inner.entries.push(QueueEntry::Update { version });
            inner.queue_changed();
            true
        });
    }

    /// The update did not restart the app: the games below it go on.
    pub fn continue_after_update(&self) {
        self.command(|inner| std::mem::take(&mut inner.installing));
    }

    /// Put `entry` before `before`, at the end with `None`. Naming the neighbor stays right when the queue
    /// changed during a drag.
    pub fn move_before(&self, entry: EntryId, before: Option<EntryId>) {
        let server = (self.deps.settings)().romm_url;
        self.command(|inner| {
            if before == Some(entry) {
                return false;
            }
            let fixed = inner.fixed();
            let Some(from) = inner.position(entry).filter(|i| *i >= fixed) else {
                return false;
            };
            if before.is_some_and(|b| inner.position(b).is_none()) {
                return false;
            }
            let moved = inner.entries.remove(from);
            let to = match before.and_then(|b| inner.position(b)) {
                Some(to) => to.max(fixed),
                None => inner.entries.len(),
            };
            inner.entries.insert(to, moved);
            let cleared = inner.clear_other_server(&server);
            inner.queue_changed();
            cleared || to != from
        });
    }

    /// The game `entry` takes the card and runs at once.
    /// The running game stops as with a pause and goes on right after it. While it is being unpacked or cancelled, it
    /// is left to finish.
    /// A paused or stopped queue stays so, with `entry` in front. The update row has no such command.
    pub fn move_to_top(&self, entry: EntryId) {
        let server = (self.deps.settings)().romm_url;
        self.command(|inner| {
            let fixed = inner.fixed();
            let Some(from) = inner
                .position(entry)
                .filter(|i| *i >= fixed && entry != EntryId::Update)
            else {
                return false;
            };
            // Behind the running game, which stays in front until it has stopped: see `settle`.
            inner.entries[fixed..=from].rotate_right(1);
            let mut changed = from > fixed;
            changed |= inner.clear_other_server(&server);
            let paused = inner.paused;
            if let Some(running) = inner.running.as_mut()
                && running.switch_to != Some(entry)
            {
                running.switch_to = Some(entry);
                // A pause on its way stays one. Unpacking and cancelling finish first.
                if !paused && !matches!(running.phase, Phase::Finishing | Phase::Cancelling) {
                    running.pause.cancel();
                    running.phase = Phase::Switching;
                }
                changed = true;
            }
            if changed {
                inner.queue_changed();
            }
            changed
        });
    }

    /// The running game stays; see [`cancel_current`](Self::cancel_current).
    pub fn remove(&self, entry: EntryId) {
        {
            let inner = lock(&self.inner);
            let fixed = inner.fixed();
            if inner.position(entry).is_none_or(|i| i < fixed) {
                return;
            }
        }
        self.drop_games(|inner| {
            let fixed = inner.fixed();
            let from = inner.position(entry).filter(|i| *i >= fixed)?;
            let removed = inner.entries.remove(from);
            inner.queue_changed();
            Some(games([removed]))
        });
    }

    /// "Clear queue": everything but the card's game.
    pub fn remove_waiting(&self) {
        self.drop_games(|inner| {
            // While the update installs, the card shows no game of the queue.
            let keep = usize::from(!inner.installing);
            if inner.entries.len() <= keep {
                return None;
            }
            let removed: Vec<_> = inner.entries.drain(keep..).collect();
            inner.queue_changed();
            Some(games(removed))
        });
    }

    /// Stop the running game, drop it and its partial file, and go on. No effect once all bytes are there.
    /// While the queue is halted it drops the front game, which the card shows then. `rom_id` is the game the
    /// user saw: when it is neither of those any more, nothing happens.
    pub fn cancel_current(&self, rom_id: i64) {
        let stopped = {
            let inner = lock(&self.inner);
            inner.running.is_none() && inner.halted()
        };
        if stopped {
            self.drop_games(|inner| {
                let front = inner.entries.first().map(QueueEntry::id);
                if inner.running.is_some() || !inner.halted() || front != Some(EntryId::Game(rom_id)) {
                    return None;
                }
                let removed = games([inner.entries.remove(0)]);
                inner.counts.cancelled += removed.len();
                inner.queue_changed();
                Some(removed)
            });
            return;
        }
        self.command(|inner| {
            let Some(running) = inner
                .running
                .as_mut()
                .filter(|r| r.game.rom.id == rom_id && r.phase != Phase::Finishing)
            else {
                return false;
            };
            running.cancel.cancel();
            running.again = false;
            running.phase = Phase::Cancelling;
            true
        });
    }

    /// Stop the running game and keep what is there. Once all bytes are there it finishes first.
    pub fn pause(&self) {
        self.command(|inner| {
            if inner.paused || inner.entries.is_empty() {
                return false;
            }
            inner.paused = true;
            if let Some(running) = inner.running.as_mut()
                && !matches!(running.phase, Phase::Finishing | Phase::Cancelling)
            {
                running.pause.cancel();
                running.phase = Phase::Pausing;
            }
            true
        });
    }

    pub fn resume(&self) {
        self.command(|inner| std::mem::take(&mut inner.paused));
    }

    /// "Try again" on a stopped queue. Games of another address need an answer instead.
    pub fn retry_problem(&self) {
        self.command(|inner| inner.problem != Some(Problem::OtherServer) && inner.problem.take().is_some());
    }

    /// RomM answered somebody.
    pub fn connection_restored(&self) {
        self.command(|inner| {
            inner.restored_connections += 1;
            inner.outage = None;
            inner.problem.take_if(|p| *p == Problem::Unreachable).is_some()
        });
    }

    pub fn settings_changed(&self) {
        let folders = folders(&(self.deps.settings)());
        self.command(|inner| {
            inner.saved_settings += 1;
            // Another server or token may list what was missing.
            inner.unlisted.clear();
            // What was measured stays until measured again, unless it was in other folders.
            let moved = inner.folders != folders;
            inner.folders = folders;
            let measured = moved && !inner.partials.is_empty();
            if moved {
                inner.partials.clear();
                inner.partials_list = None;
            }
            inner.unmeasured = true;
            // `run` stops again if the address still differs.
            let cleared = inner.problem.take_if(|p| {
                matches!(
                    p,
                    Problem::TokenRejected | Problem::LoginMissing(_) | Problem::RomsRoot(_) | Problem::OtherServer
                )
            });
            measured || cleared.is_some()
        });
    }

    /// "Continue": the games of another address are taken to be on the current one.
    pub fn accept_server(&self) {
        let server = (self.deps.settings)().romm_url;
        if blank(&server) {
            return;
        }
        self.command(|inner| {
            inner.unlisted.clear();
            let mut changed = inner.problem.take_if(|p| *p == Problem::OtherServer).is_some();
            for entry in &mut inner.entries {
                if let QueueEntry::Game(game) = entry
                    && game.server != server
                {
                    game.server.clone_from(&server);
                    changed = true;
                }
            }
            if let Some(running) = inner.running.as_mut() {
                Arc::make_mut(&mut running.game).server.clone_from(&server);
            }
            inner.queue_changed();
            changed
        });
    }

    /// "Remove all": drops the games of another address.
    pub fn remove_other_server(&self) {
        let server = (self.deps.settings)().romm_url;
        if blank(&server) {
            return;
        }
        self.drop_games(|inner| {
            let fixed = inner.fixed();
            let other = |e: &QueueEntry| matches!(e, QueueEntry::Game(g) if !same_server(&g.server, &server));
            if !inner.entries.iter().skip(fixed).any(other) {
                return None;
            }
            let kept = inner.entries.split_off(fixed);
            let (removed, kept): (Vec<_>, Vec<_>) = kept.into_iter().partition(other);
            inner.entries.extend(kept);
            inner.problem.take_if(|p| *p == Problem::OtherServer);
            inner.queue_changed();
            Some(games(removed))
        });
    }

    /// "Try again" on a failed row: the game goes to the end of the queue.
    pub fn retry(&self, rom_id: i64) {
        self.command(|inner| {
            let failed = inner
                .finished
                .iter()
                .find(|f| f.game.rom.id == rom_id && matches!(f.outcome, Outcome::Failed(_)));
            match failed.map(|f| Arc::clone(&f.game)) {
                Some(game) => inner.add([Arc::unwrap_or_clone(game)]),
                None => false,
            }
        });
    }

    /// Removes the rows only.
    pub fn clear_finished(&self) {
        {
            let mut inner = lock(&self.inner);
            if inner.finished.is_empty() {
                return;
            }
            inner.finished.clear();
            inner.finished_list = None;
            self.post_changed(&mut inner);
        }
        self.deliver();
    }
}

fn game(server: &str, rom: Rom) -> QueuedGame {
    QueuedGame {
        server: server.to_owned(),
        rom,
        needs_lookup: false,
    }
}

fn games(entries: impl IntoIterator<Item = QueueEntry>) -> Vec<Rom> {
    entries
        .into_iter()
        .filter_map(|e| match e {
            QueueEntry::Game(game) => Some(game.rom),
            QueueEntry::Update { .. } => None,
        })
        .collect()
}

impl Inner {
    /// Append the games that are not queued yet. Their failed rows go.
    fn add(&mut self, games: impl IntoIterator<Item = QueuedGame>) -> bool {
        let empty = self.entries.is_empty();
        let mut queued: HashSet<EntryId> = self.entries.iter().map(QueueEntry::id).collect();
        let mut wanted = HashSet::new();
        let mut changed = false;
        for game in games {
            let id = game.rom.id;
            wanted.insert(id);
            if queued.insert(EntryId::Game(id)) {
                self.entries.push(QueueEntry::Game(game));
                changed = true;
            } else if let Some(running) = self.running.as_mut()
                && running.game.rom.id == id
                && running.cancel.is_cancelled()
            {
                running.again = true;
                changed = true;
            }
        }
        let rows = self.finished.len();
        self.finished
            .retain(|f| !(matches!(f.outcome, Outcome::Failed(_)) && wanted.contains(&f.game.rom.id)));
        if self.finished.len() != rows {
            self.finished_list = None;
            changed = true;
        }
        if changed {
            self.queue_changed();
            if empty {
                self.counts = RunCounts::default();
            }
        }
        changed
    }
}
