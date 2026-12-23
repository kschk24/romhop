//! Footer download area: everything it shows comes from the queue's `DownloadsState` and the selection.
//!
//! - While games download: games left, percent and speed, over a bar. Unknown size shows bytes so far
//!   and no fraction. "Download (N)" takes Cancel's place while games that are not queued are selected.
//! - Paused or stopped by a problem: the state, with "Resume" or "Try again", or the selection's buttons.
//! - Otherwise: the selection's buttons, then the result of the last run or a hint. The result goes away
//!   when the selection changes or something new is queued.
//! - "Show downloads" opens the queue, "Hide downloads" leaves it; without room it is an icon with that
//!   label as tooltip.
//! - "Remove (N)" counts selected roms that are downloaded; hidden at 0.
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use romhop_core::Rom;
use romhop_core::download_manager::{DownloadsState, EntryId, Halt, Outcome, Phase, Problem, QueueEntry, QueuedGame};

use super::failure;
use crate::events::ActivityKind;
use crate::{human_size, human_speed};

/// Width of one character of the 12 px footer text (JetBrains Mono).
const CHAR_W: f32 = 7.2;
/// The same for the 13 px label of a button.
const BUTTON_CHAR_W: f32 = 7.8;
/// The alert icon before a reason, with its gaps.
const ALERT_W: f32 = 28.;
/// Padding and gap of a button around its label.
const BUTTON_PAD: f32 = 32.;
/// Width of the icon button that stands for "Show downloads", and its gap.
const ICON_BUTTON: f32 = 36.;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FooterAction {
    Download,
    Remove,
    Cancel,
    Resume,
    TryAgain,
    /// Opens or closes the Downloads screen.
    Downloads,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FooterButton {
    pub action: FooterAction,
    pub label: String,
    pub enabled: bool,
}

/// The line over the bar; the numbers beside it come from [`DownloadVm::numbers`].
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub label: String,
    /// `None` when the size is unknown.
    pub fraction: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub text: String,
    /// Shown in the error color, with the alert icon.
    pub error: bool,
}

/// The footer from left to right: `before`, then the progress or the status, then `after`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Footer {
    pub before: Vec<FooterButton>,
    pub progress: Option<Progress>,
    pub status: Option<Status>,
    pub after: Vec<FooterButton>,
}

#[derive(Debug, Default)]
pub struct DownloadVm {
    state: Option<Arc<DownloadsState>>,
    /// The selection changed since the last run ended.
    dismissed: bool,
    /// Games download or wait.
    busy: bool,
    /// The Downloads screen is showing.
    open: bool,
    selected_ids: Vec<i64>,
    downloaded: BTreeSet<i64>,
}

impl DownloadVm {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn apply(&mut self, state: Arc<DownloadsState>) {
        self.busy = state.current.is_some() || games_waiting(&state) > 0;
        if self.busy {
            self.dismissed = false;
        }
        self.state = Some(state);
    }

    /// A game is being downloaded: the speed is worth polling.
    pub fn is_downloading(&self) -> bool {
        self.state.as_ref().is_some_and(|s| s.current.is_some())
    }

    /// Whether the queue is to be asked for once a second. True while a game downloads, or while the Downloads
    /// screen is open and shows a card or a speed history that still moves. A stopped queue sends no events.
    pub fn needs_poll(&self) -> bool {
        self.is_downloading()
            || self.open
                && self.state.as_ref().is_some_and(|s| {
                    s.halt == Halt::InstallingUpdate
                        || front_entry(s).is_some()
                        || s.speed.samples.iter().any(|&sample| sample > 0)
                })
    }

    /// Games download, or the next one is about to: the footer shows the progress row.
    pub fn is_running(&self) -> bool {
        self.state.as_ref().is_some_and(|s| is_running(s))
    }

    pub fn footer(&self) -> Footer {
        let selection = self.selection_buttons();
        let Some(state) = self.state.as_deref() else {
            return self.idle_footer(None, selection);
        };
        if is_running(state) {
            self.running_footer(state, selection)
        } else if let Some(status) = halted_status(state) {
            halted_footer(state, status, selection)
        } else {
            self.idle_footer(Some(state), selection)
        }
    }

    /// The Downloads screen was opened or closed.
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Label of the button that ends the left group of the footer.
    pub fn downloads_label(&self) -> &'static str {
        if self.open { "Hide downloads" } else { "Show downloads" }
    }

    /// There is no room for that label in a footer `content_w` wide: the button shows the list icon.
    pub fn downloads_icon(&self, content_w: f32, compact: bool) -> bool {
        let footer = self.footer();
        let chars = |s: &str| s.chars().count() as f32;
        let text = match (&footer.progress, &footer.status) {
            // The name and the percent are the least the progress can show; a long name is cut.
            (Some(p), _) => (chars(&p.label).min(19.) + 5.) * CHAR_W,
            (None, Some(s)) => chars(&s.text) * CHAR_W + if s.error { ALERT_W } else { 0. },
            (None, None) => 0.,
        };
        let buttons = footer.before.iter().chain(&footer.after);
        let buttons: f32 = buttons.map(|b| button_w(&b.label)).sum();
        text + buttons + button_w(self.downloads_label()) > content_w - status_w(compact) - 8.
    }

    /// The game a "Cancel" click means: the running one, or the front one while the queue is halted.
    pub fn card_game(&self) -> Option<i64> {
        let state = self.state.as_ref()?;
        match &state.current {
            Some(current) => Some(switching_to(state).map_or(current.game.rom.id, |g| g.rom.id)),
            None if state.halt != Halt::None => match front_entry(state)?.id() {
                EntryId::Game(id) => Some(id),
                EntryId::Update => None,
            },
            None => None,
        }
    }

    fn running_footer(&self, state: &DownloadsState, selection: Vec<FooterButton>) -> Footer {
        // During a switch the chosen game is shown, which has nothing to report yet.
        let chosen = switching_to(state);
        let current = state.current.as_ref().filter(|_| chosen.is_none());
        let label = match chosen.or(current.map(|c| &*c.game)) {
            Some(game) => match state.remaining.games {
                0 | 1 => game.rom.name.clone(),
                left => format!("{left} left \u{b7} {}", game.rom.name),
            },
            None => "Starting download\u{2026}".into(),
        };
        let fraction = match current {
            Some(c) if c.phase == Phase::Finishing => Some(1.),
            Some(c) => c
                .total
                .filter(|t| *t > 0)
                .map(|t| (c.done as f64 / t as f64).min(1.) as f32),
            None => Some(0.),
        };
        let phase = current.map(|c| c.phase);
        let cancel = selection
            .into_iter()
            .find(|b| b.action == FooterAction::Download)
            .unwrap_or_else(|| FooterButton {
                action: FooterAction::Cancel,
                label: if phase == Some(Phase::Cancelling) {
                    "Cancelling\u{2026}".into()
                } else {
                    "Cancel".into()
                },
                enabled: !matches!(phase, None | Some(Phase::Cancelling | Phase::Finishing)),
            });
        Footer {
            progress: Some(Progress { label, fraction }),
            after: vec![cancel],
            ..Footer::default()
        }
    }

    fn idle_footer(&self, state: Option<&DownloadsState>, selection: Vec<FooterButton>) -> Footer {
        let queue_empty = state.is_none_or(|s| s.waiting.is_empty() && s.current.is_none());
        let result = state
            .filter(|s| !self.dismissed && games_waiting(s) == 0)
            .and_then(result);
        let status = result.or_else(|| {
            (queue_empty && self.selected_ids.is_empty()).then(|| Status {
                text: "Select games to download".into(),
                error: false,
            })
        });
        Footer {
            before: selection,
            status,
            ..Footer::default()
        }
    }

    /// "Download (N)" and "Remove (N)", as far as the selection has something for them.
    fn selection_buttons(&self) -> Vec<FooterButton> {
        let mut buttons = Vec::new();
        let download = self.download_ids().len();
        if download > 0 {
            buttons.push(button(FooterAction::Download, &format!("Download ({download})")));
        }
        let remove = self.removable_ids().len();
        if remove > 0 {
            buttons.push(button(FooterAction::Remove, &format!("Remove ({remove})")));
        }
        buttons
    }

    /// The numbers right of the progress label, shortened so that both fit into `max_chars`: the speed goes
    /// first. The view cuts the name after that.
    pub fn numbers(&self, max_chars: usize) -> String {
        let Some(state) = self.state.as_deref() else {
            return String::new();
        };
        let current = state.current.as_ref().filter(|c| c.phase != Phase::Connecting);
        let Some(current) = current.filter(|_| switching_to(state).is_none()) else {
            return String::new();
        };
        let label = self.footer().progress.map_or(0, |p| p.label.chars().count());
        let amount = match current.total.filter(|t| *t > 0) {
            // Unpacking: all is there, though the size from the library need not match what was sent.
            Some(_) if current.phase == Phase::Finishing => "100%".into(),
            Some(total) => format!("{}%", (u128::from(current.done) * 100 / u128::from(total)).min(100)),
            None => human_size(current.done),
        };
        let full = format!("{amount} \u{b7} {}", human_speed(state.speed.now as f64));
        if full.chars().count() <= max_chars.saturating_sub(label + 2) {
            full
        } else {
            amount
        }
    }

    /// Characters that fit on the line above the bar, in a footer `content_w` wide. What stands beside it
    /// is the lamp and sync button (glyph only and "Sync" when `compact`) and the footer's buttons.
    pub fn row_chars(&self, content_w: f32, compact: bool) -> usize {
        let buttons: f32 = self.footer().after.iter().map(|b| button_w(&b.label)).sum();
        let downloads = if self.downloads_icon(content_w, compact) {
            ICON_BUTTON
        } else {
            button_w(self.downloads_label())
        };
        ((content_w - status_w(compact) - buttons - downloads - 28.) / CHAR_W).max(0.) as usize
    }

    /// Toast text for a queue restored from an earlier start; a paused one does not resume.
    pub fn restored_message(&self, count: usize) -> Option<String> {
        if self.state.as_ref().is_some_and(|s| s.halt == Halt::Paused) {
            return None;
        }
        let noun = if count == 1 { "download" } else { "downloads" };
        Some(format!("Resumed {count} queued {noun}"))
    }

    /// Library (re)loaded: which rom ids are downloaded.
    pub fn set_downloaded(&mut self, ids: impl IntoIterator<Item = i64>) {
        self.downloaded = ids.into_iter().collect();
    }

    pub fn mark_downloaded(&mut self, id: i64) {
        self.downloaded.insert(id);
    }

    /// Roms removed from the local library.
    pub fn mark_removed(&mut self, ids: &[i64]) {
        for id in ids {
            self.downloaded.remove(id);
        }
    }

    /// Current selection by id.
    pub fn set_selected_ids(&mut self, ids: Vec<i64>) {
        // A selection made during a run does not hide its result.
        if ids != self.selected_ids && !self.busy {
            self.dismissed = true;
        }
        self.selected_ids = ids;
    }

    /// Selected rom ids that are not in the queue yet (what "Download" adds).
    pub fn download_ids(&self) -> Vec<i64> {
        let queued: HashSet<i64> = self
            .state
            .iter()
            .flat_map(|s| {
                let waiting = s.waiting.iter().filter_map(|e| match e.id() {
                    EntryId::Game(id) => Some(id),
                    EntryId::Update => None,
                });
                s.current.iter().map(|c| c.game.rom.id).chain(waiting)
            })
            .collect();
        self.selected_ids
            .iter()
            .copied()
            .filter(|id| !queued.contains(id))
            .collect()
    }

    /// Selected rom ids that are downloaded (the batch Remove targets).
    pub fn removable_ids(&self) -> Vec<i64> {
        self.selected_ids
            .iter()
            .copied()
            .filter(|id| self.downloaded.contains(id))
            .collect()
    }
}

/// The queue entry on the Downloads screen's card while nothing runs. It is the front one while the queue is
/// paused or stopped, and the game about to start between two games.
pub(super) fn front_entry(state: &DownloadsState) -> Option<&QueueEntry> {
    let front = state.waiting.first()?;
    let shown = match state.halt {
        Halt::Paused | Halt::Problem(_) => true,
        Halt::None => front.id() != EntryId::Update,
        Halt::InstallingUpdate => false,
    };
    (state.current.is_none() && shown).then_some(front)
}

/// The game shown in place of the current one, which is stopping to make way for it. Every surface that names
/// the current game asks this first.
pub(super) fn switching_to(state: &DownloadsState) -> Option<&QueuedGame> {
    let current = state.current.as_ref()?;
    match state.waiting.first()? {
        QueueEntry::Game(game)
            if !matches!(current.phase, Phase::Finishing | Phase::Cancelling) && state.chosen == Some(game.rom.id) =>
        {
            Some(game)
        }
        _ => None,
    }
}

/// The activity line of a game that is done with.
pub fn settled_line(rom: &Rom, outcome: &Outcome) -> (ActivityKind, String) {
    let name = &rom.name;
    match outcome {
        Outcome::Downloaded => (ActivityKind::DownloadDone, format!("Downloaded {name}")),
        Outcome::AlreadyLocal => (
            ActivityKind::DownloadDone,
            format!("Already local: {name} \u{2014} mapped for save sync"),
        ),
        Outcome::Failed(error) => (
            ActivityKind::Error,
            format!("Download of {name} failed: {}", failure::download(name, rom.id, error)),
        ),
    }
}

fn button(action: FooterAction, label: &str) -> FooterButton {
    FooterButton {
        action,
        label: label.into(),
        enabled: true,
    }
}

fn button_w(label: &str) -> f32 {
    label.chars().count() as f32 * BUTTON_CHAR_W + BUTTON_PAD
}

/// Room the lamp and sync button take beside the footer's left group.
fn status_w(compact: bool) -> f32 {
    if compact { 120. } else { 282. }
}

fn games_waiting(state: &DownloadsState) -> usize {
    state.waiting.iter().filter(|e| e.id() != EntryId::Update).count()
}

fn is_running(state: &DownloadsState) -> bool {
    match &state.current {
        // A game that is being paused already reads as paused; one that unpacks still shows its progress.
        Some(current) => !(state.halt == Halt::Paused && current.phase == Phase::Pausing),
        None => state.halt == Halt::None && games_waiting(state) > 0,
    }
}

fn halted_status(state: &DownloadsState) -> Option<Status> {
    match &state.halt {
        Halt::Paused => Some(Status {
            text: match state.remaining.games {
                0 => "Paused".into(),
                left => format!("Paused \u{b7} {left} left"),
            },
            error: false,
        }),
        Halt::Problem(problem) => Some(Status {
            text: match problem {
                Problem::Unreachable => "Could not reach RomM",
                Problem::TokenRejected => "RomM rejected the API token",
                Problem::LoginMissing(missing) => failure::login_lacks(*missing),
                Problem::RomsRoot(_) => "ROMs folder cannot be used",
                Problem::DiskFull => "The disk is full",
                Problem::OtherServer => "Queued from another RomM address",
            }
            .into(),
            error: true,
        }),
        Halt::None | Halt::InstallingUpdate => None,
    }
}

fn halted_footer(state: &DownloadsState, status: Status, selection: Vec<FooterButton>) -> Footer {
    let mut after = Vec::new();
    // The selection's buttons take the place of the state's.
    if selection.is_empty() {
        match &state.halt {
            Halt::Paused => after.push(button(FooterAction::Resume, "Resume")),
            Halt::Problem(problem) if *problem != Problem::OtherServer => {
                after.push(button(FooterAction::TryAgain, "Try again"));
            }
            _ => {}
        }
    }
    Footer {
        before: selection,
        status: Some(status),
        after,
        ..Footer::default()
    }
}

/// What the run that just ended did. Nothing but cancelled games reads as "Download cancelled".
fn result(state: &DownloadsState) -> Option<Status> {
    let run = state.run;
    let text = if run.downloaded + run.already_local + run.failed == 0 {
        if run.cancelled == 0 {
            return None;
        }
        "Download cancelled".into()
    } else {
        let mut text = match run.failed {
            0 => format!("{} downloaded", run.downloaded),
            failed => format!("{failed} failed, {} downloaded", run.downloaded),
        };
        if run.already_local > 0 {
            text += &format!(", {} already local", run.already_local);
        }
        text
    };
    Some(Status {
        text,
        error: run.failed > 0,
    })
}
