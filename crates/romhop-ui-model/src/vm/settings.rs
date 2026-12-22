//! Settings view-model (spec §9). Checklist: Python tests/test_gui_settings_view.py. Values are
//! edited as strings and validated with `config::set_value`.
//!
//! Rules:
//! - [`DISPLAY`] gives every `schema()` key its GUI group, label, help and unit, in form order.
//!   `FieldSpec.category` and the core labels stay as they are: the category is the ini section.
//! - The token is not a schema field ([`TOKEN`]): masked, always blank, blank save = keep the
//!   stored token, a filled field is trimmed and returned as `SettingsApply::token` (keyring only).
//! - Save keeps fields the form does not show (platform/core overrides).
//! - Only "Discard changes" drops edits; `saved` makes new settings the baseline.
//! - Search matches label, help and group title, case-insensitive; empty query shows all.
use romhop_core::config::{self, FieldSpec, Settings};

use super::layout;

pub const CONNECTION: &str = "Connection";
pub const FOLDERS: &str = "Folders";
pub const APPEARANCE: &str = "Appearance";
pub const SAVE_SYNC: &str = "Save sync";
pub const TRANSFERS: &str = "Downloads and uploads";
pub const APP: &str = "App";

/// How one setting is shown.
#[derive(Debug, PartialEq, Eq)]
pub struct Display {
    pub key: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    /// Shown right of a number input; empty otherwise.
    pub unit: &'static str,
}

const fn row(group: &'static str, key: &'static str, label: &'static str, help: &'static str) -> Display {
    Display {
        key,
        group,
        label,
        help,
        unit: "",
    }
}

const fn number(
    group: &'static str,
    key: &'static str,
    label: &'static str,
    help: &'static str,
    unit: &'static str,
) -> Display {
    Display {
        key,
        group,
        label,
        help,
        unit,
    }
}

/// Key of the keyring row. Not a schema key.
pub const TOKEN_KEY: &str = "api_token";
/// The hand-added keyring row; it follows `romm_url`.
pub const TOKEN: Display = row(CONNECTION, TOKEN_KEY, "API token", "Kept in the system keyring");

/// Spec §9.2, in form order; the rows of one group are adjacent.
pub const DISPLAY: [Display; 18] = [
    row(CONNECTION, "romm_url", "RomM URL", "Address of your RomM server"),
    row(FOLDERS, "roms_root", "ROMs folder", "Where your games are stored"),
    row(FOLDERS, "saves_dir", "Saves folder", "Where RetroArch keeps save files"),
    row(
        FOLDERS,
        "states_dir",
        "States folder",
        "Where RetroArch keeps save states",
    ),
    row(APPEARANCE, "theme", "Color theme", "Applies when you save"),
    row(APPEARANCE, "theme_mode", "Light or dark", "System follows your desktop"),
    row(
        SAVE_SYNC,
        "sync_enabled",
        "Save sync",
        "Sends changed saves to RomM after you play",
    ),
    number(
        SAVE_SYNC,
        "sync_delay_seconds",
        "Wait before sync",
        "Time after the last change before a save is sent",
        "seconds",
    ),
    row(
        SAVE_SYNC,
        "sort_saves_by_core",
        "Saves sorted by core",
        "Turn on if RetroArch does the same",
    ),
    row(
        SAVE_SYNC,
        "sort_states_by_core",
        "States sorted by core",
        "Turn on if RetroArch does the same",
    ),
    number(
        TRANSFERS,
        "download_rate_limit_kbps",
        "Download limit",
        "0 means no limit",
        "KB/s",
    ),
    number(
        TRANSFERS,
        "upload_chunk_size_mb",
        "Upload chunk size",
        "Larger is faster. Lower it if uploads fail.",
        "MB",
    ),
    number(
        TRANSFERS,
        "scan_timeout_seconds",
        "Wait for RomM import",
        "After an upload. 0 skips the import.",
        "seconds",
    ),
    row(
        APP,
        "start_on_login",
        "Start on login",
        "Starts hidden in the system tray",
    ),
    row(
        APP,
        "desktop_notifications",
        "Desktop notifications",
        "Sync, downloads and errors, while hidden",
    ),
    row(
        APP,
        "auto_update_check",
        "Check for updates at start",
        "Only looks. You decide when to install.",
    ),
    row(
        APP,
        "update_include_prereleases",
        "Include pre-releases",
        "Offers early versions, which may have bugs",
    ),
    row(APP, "debug_logging", "Debug log", "Writes more detail to the log file"),
];

/// Sizes of the form (spec §9.1, mockup settings.svg), px.
pub const SEARCH_W: f32 = 280.;
pub const SAVE_BAR_H: f32 = 52.;
pub const NUMBER_W: f32 = 120.;
pub const CONTROL_H: f32 = 28.;

pub const SEARCH_PLACEHOLDER: &str = "Search settings";
pub const EDITED: &str = "Edited";
pub const BROWSE: &str = "Browse…";
pub const DISCARD: &str = "Discard changes";
pub const NO_HIT_TITLE: &str = "No settings match";
pub const CLEAR_SEARCH: &str = "Clear search";
pub const BAD_NUMBER: &str = "Enter a number, for example 5";

pub const TOOLS_TITLE: &str = "Tools";
pub const SCAN_HELP: &str = "Finds your local games in RomM so their saves can sync.";
pub const UPLOAD_LABEL: &str = "Upload local games";
pub const UPLOAD_HELP: &str = "Adds games to RomM that it does not have yet.";
pub const UPDATES_LABEL: &str = "Check for updates";
pub const UPDATES_HELP: &str = "Looks for a new romhop version now.";
pub const WHATS_NEW_LABEL: &str = "What's new";
pub const WHATS_NEW_HELP: &str = "What changed in each version.";
pub const OPEN_LOGS_LABEL: &str = "Open log folder";
pub const OPEN_LOGS_HELP: &str = "Log files to attach to a bug report.";
pub const EXPORT_LOGS_LABEL: &str = "Export logs…";
pub const EXPORT_LOGS_HELP: &str = "Saves all log files as one zip.";
pub const EXPORT_LOGS_NAME: &str = "romhop-logs.zip";
pub const WIZARD_LABEL: &str = "Run setup wizard";
pub const WIZARD_HELP: &str = "Connection and folders, step by step.";

/// Which editor a schema key gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Text,
    /// Text with "Browse…".
    Path,
    Number,
    /// Checkbox with "On" / "Off".
    Toggle,
    Choice,
    /// The color theme: one preview card per choice.
    ThemeCards,
}

fn spec(key: &str) -> Option<&'static FieldSpec> {
    config::schema().iter().find(|f| f.key == key)
}

/// Unknown keys (the token) are text.
pub fn control(key: &str) -> Control {
    if key == "theme" {
        return Control::ThemeCards;
    }
    match spec(key).map(|f| f.ty) {
        Some("path") => Control::Path,
        Some("int" | "float") => Control::Number,
        Some("bool") => Control::Toggle,
        Some("choice") => Control::Choice,
        _ => Control::Text,
    }
}

/// Values of a choice field.
pub fn options(key: &str) -> &'static [&'static str] {
    spec(key).map_or(&[], |f| f.options)
}

/// Shown text of a choice value: "system" -> "System".
pub fn option_label(value: &str) -> String {
    let mut chars = value.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

pub fn toggle_label(on: bool) -> &'static str {
    if on { "On" } else { "Off" }
}

/// Label, help or group title contains the query.
pub fn search_matches(d: &Display, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || [d.label, d.help, d.group].iter().any(|t| t.to_lowercase().contains(&q))
}

pub fn no_hit_text(query: &str) -> String {
    format!("Nothing found for “{}”.", query.trim())
}

/// One direct child of the scrolling form.
#[derive(Debug, PartialEq, Eq)]
pub enum FormItem {
    Group(&'static str),
    Field(&'static Display),
    /// The Tools section, when it has no panel of its own.
    Tools,
}

/// The form for a search in a window `w` px wide. Empty = no hit.
pub fn form(query: &str, w: f32) -> Vec<FormItem> {
    let mut items = Vec::new();
    let mut group = "";
    for d in DISPLAY.iter() {
        let token = (d.key == "romm_url").then_some(&TOKEN);
        for d in std::iter::once(d).chain(token) {
            if !search_matches(d, query) {
                continue;
            }
            if d.group != group {
                group = d.group;
                items.push(FormItem::Group(group));
            }
            items.push(FormItem::Field(d));
        }
    }
    // A search shows settings only.
    if query.trim().is_empty() && !layout::tools_beside(w) {
        items.push(FormItem::Tools);
    }
    items
}

/// Left side of the save bar, and what its buttons do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveBar {
    Clean,
    /// Number of unsaved changes.
    Dirty(usize),
    Saving,
    Saved,
    /// Saved, but something needs attention.
    SavedWithProblem(String),
    Invalid,
    Failed(String),
}

impl SaveBar {
    /// `None`: the bar shows no text.
    pub fn text(&self) -> Option<String> {
        match self {
            Self::Clean | Self::Saving => None,
            Self::Dirty(1) => Some("1 unsaved change".into()),
            Self::Dirty(n) => Some(format!("{n} unsaved changes")),
            Self::Saved => Some("Settings saved".into()),
            Self::SavedWithProblem(p) => Some(format!("Saved. {p}")),
            Self::Invalid => Some("Not saved. Fix the marked field.".into()),
            Self::Failed(reason) => Some(format!("Not saved. {reason}")),
        }
    }

    /// "Discard changes" and "Save" are enabled.
    pub fn can_act(&self) -> bool {
        matches!(self, Self::Dirty(_) | Self::Invalid | Self::Failed(_))
    }

    pub fn save_label(&self) -> &'static str {
        if *self == Self::Saving { "Saving…" } else { "Save" }
    }
}

/// A field's saved value as form text: core `render_field`, but an unset path is "" (not ".").
pub fn field_text(s: &Settings, key: &str) -> String {
    let text = config::render_field(s, key);
    if text == "." && matches!(key, "roms_root" | "saves_dir" | "states_dir") {
        String::new()
    } else {
        text
    }
}

/// What Save produces: new settings and, if the token field was filled, the new token.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsApply {
    pub settings: Settings,
    /// `None` = token field blank = keep the stored token.
    pub token: Option<String>,
}

/// A value `apply` rejected: the field to mark and the text to put next to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidField {
    pub key: &'static str,
    pub message: String,
}

#[derive(Debug)]
pub struct SettingsVm {
    saved: Settings,
    has_token: bool,
    edits: Vec<(String, String)>,
    token_edit: String,
    saving: bool,
    invalid: Option<InvalidField>,
    /// Result of the last save, until the next edit or discard.
    outcome: Option<SaveBar>,
    scanning: bool,
    scan_error: Option<String>,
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
    config::roms_root_problem(&settings.roms_root).map(|problem| problem.to_string())
}

impl SettingsVm {
    pub fn new(saved: Settings, has_token: bool) -> Self {
        Self {
            saved,
            has_token,
            edits: Vec::new(),
            token_edit: String::new(),
            saving: false,
            invalid: None,
            outcome: None,
            scanning: false,
            scan_error: None,
        }
    }
    /// The baseline (last saved) settings.
    pub fn saved_settings(&self) -> &Settings {
        &self.saved
    }
    fn edit_for(&self, key: &str) -> Option<&str> {
        self.edits.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
    /// Current text of one field (edit if any, else saved value).
    pub fn value(&self, key: &str) -> String {
        self.edit_for(key)
            .map(str::to_string)
            .unwrap_or_else(|| field_text(&self.saved, key))
    }
    /// The row shows "Edited".
    pub fn is_edited(&self, key: &str) -> bool {
        if key == TOKEN_KEY {
            !self.token_edit.trim().is_empty()
        } else {
            self.edit_for(key).is_some()
        }
    }
    /// An edit ends the last save's message and the mark on a rejected value.
    fn touched(&mut self) {
        self.invalid = None;
        self.outcome = None;
    }
    /// Edit one schema field. Setting it back to the saved text clears the edit. Unknown keys ignored.
    pub fn set_edit(&mut self, key: &str, value: &str) {
        if spec(key).is_none() {
            return;
        }
        self.edits.retain(|(k, _)| k != key);
        if value != field_text(&self.saved, key) {
            self.edits.push((key.to_string(), value.to_string()));
        }
        self.touched();
    }
    /// Masked token field; placeholder says "stored" when `has_token`.
    pub fn set_token_edit(&mut self, token: &str) {
        self.token_edit = token.to_string();
        self.touched();
    }
    pub fn token_edit(&self) -> &str {
        &self.token_edit
    }
    pub fn token_placeholder(&self) -> &'static str {
        if self.has_token {
            "Stored. Leave empty to keep it."
        } else {
            "rmm_…"
        }
    }
    fn changes(&self) -> usize {
        self.edits.len() + usize::from(self.is_edited(TOKEN_KEY))
    }
    pub fn is_dirty(&self) -> bool {
        self.changes() > 0
    }
    pub fn save_bar(&self) -> SaveBar {
        if self.saving {
            SaveBar::Saving
        } else if self.invalid.is_some() {
            SaveBar::Invalid
        } else {
            match &self.outcome {
                Some(failed @ SaveBar::Failed(_)) => failed.clone(),
                _ if self.is_dirty() => SaveBar::Dirty(self.changes()),
                Some(done) => done.clone(),
                None => SaveBar::Clean,
            }
        }
    }
    /// The rejected value, if the last save found one.
    pub fn invalid(&self) -> Option<&InvalidField> {
        self.invalid.as_ref()
    }
    /// Validate every edit in form order. `Ok` enters "saving"; report back with `save_ok` or
    /// `save_failed`.
    pub fn apply(&mut self) -> Result<SettingsApply, InvalidField> {
        let mut settings = self.saved.clone();
        for d in DISPLAY.iter() {
            let Some(v) = self.edit_for(d.key) else {
                continue;
            };
            if let Err(e) = config::set_value(&mut settings, d.key, v.trim()) {
                let message = match control(d.key) {
                    Control::Number => BAD_NUMBER.to_string(),
                    _ => e.to_string(),
                };
                let invalid = InvalidField { key: d.key, message };
                self.invalid = Some(invalid.clone());
                return Err(invalid);
            }
        }
        self.invalid = None;
        self.outcome = None;
        self.saving = true;
        let token = self.token_edit.trim();
        Ok(SettingsApply {
            settings,
            token: (!token.is_empty()).then(|| token.to_string()),
        })
    }
    /// The save worked; `problem` is what still needs attention.
    pub fn save_ok(&mut self, settings: Settings, has_token: bool, problem: Option<String>) {
        self.saving = false;
        self.saved(settings, has_token);
        self.outcome = Some(problem.map_or(SaveBar::Saved, SaveBar::SavedWithProblem));
    }
    /// The save failed; the edits stay.
    pub fn save_failed(&mut self, reason: String) {
        self.saving = false;
        self.outcome = Some(SaveBar::Failed(reason));
    }
    /// New baseline, edits dropped. Settings that differ from the old baseline (saved elsewhere)
    /// also end the last save's message.
    pub fn saved(&mut self, settings: Settings, has_token: bool) {
        if settings != self.saved {
            self.outcome = None;
        }
        self.saved = settings;
        self.has_token = has_token;
        self.edits.clear();
        self.token_edit.clear();
        self.invalid = None;
    }
    /// "Discard changes".
    pub fn reset(&mut self) {
        self.edits.clear();
        self.token_edit.clear();
        self.touched();
    }
    /// Sync toggled elsewhere (bottom-bar indicator): mirror into the baseline, drop any edit.
    pub fn set_sync_enabled(&mut self, enabled: bool) {
        self.saved.sync_enabled = enabled;
        self.edits.retain(|(k, _)| k != "sync_enabled");
    }
    /// Scan and upload need a configured `roms_root` and no running scan.
    pub fn scan_enabled(&self) -> bool {
        !self.scanning && config::roms_root_configured(&self.saved)
    }
    pub fn begin_scan(&mut self) {
        self.scanning = true;
        self.scan_error = None;
    }
    /// `Err` = why the scan failed.
    pub fn finish_scan(&mut self, result: Result<(), String>) {
        self.scanning = false;
        self.scan_error = result.err();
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
    /// The line below the scan button after a failed scan.
    pub fn scan_error_text(&self) -> Option<String> {
        self.scan_error.as_ref().map(|reason| {
            format!(
                "Scan failed: {}. Check the connection, then scan again.",
                reason.trim_end_matches('.')
            )
        })
    }
}
