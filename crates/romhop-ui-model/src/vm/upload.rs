//! Upload dialog view-model (spec §12.1, §12.2), and what it shares with the scan result dialog:
//! the running [`Batch`], the list cursor and the dialog sizes.
//! The platform filter filters the list fully (TASK-063); "Select all" and "Clear" act on visible rows only.
use crate::events::UploadEvent;
use crate::human_size;
use crate::services::UploadCandidate;
use crate::vm::menu::Move;
use crate::vm::selection::RangeSelection;

pub const DIALOG_W: f32 = 640.;
pub const DIALOG_H: f32 = 520.;
pub const FILTER_W: f32 = 176.;
pub const ROW_H: f32 = 28.;
/// Space the dialog host leaves above and below a dialog, together.
const HOST_MARGIN: f32 = 120.;
/// Padding, border, title, gaps and footer of a dialog frame.
const CHROME: f32 = 132.;

/// Height of a dialog's list, so that a dialog `dialog_h` high is filled and only the list scrolls.
/// `other` is what the body shows above and below the list.
pub fn list_height(dialog_h: f32, window_h: f32, other: f32) -> f32 {
    (dialog_h.min(window_h - HOST_MARGIN) - CHROME - other).max(3. * ROW_H)
}

/// "1 game", "2 games".
pub fn games(n: usize) -> String {
    format!("{n} game{}", if n == 1 { "" } else { "s" })
}

/// The main button: "Upload 2 games", or "Upload" (disabled) with nothing checked.
pub fn upload_label(checked: usize) -> String {
    match checked {
        0 => "Upload".into(),
        n => format!("Upload {}", games(n)),
    }
}

pub fn selected_label(n: usize) -> String {
    format!("{n} selected")
}

/// Where the list cursor goes; the ends do not wrap.
pub fn list_step(cursor: usize, len: usize, dir: Move) -> usize {
    let last = len.saturating_sub(1);
    match dir {
        Move::Up => cursor.saturating_sub(1).min(last),
        Move::Down => (cursor + 1).min(last),
        Move::Home => 0,
        Move::End => last,
    }
}

/// "1.2 / 4.0 MB"; the unit is written once when both sides share it.
pub fn sizes(sent: u64, total: u64) -> String {
    let (a, b) = (human_size(sent), human_size(total));
    let a = match (a.split_once(' '), b.split_once(' ')) {
        (Some((value, unit)), Some((_, other))) if unit == other => value.to_owned(),
        _ => a,
    };
    format!("{a} / {b}")
}

/// "1.2 / 4.0 MB · 30%".
pub fn amounts(sent: u64, total: u64) -> String {
    let pct = (sent * 100).checked_div(total).unwrap_or(100);
    format!("{} \u{b7} {pct}%", sizes(sent, total))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Error,
    Dim,
}

/// The line a batch leaves behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub tone: Tone,
    pub text: String,
    /// The last error, for a batch with failed games.
    pub reason: Option<String>,
}

/// The progress bar and the two texts above it.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    /// "1/2 Moss Runner".
    pub label: String,
    /// "1.2 / 4.0 MB · 30%", empty before the first bytes.
    pub amounts: String,
    /// 0..=1 of the current game.
    pub fraction: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Running,
    Stopping,
    Finished,
    Stopped,
}

/// One upload batch, fed by [`UploadEvent`]s. A game counts as uploaded when a non-error message
/// arrives while it is the current item (the upload path reports every item that way).
#[derive(Debug, Default)]
pub struct Batch {
    phase: Phase,
    /// Game names in the order they were requested, each with "uploaded".
    requested: Vec<(String, bool)>,
    /// Games before this one have had their turn.
    next: usize,
    current: Option<usize>,
    position: Option<(usize, usize)>,
    name: String,
    bytes: Option<(u64, u64)>,
    reason: Option<String>,
    log: Vec<String>,
}

impl Batch {
    pub fn start(&mut self, names: Vec<String>) {
        *self = Self {
            phase: Phase::Running,
            requested: names.into_iter().map(|n| (n, false)).collect(),
            ..Self::default()
        };
    }

    /// "Stop upload" was pressed: the running request ends first.
    pub fn stop(&mut self) {
        if self.phase == Phase::Running {
            self.phase = Phase::Stopping;
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// No second batch can start, and the rows are locked.
    pub fn is_running(&self) -> bool {
        matches!(self.phase, Phase::Running | Phase::Stopping)
    }

    fn uploaded(&self) -> usize {
        self.requested.iter().filter(|r| r.1).count()
    }

    /// Returns the index (into the started names) of a game that has just been uploaded.
    pub fn apply(&mut self, event: &UploadEvent) -> Option<usize> {
        if !self.is_running() {
            // The service's error can arrive after its `BatchFinished`.
            if let UploadEvent::Message {
                is_error: true,
                message,
            } = event
                && self.failed() > 0
            {
                self.reason = Some(message.clone());
            }
            return None;
        }
        match event {
            UploadEvent::BatchStarted { .. } => {}
            UploadEvent::ItemStarted {
                index,
                total,
                game_name,
            } => {
                self.current = (self.next..self.requested.len()).find(|i| self.requested[*i].0 == *game_name);
                self.next = self.current.map_or(self.next, |i| i + 1);
                self.position = Some((*index, *total));
                self.name = game_name.clone();
                self.bytes = None;
            }
            UploadEvent::Progress { sent, total, .. } => self.bytes = Some((*sent, *total)),
            UploadEvent::Message { is_error, message } => {
                self.log.push(message.clone());
                if *is_error {
                    self.reason = Some(message.clone());
                    self.current = None;
                } else if let Some(i) = self.current.take() {
                    self.requested[i].1 = true;
                    return Some(i);
                }
            }
            UploadEvent::BatchFinished { cancelled } => {
                self.phase = if *cancelled { Phase::Stopped } else { Phase::Finished };
                self.current = None;
            }
        }
        None
    }

    fn failed(&self) -> usize {
        match self.phase {
            Phase::Finished => self.requested.len() - self.uploaded(),
            _ => 0,
        }
    }

    /// `Some` while running or stopping.
    pub fn progress(&self) -> Option<Progress> {
        if !self.is_running() {
            return None;
        }
        let label = match self.position {
            Some((i, n)) => format!("{i}/{n} {}", self.name),
            None => "Starting upload\u{2026}".into(),
        };
        let (sent, total) = self.bytes.unwrap_or_default();
        Some(Progress {
            label,
            amounts: self.bytes.map(|(s, t)| amounts(s, t)).unwrap_or_default(),
            fraction: if total == 0 {
                0.
            } else {
                (sent as f64 / total as f64).min(1.) as f32
            },
        })
    }

    /// `Some` once the batch ended.
    pub fn outcome(&self) -> Option<Outcome> {
        let line = |tone, text: String, reason| Some(Outcome { tone, text, reason });
        match self.phase {
            Phase::Stopped => line(Tone::Dim, "Upload stopped".into(), None),
            Phase::Finished => match self.failed() {
                0 => line(Tone::Ok, format!("{} uploaded", games(self.uploaded())), None),
                n => line(
                    Tone::Error,
                    format!("{n} failed, {} uploaded", self.uploaded()),
                    self.reason.clone(),
                ),
            },
            _ => None,
        }
    }

    /// The last two messages.
    pub fn log_tail(&self) -> &[String] {
        &self.log[self.log.len().saturating_sub(2)..]
    }
}

/// What the dialog shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    Loading,
    /// "Local games not loaded: <reason>".
    NotLoaded(String),
    /// "Nothing to upload" and this line.
    Nothing(&'static str),
    List,
}

#[derive(Debug, Default)]
pub struct UploadVm {
    candidates: Vec<UploadCandidate>,
    checked: RangeSelection<usize>,
    platform: Option<String>,
    batch: Batch,
    /// Candidate index of every game in the batch.
    order: Vec<usize>,
    /// Row of the list cursor, within the visible rows.
    cursor: usize,
    loaded: bool,
    load_error: Option<String>,
    no_local_games: bool,
    interrupted: bool,
}

impl UploadVm {
    pub fn new(candidates: Vec<UploadCandidate>) -> Self {
        let mut vm = Self::default();
        vm.load(Ok(candidates), false, false);
        vm
    }

    /// The answer of the service. `interrupted`: the last session crashed. `no_local_games`: the
    /// ROMs folder holds no game at all.
    pub fn load(&mut self, result: Result<Vec<UploadCandidate>, String>, interrupted: bool, no_local_games: bool) {
        match result {
            Ok(candidates) => self.candidates = candidates,
            Err(reason) => self.load_error = Some(reason),
        }
        self.interrupted = interrupted;
        self.no_local_games = no_local_games;
        self.loaded = true;
    }

    pub fn body(&self) -> Body {
        if !self.loaded {
            Body::Loading
        } else if let Some(e) = &self.load_error {
            Body::NotLoaded(format!("Local games not loaded: {e}"))
        } else if self.candidates.is_empty() && self.no_local_games {
            Body::Nothing("No games found in your ROMs folder.")
        } else if self.candidates.is_empty()
            || (self.batch.phase() == Phase::Idle && self.candidates.iter().all(|c| c.already_uploaded))
        {
            Body::Nothing("Every local game is already in RomM.")
        } else {
            Body::List
        }
    }

    /// The warning about an interrupted upload, until a new one starts.
    pub fn notice(&self) -> Option<&'static str> {
        (self.interrupted && self.batch.phase() == Phase::Idle)
            .then_some("The last upload was interrupted. Select the games again to continue.")
    }

    pub fn batch(&self) -> &Batch {
        &self.batch
    }

    /// `(slug, display name)` distinct, sorted by name.
    pub fn platforms(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for c in &self.candidates {
            if !out.iter().any(|(slug, _)| *slug == c.platform_slug) {
                out.push((c.platform_slug.clone(), c.platform_name.clone()));
            }
        }
        out.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()).then(a.0.cmp(&b.0)));
        out
    }

    pub fn set_platform(&mut self, slug: Option<String>) {
        self.platform = slug;
        self.cursor = 0;
    }

    /// Active filter: `None` = all platforms.
    pub fn platform(&self) -> Option<&str> {
        self.platform.as_deref()
    }

    /// Indices into the candidate list, filtered.
    pub fn visible(&self) -> Vec<usize> {
        self.candidates
            .iter()
            .enumerate()
            .filter(|(_, c)| self.platform.as_ref().is_none_or(|slug| *slug == c.platform_slug))
            .map(|(i, _)| i)
            .collect()
    }

    pub fn candidate(&self, index: usize) -> &UploadCandidate {
        &self.candidates[index]
    }

    /// Right column of a row: the platform, or "In RomM" (such a row is disabled).
    pub fn row_note(&self, index: usize) -> &str {
        let c = &self.candidates[index];
        if c.already_uploaded {
            "In RomM"
        } else {
            &c.platform_name
        }
    }

    pub fn row_disabled(&self, index: usize) -> bool {
        self.batch.is_running() || self.candidates[index].already_uploaded
    }

    pub fn is_checked(&self, index: usize) -> bool {
        self.checked.contains(&index)
    }

    /// Checkbox click; with `shift` checks/unchecks the visible range from the last plain click.
    pub fn click(&mut self, index: usize, shift: bool) {
        if self.row_disabled(index) {
            return;
        }
        if let Some(row) = self.visible().iter().position(|i| *i == index) {
            self.cursor = row;
        }
        let order = self.visible();
        let candidates = &self.candidates;
        self.checked
            .click(index, shift, &order, |i| candidates[*i].already_uploaded);
    }

    /// Shift key went up: the next shift-click starts a new range.
    pub fn shift_released(&mut self) {
        self.checked.shift_released();
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn move_cursor(&mut self, dir: Move) {
        self.cursor = list_step(self.cursor, self.visible().len(), dir);
    }

    /// Space (with `shift`: a range) on the cursor row.
    pub fn toggle_cursor(&mut self, shift: bool) {
        if let Some(i) = self.visible().get(self.cursor) {
            self.click(*i, shift);
        }
    }

    /// Only visible rows change; already-uploaded rows never get checked.
    pub fn set_all_visible(&mut self, checked: bool) {
        for i in self.visible() {
            if !self.row_disabled(i) {
                self.checked.set(i, checked);
            }
        }
    }

    pub fn can_select_all(&self) -> bool {
        self.visible().iter().any(|i| !self.row_disabled(*i))
    }

    pub fn can_clear(&self) -> bool {
        !self.batch.is_running() && self.visible().iter().any(|i| self.is_checked(*i))
    }

    /// Every checked candidate, in list order, regardless of the current filter.
    pub fn checked(&self) -> Vec<UploadCandidate> {
        self.checked_indices()
            .iter()
            .map(|i| self.candidates[*i].clone())
            .collect()
    }

    fn checked_indices(&self) -> Vec<usize> {
        (0..self.candidates.len())
            .filter(|i| self.checked.contains(i) && !self.candidates[*i].already_uploaded)
            .collect()
    }

    pub fn can_start(&self) -> bool {
        !self.batch.is_running() && !self.checked_indices().is_empty()
    }

    /// Starts the batch: the games to hand to the service, `None` when nothing may start.
    pub fn start(&mut self) -> Option<Vec<UploadCandidate>> {
        if !self.can_start() {
            return None;
        }
        self.order = self.checked_indices();
        let games = self.checked();
        self.batch.start(games.iter().map(|g| g.game_name.clone()).collect());
        Some(games)
    }

    pub fn stop(&mut self) {
        self.batch.stop();
    }

    /// An uploaded game turns into "In RomM" and loses its check; the others stay checked.
    pub fn apply(&mut self, event: &UploadEvent) {
        if let Some(i) = self.batch.apply(event).map(|k| self.order[k]) {
            self.candidates[i].already_uploaded = true;
            self.checked.set(i, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(name: &str, slug: &str, uploaded: bool) -> UploadCandidate {
        UploadCandidate {
            game_name: name.into(),
            platform_slug: slug.into(),
            platform_name: slug.to_uppercase(),
            already_uploaded: uploaded,
        }
    }

    #[test]
    fn shift_click_checks_visible_range_skipping_uploaded() {
        let mut vm = UploadVm::new(vec![
            cand("a", "gb", false),
            cand("b", "gb", true),
            cand("c", "gb", false),
            cand("d", "gb", false),
        ]);
        vm.click(0, false);
        vm.click(3, true);
        assert!(vm.is_checked(0) && vm.is_checked(2) && vm.is_checked(3));
        assert!(!vm.is_checked(1));
    }

    #[test]
    fn range_respects_platform_filter() {
        let mut vm = UploadVm::new(vec![
            cand("a", "gb", false),
            cand("b", "nes", false),
            cand("c", "gb", false),
        ]);
        vm.set_platform(Some("gb".into()));
        vm.click(0, false);
        vm.click(2, true);
        assert!(vm.is_checked(0) && vm.is_checked(2));
        assert!(!vm.is_checked(1));
    }
}
