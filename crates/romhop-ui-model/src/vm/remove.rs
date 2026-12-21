//! Remove-from-local-library dialog logic (TASK-074).
use romhop_core::Rom;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmTier {
    /// Every game is on the server: one confirm.
    Simple,
    /// At least one game is `!on_server()`: the "I understand this cannot be undone" checkbox gates the button.
    Strong,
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
    /// "Remove 3 games from your local library?" / single game name.
    pub fn title(&self) -> String {
        match self.roms.as_slice() {
            [one] => format!("Remove {} from your local library?", one.name),
            many => format!("Remove {} games from your local library?", many.len()),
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
        let mut line = format!("Removed {n} game{}", if n == 1 { "" } else { "s" });
        if summary.saves_removed > 0 {
            line.push_str(&format!(" and {} save file(s)", summary.saves_removed));
        }
        if !summary.errors.is_empty() {
            line.push_str(&format!(
                "; {} error(s): {}",
                summary.errors.len(),
                summary.errors.join("; ")
            ));
        }
        line
    }
}
