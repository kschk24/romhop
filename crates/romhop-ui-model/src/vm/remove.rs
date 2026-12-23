//! Remove-from-local-library dialog logic.
use romhop_core::Rom;
use romhop_core::model::counted;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmTier {
    /// Every game is on the server: one confirm.
    Simple,
    /// At least one game is `!on_server()`: the "I understand this cannot be undone" checkbox gates the button.
    Strong,
}

/// What the dialog does after the service came back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoveOutcome {
    /// Everything went: close.
    Done,
    /// Nothing was removed: stay open, the user may try again.
    Nothing(String),
    /// Some were removed: stay open with only "Close".
    Partial(String),
}

pub fn outcome(summary: &crate::services::RemoveSummary) -> RemoveOutcome {
    if summary.errors.is_empty() {
        return RemoveOutcome::Done;
    }
    let reasons = summary.errors.join("; ");
    match summary.games_removed {
        0 => RemoveOutcome::Nothing(format!("Not removed: {reasons}")),
        n => RemoveOutcome::Partial(format!("{n} removed. Not removed: {reasons}")),
    }
}

#[derive(Debug)]
pub struct RemoveVm {
    roms: Vec<Rom>,
    delete_saves: bool,
    understood: bool,
}

impl RemoveVm {
    pub fn new(roms: Vec<Rom>) -> Self {
        Self {
            roms,
            delete_saves: false,
            understood: false,
        }
    }
    pub fn roms(&self) -> &[Rom] {
        &self.roms
    }
    pub fn tier(&self) -> ConfirmTier {
        if self.roms.iter().any(|r| !r.on_server()) {
            ConfirmTier::Strong
        } else {
            ConfirmTier::Simple
        }
    }
    /// Games that cannot be re-downloaded (listed in red).
    pub fn local_only(&self) -> Vec<&Rom> {
        self.roms.iter().filter(|r| !r.on_server()).collect()
    }
    /// "Remove 3 games from this device?" / single game name.
    pub fn title(&self) -> String {
        match self.roms.as_slice() {
            [one] => format!("Remove {} from this device?", one.name),
            many => format!("Remove {} games from this device?", many.len()),
        }
    }
    /// The plain explanation, when every game can be downloaded again.
    pub fn message(&self) -> Option<&'static str> {
        (self.tier() == ConfirmTier::Simple).then_some(match self.roms.len() {
            1 => "This deletes the game files. You can download the game again from RomM.",
            _ => "This deletes the game files. You can download the games again from RomM.",
        })
    }
    /// The alert when some games exist only on this device.
    pub fn warning(&self) -> Option<String> {
        let only = self.local_only().len();
        match (only, self.roms.len()) {
            (0, _) => None,
            (_, 1) => Some("This game is not in RomM. You cannot download it again.".into()),
            (1, _) => Some("1 of them is not in RomM. You cannot download it again:".into()),
            (n, _) => Some(format!("{n} of them are not in RomM. You cannot download them again:")),
        }
    }
    /// Names under the alert; a single game is already named by the title.
    pub fn listed(&self) -> Vec<&Rom> {
        if self.roms.len() == 1 {
            Vec::new()
        } else {
            self.local_only()
        }
    }
    /// Label of the danger button.
    pub fn button_label(&self) -> String {
        match self.roms.len() {
            1 => "Remove game".into(),
            n => format!("Remove {n} games"),
        }
    }
    pub fn delete_saves(&self) -> bool {
        self.delete_saves
    }
    /// Opt-in, default off.
    pub fn set_delete_saves(&mut self, on: bool) {
        self.delete_saves = on;
    }
    pub fn understood(&self) -> bool {
        self.understood
    }
    pub fn set_understood(&mut self, on: bool) {
        self.understood = on;
    }
    /// Simple tier: always; Strong tier: only once `understood`.
    pub fn can_confirm(&self) -> bool {
        self.tier() == ConfirmTier::Simple || self.understood
    }
    /// Result line for the activity log / toast from a service result (errors listed, no crash).
    pub fn result_line(&self, summary: &crate::services::RemoveSummary) -> String {
        let n = summary.games_removed;
        let mut line = format!("Removed {}", counted(n, "game"));
        if summary.saves_removed > 0 {
            line.push_str(&format!(" and {}", counted(summary.saves_removed, "savegame")));
        }
        if summary.saves_kept > 0 {
            line.push_str(&format!(
                "; kept {} that may belong to another game",
                counted(summary.saves_kept, "savegame")
            ));
        }
        if !summary.errors.is_empty() {
            line.push_str(&format!(
                "; {}: {}",
                counted(summary.errors.len(), "error"),
                summary.errors.join("; ")
            ));
        }
        line
    }
}
