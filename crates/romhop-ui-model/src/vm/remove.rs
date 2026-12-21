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
        Self { roms, delete_saves: false, understood: false }
    }
    pub fn roms(&self) -> &[Rom] {
        &self.roms
    }
    pub fn tier(&self) -> ConfirmTier {
        todo!("remove-vm")
    }
    /// Games that cannot be re-downloaded (listed in red).
    pub fn local_only(&self) -> Vec<&Rom> {
        todo!("remove-vm")
    }
    /// "Remove 3 games from your local library?" / single game name.
    pub fn title(&self) -> String {
        todo!("remove-vm")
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
        todo!("remove-vm")
    }
    /// Result line for the activity log / toast from a service result (errors listed, no crash).
    pub fn result_line(&self, _summary: &crate::services::RemoveSummary) -> String {
        todo!("remove-vm")
    }
}
