//! Settings view-model (unit download-settings, TASK-072.05). Checklist: Python
//! tests/test_gui_settings_view.py. Form rows come from `romhop_core::config::schema()` grouped by
//! `CATEGORY_ORDER`; values are edited as strings and validated with `config::set_value`.
//!
//! Rules:
//! - One section per category, in `CATEGORY_ORDER`; rows in schema order.
//! - The token is not a schema field: masked, always blank, blank save = keep the stored token,
//!   a filled field is trimmed and returned as `SettingsApply::token` (keyring only, never the ini).
//! - Save keeps fields the form does not show (platform/core overrides, theme).
//! - Cancel / Esc discards edits; `saved` makes the new settings the baseline.
//! - Search filters rows by label, case-insensitive; empty query shows all.
use romhop_core::config::{self, CATEGORY_ORDER, FieldSpec, Settings};

/// Python `TOKEN_LABEL`: label of the hand-added keyring row in the "connection" section.
pub const TOKEN_LABEL: &str = "API token";
/// Section the token row belongs to.
pub const TOKEN_CATEGORY: &str = "connection";

/// Python `CATEGORY_LABELS`.
pub fn category_label(category: &str) -> &'static str {
    match category {
        "connection" => "Connection",
        "paths" => "Paths",
        "behavior" => "Behavior",
        _ => "Other",
    }
}

/// A field's saved value as form text. Bools "true"/"false", floats keep ".0", empty paths "".
pub fn field_text(s: &Settings, key: &str) -> String {
    let b = |v: bool| if v { "true" } else { "false" }.to_string();
    let p = |v: &std::path::Path| {
        let t = v.to_string_lossy();
        if t == "." {
            String::new()
        } else {
            t.into_owned()
        }
    };
    match key {
        "romm_url" => s.romm_url.clone(),
        "roms_root" => p(&s.roms_root),
        "saves_dir" => p(&s.saves_dir),
        "states_dir" => p(&s.states_dir),
        "sort_saves_by_core" => b(s.sort_saves_by_core),
        "sort_states_by_core" => b(s.sort_states_by_core),
        "sync_enabled" => b(s.sync_enabled),
        "start_on_login" => b(s.start_on_login),
        "auto_update_check" => b(s.auto_update_check),
        "update_include_prereleases" => b(s.update_include_prereleases),
        "debug_logging" => b(s.debug_logging),
        "desktop_notifications" => b(s.desktop_notifications),
        "theme_mode" => s.theme_mode.clone(),
        "sync_delay_seconds" => format!("{:?}", s.sync_delay_seconds),
        "download_rate_limit_kbps" => s.download_rate_limit_kbps.to_string(),
        "scan_timeout_seconds" => s.scan_timeout_seconds.to_string(),
        "upload_chunk_size_mb" => s.upload_chunk_size_mb.to_string(),
        _ => String::new(),
    }
}

/// Case-insensitive label search; empty query matches everything.
pub fn label_matches(label: &str, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || label.to_lowercase().contains(&q)
}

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
    scanning: bool,
}

impl Default for SettingsVm {
    /// Default settings, no token: what the form shows until the real load arrives.
    fn default() -> Self {
        Self::new(config::default_settings(), false)
    }
}

/// Non-blocking save warning when `roms_root` is set but unusable (Python "ROMs folder unusable").
/// Touches the filesystem: call it off the UI thread.
pub fn roms_root_warning(settings: &Settings) -> Option<String> {
    if !config::roms_root_configured(settings) {
        return None;
    }
    config::roms_root_problem(&settings.roms_root)
}

impl SettingsVm {
    pub fn new(saved: Settings, has_token: bool) -> Self {
        Self {
            saved,
            has_token,
            edits: Vec::new(),
            token_edit: String::new(),
            scanning: false,
        }
    }
    /// The baseline (last saved) settings.
    pub fn saved_settings(&self) -> &Settings {
        &self.saved
    }
    fn edit_for(&self, key: &str) -> Option<&str> {
        self.edits
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
    /// Current text of one field (edit if any, else saved value).
    pub fn value(&self, key: &str) -> String {
        self.edit_for(key)
            .map(str::to_string)
            .unwrap_or_else(|| field_text(&self.saved, key))
    }
    /// `(category, rows)` in `CATEGORY_ORDER`.
    pub fn sections(&self) -> Vec<(&'static str, Vec<FieldRow>)> {
        CATEGORY_ORDER
            .iter()
            .map(|cat| {
                let rows = config::schema()
                    .iter()
                    .filter(|f| f.category == *cat)
                    .map(|f| FieldRow {
                        spec: *f,
                        value: self.value(f.key),
                        dirty: self.edit_for(f.key).is_some(),
                    })
                    .collect();
                (*cat, rows)
            })
            .collect()
    }
    /// `sections` with rows not matching `query` removed and empty sections dropped. A section that
    /// only keeps the token row (see [`Self::token_visible`]) stays, with no schema rows.
    pub fn filtered_sections(&self, query: &str) -> Vec<(&'static str, Vec<FieldRow>)> {
        self.sections()
            .into_iter()
            .map(|(cat, rows)| {
                (
                    cat,
                    rows.into_iter()
                        .filter(|r| label_matches(r.spec.label, query))
                        .collect::<Vec<_>>(),
                )
            })
            .filter(|(cat, rows)| {
                !rows.is_empty() || (*cat == TOKEN_CATEGORY && self.token_visible(query))
            })
            .collect()
    }
    /// Token row matches the search.
    pub fn token_visible(&self, query: &str) -> bool {
        label_matches(TOKEN_LABEL, query)
    }
    /// Edit one schema field. Setting it back to the saved text clears the edit. Unknown keys ignored.
    pub fn set_edit(&mut self, key: &str, value: &str) {
        if !config::schema().iter().any(|f| f.key == key) {
            return;
        }
        self.edits.retain(|(k, _)| k != key);
        if value != field_text(&self.saved, key) {
            self.edits.push((key.to_string(), value.to_string()));
        }
    }
    /// Masked token field; placeholder says "stored" when `has_token`.
    pub fn set_token_edit(&mut self, token: &str) {
        self.token_edit = token.to_string();
    }
    pub fn token_edit(&self) -> &str {
        &self.token_edit
    }
    pub fn token_placeholder(&self) -> &'static str {
        if self.has_token {
            "•••••••• stored (leave blank to keep)"
        } else {
            "Not set"
        }
    }
    pub fn is_dirty(&self) -> bool {
        !self.edits.is_empty() || !self.token_edit.trim().is_empty()
    }
    /// Validate every edit; `Err(message)` names the first bad field.
    pub fn apply(&self) -> Result<SettingsApply, String> {
        let mut settings = self.saved.clone();
        for spec in config::schema() {
            if let Some(v) = self.edit_for(spec.key) {
                config::set_value(&mut settings, spec.key, v.trim())
                    .map_err(|e| format!("{}: {e}", spec.label))?;
            }
        }
        let token = self.token_edit.trim();
        Ok(SettingsApply {
            settings,
            token: (!token.is_empty()).then(|| token.to_string()),
        })
    }
    /// After a successful save: the new baseline, edits cleared.
    pub fn saved(&mut self, settings: Settings, has_token: bool) {
        self.saved = settings;
        self.has_token = has_token;
        self.reset();
    }
    /// Cancel / Esc: discard edits.
    pub fn reset(&mut self) {
        self.edits.clear();
        self.token_edit.clear();
    }
    /// Sync toggled elsewhere (bottom-bar indicator): mirror into the baseline, drop any edit.
    pub fn set_sync_enabled(&mut self, enabled: bool) {
        self.saved.sync_enabled = enabled;
        self.edits.retain(|(k, _)| k != "sync_enabled");
    }
    /// Scan button enabled only when `roms_root` is configured (`config::roms_root_configured`).
    pub fn scan_enabled(&self) -> bool {
        !self.scanning && config::roms_root_configured(&self.saved)
    }
    pub fn set_scanning(&mut self, scanning: bool) {
        self.scanning = scanning;
    }
    pub fn is_scanning(&self) -> bool {
        self.scanning
    }
    /// "Scan local library", or "Scanning…" while a scan runs.
    pub fn scan_label(&self) -> &'static str {
        if self.scanning {
            "Scanning…"
        } else {
            "Scan local library"
        }
    }
}
