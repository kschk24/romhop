//! Settings view-model (unit download-settings, TASK-072.05). Checklist: Python
//! tests/test_gui_settings_view.py. Form rows come from `romhop_core::config::schema()` grouped by
//! `CATEGORY_ORDER`; values are edited as strings and validated with `config::set_value`.
use romhop_core::config::{FieldSpec, Settings};

/// `FieldSpec` has no `PartialEq`; compare `spec.key`.
#[derive(Debug, Clone)]
pub struct FieldRow {
    pub spec: FieldSpec,
    /// Current value as text (edit if any, else saved value).
    pub value: String,
    pub dirty: bool,
}

/// What Save produces: new settings and, if the token field was filled, the new token.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsApply {
    pub settings: Settings,
    /// `None` = token field blank = keep the stored token.
    pub token: Option<String>,
}

#[derive(Debug)]
pub struct SettingsVm {
    saved: Settings,
    has_token: bool,
    edits: Vec<(String, String)>,
    token_edit: String,
}

impl SettingsVm {
    pub fn new(saved: Settings, has_token: bool) -> Self {
        Self { saved, has_token, edits: Vec::new(), token_edit: String::new() }
    }
    /// `(category, rows)` in `CATEGORY_ORDER`.
    pub fn sections(&self) -> Vec<(&'static str, Vec<FieldRow>)> {
        todo!("settings: sections {:?}", (&self.saved, &self.edits))
    }
    pub fn set_edit(&mut self, key: &str, value: &str) {
        todo!("settings: set_edit {key} {value}")
    }
    /// Masked token field; placeholder says "stored" when `has_token`.
    pub fn set_token_edit(&mut self, token: &str) {
        todo!("settings: set_token_edit {token} {}", self.has_token)
    }
    pub fn token_placeholder(&self) -> &'static str {
        todo!("settings: token_placeholder {}", self.token_edit)
    }
    pub fn is_dirty(&self) -> bool {
        todo!("settings: is_dirty")
    }
    /// Validate every edit; `Err(message)` names the first bad field.
    pub fn apply(&self) -> Result<SettingsApply, String> {
        todo!("settings: apply")
    }
    /// After a successful save: the new baseline, edits cleared.
    pub fn saved(&mut self, settings: Settings, has_token: bool) {
        todo!("settings: saved {settings:?} {has_token}")
    }
    /// Cancel / Esc: discard edits.
    pub fn reset(&mut self) {
        todo!("settings: reset")
    }
    /// Scan button enabled only when `roms_root` is configured (`config::roms_root_configured`).
    pub fn scan_enabled(&self) -> bool {
        todo!("settings: scan_enabled")
    }
}
