//! Setup wizard view-model (unit wizard, TASK-072.10). Checklist: Python tests/test_gui_setup_wizard.py.
//! Pages: Connection (url + token + Test; Next blocked until Test ok, editing url/token resets the
//! test), Paths (roms root, saves, states; pre-filled from RetroArch detection), Finish (opt-in scan).
use std::path::PathBuf;

use romhop_core::config::Settings;

use super::activity::connected_line;
use crate::services::{RetroarchDetect, ServiceResult, SettingsService};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WizardPage {
    Connection,
    Paths,
    Finish,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestState {
    Untested,
    Testing,
    Ok,
    Failed(String),
}

/// What Finish produces; the view saves settings + token, then scans if `scan`.
#[derive(Debug, Clone, PartialEq)]
pub struct WizardResult {
    pub settings: Settings,
    pub token: String,
    pub scan: bool,
}

#[derive(Debug)]
pub struct WizardVm {
    page: WizardPage,
    base: Settings,
    url: String,
    token: String,
    test: TestState,
    roms_root: PathBuf,
    saves_dir: PathBuf,
    states_dir: PathBuf,
    scan: bool,
    /// The running test was started by Next: a pass advances to the Paths page.
    advance_on_ok: bool,
}

/// What a Next click did; the view starts the off-thread test on `StartTest`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextAction {
    /// Page moved on.
    Advanced,
    /// Connection untested/failed: `Testing` was entered, run `test_connection` now.
    StartTest,
    /// Nothing to do (test already running, or Next not allowed).
    Ignored,
}

/// Auto-launch at startup when the connection is incomplete: `!config::is_configured(settings) || !has_token`.
/// (`is_configured` reads the keyring itself; here `has_token` comes from `SettingsService::has_token`,
/// so only the URL half is checked on `settings`.)
pub fn should_auto_launch(settings: &Settings, has_token: bool) -> bool {
    settings.romm_url.trim().is_empty() || !has_token
}

/// `~` / `~/x` -> home dir (Python `Path.expanduser`). Other paths unchanged.
fn expand_home(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    if s == "~" {
        return home().unwrap_or(p);
    }
    if let Some(rest) = s.strip_prefix("~/")
        && let Some(h) = home()
    {
        return h.join(rest);
    }
    p
}

/// Empty or the cwd placeholder `"."` (Python wizard skips it).
fn is_unset(p: &std::path::Path) -> bool {
    let s = p.to_string_lossy();
    s.trim().is_empty() || s == "."
}

impl WizardVm {
    /// Starts on Connection with values from `settings`; empty saves/states dirs take `detected`.
    pub fn new(settings: Settings, detected: Option<RetroarchDetect>) -> Self {
        let roms_root = if is_unset(&settings.roms_root) {
            PathBuf::new()
        } else {
            settings.roms_root.clone()
        };
        let mut saves_dir = settings.saves_dir.clone();
        let mut states_dir = settings.states_dir.clone();
        if let Some(d) = detected {
            if is_unset(&saves_dir) {
                saves_dir = d.saves_dir;
            }
            if is_unset(&states_dir) {
                states_dir = d.states_dir;
            }
        }
        Self {
            page: WizardPage::Connection,
            url: settings.romm_url.clone(),
            base: settings,
            token: String::new(),
            test: TestState::Untested,
            roms_root,
            saves_dir,
            states_dir,
            scan: true,
            advance_on_ok: false,
        }
    }
    pub fn page(&self) -> WizardPage {
        self.page
    }
    pub fn url(&self) -> &str {
        &self.url
    }
    pub fn token(&self) -> &str {
        &self.token
    }
    /// Editing the URL re-locks Next (the earlier test no longer counts).
    pub fn set_url(&mut self, url: &str) {
        if self.url != url {
            self.url = url.to_string();
            self.test = TestState::Untested;
            self.advance_on_ok = false;
        }
    }
    /// Editing the token re-locks Next.
    pub fn set_token(&mut self, token: &str) {
        if self.token != token {
            self.token = token.to_string();
            self.test = TestState::Untested;
            self.advance_on_ok = false;
        }
    }
    pub fn test(&self) -> &TestState {
        &self.test
    }
    /// A test may start (not already running).
    pub fn can_test(&self) -> bool {
        self.page == WizardPage::Connection && self.test != TestState::Testing
    }
    /// Test pressed: `Testing`. The view then calls `SettingsService::test_connection` off-thread.
    pub fn test_started(&mut self) {
        self.test = TestState::Testing;
        self.advance_on_ok = false;
    }
    /// Next pressed. Connection page: a passed test advances; untested/failed starts the test
    /// (and advances when it passes); a running test ignores the click. Other pages: `next()`.
    pub fn next_clicked(&mut self) -> NextAction {
        if self.page != WizardPage::Connection {
            if self.can_next() {
                self.next();
                return NextAction::Advanced;
            }
            return NextAction::Ignored;
        }
        match self.test {
            TestState::Ok => {
                self.next();
                NextAction::Advanced
            }
            TestState::Testing => NextAction::Ignored,
            TestState::Untested | TestState::Failed(_) => {
                self.test_started();
                self.advance_on_ok = true;
                NextAction::StartTest
            }
        }
    }
    /// Next is clickable (it may start the test); false only while testing or on Finish.
    pub fn next_enabled(&self) -> bool {
        match self.page {
            WizardPage::Connection => self.test != TestState::Testing,
            _ => self.can_next(),
        }
    }
    /// Label of the Next button.
    pub fn next_label(&self) -> &'static str {
        if self.page == WizardPage::Connection && self.test == TestState::Testing {
            "Testing\u{2026}"
        } else {
            "Next"
        }
    }
    /// Result of the test. Ignored when url/token were edited meanwhile (state no longer `Testing`).
    pub fn test_finished(&mut self, result: Result<(), String>) {
        if self.test != TestState::Testing {
            return;
        }
        let advance = std::mem::take(&mut self.advance_on_ok);
        self.test = match result {
            Ok(()) => TestState::Ok,
            Err(msg) => TestState::Failed(msg),
        };
        if advance && self.test == TestState::Ok {
            self.next();
        }
    }
    /// Status line under the Test button.
    pub fn test_status(&self) -> String {
        match &self.test {
            TestState::Untested => String::new(),
            TestState::Testing => "Testing\u{2026}".into(),
            TestState::Ok => connected_line(&self.url),
            TestState::Failed(msg) => msg.clone(),
        }
    }
    pub fn roms_root(&self) -> &PathBuf {
        &self.roms_root
    }
    pub fn saves_dir(&self) -> &PathBuf {
        &self.saves_dir
    }
    pub fn states_dir(&self) -> &PathBuf {
        &self.states_dir
    }
    pub fn set_roms_root(&mut self, p: PathBuf) {
        self.roms_root = p;
    }
    pub fn set_saves_dir(&mut self, p: PathBuf) {
        self.saves_dir = p;
    }
    pub fn set_states_dir(&mut self, p: PathBuf) {
        self.states_dir = p;
    }
    /// "Detect from RetroArch" button: overwrites saves/states with what was found.
    pub fn apply_detect(&mut self, d: RetroarchDetect) {
        if !is_unset(&d.saves_dir) {
            self.saves_dir = d.saves_dir;
        }
        if !is_unset(&d.states_dir) {
            self.states_dir = d.states_dir;
        }
    }
    /// Startup detection: like `apply_detect` but never replaces a value already set or typed.
    pub fn apply_detect_if_unset(&mut self, d: RetroarchDetect) {
        if is_unset(&self.saves_dir) {
            self.saves_dir = d.saves_dir;
        }
        if is_unset(&self.states_dir) {
            self.states_dir = d.states_dir;
        }
    }
    /// ES-DE's ROMs folder (`SettingsService::detect_roms_root`): fills `roms_root` only while it is
    /// unset, never overwrites a user value. Returns whether it was filled.
    pub fn apply_esde_roms_root(&mut self, found: Option<PathBuf>) -> bool {
        match found {
            Some(p) if is_unset(&self.roms_root) && !is_unset(&p) => {
                self.roms_root = p;
                true
            }
            _ => false,
        }
    }
    pub fn scan(&self) -> bool {
        self.scan
    }
    /// Opt-in scan; only possible with a ROMs folder.
    pub fn set_scan(&mut self, scan: bool) {
        self.scan = scan && !is_unset(&self.roms_root);
    }
    /// Connection: test passed. Paths: ROMs folder set (saves/states fall back to defaults).
    pub fn can_next(&self) -> bool {
        match self.page {
            WizardPage::Connection => self.test == TestState::Ok,
            WizardPage::Paths => !is_unset(&self.roms_root),
            WizardPage::Finish => false,
        }
    }
    pub fn can_back(&self) -> bool {
        self.page != WizardPage::Connection
    }
    pub fn next(&mut self) {
        if !self.can_next() {
            return;
        }
        self.page = match self.page {
            WizardPage::Connection => WizardPage::Paths,
            WizardPage::Paths | WizardPage::Finish => WizardPage::Finish,
        };
        if self.page == WizardPage::Finish && is_unset(&self.roms_root) {
            self.scan = false;
        }
    }
    pub fn back(&mut self) {
        self.page = match self.page {
            WizardPage::Connection | WizardPage::Paths => WizardPage::Connection,
            WizardPage::Finish => WizardPage::Paths,
        };
    }
    /// Why Finish must not save (unusable ROMs folder, e.g. not writable), `None` = ok.
    /// The view shows it and keeps the wizard open.
    pub fn finish_problem(&self) -> Option<String> {
        romhop_core::config::roms_root_problem(&expand_home(self.roms_root.clone()))
    }
    /// Only on Finish. Settings = base with url/paths replaced.
    pub fn finish(&self) -> Option<WizardResult> {
        if self.page != WizardPage::Finish {
            return None;
        }
        let mut settings = self.base.clone();
        settings.romm_url = self.url.trim().to_string();
        settings.roms_root = expand_home(self.roms_root.clone());
        if !is_unset(&self.saves_dir) {
            settings.saves_dir = expand_home(self.saves_dir.clone());
        }
        if !is_unset(&self.states_dir) {
            settings.states_dir = expand_home(self.states_dir.clone());
        }
        Some(WizardResult {
            settings,
            token: self.token.trim().to_string(),
            scan: self.scan,
        })
    }
}

/// Finish side effects (blocking, run off the UI thread): save settings, then store the token
/// only when one was typed (blank keeps the stored one).
pub fn persist(result: &WizardResult, settings: &dyn SettingsService) -> ServiceResult<()> {
    settings.save(&result.settings)?;
    if !result.token.is_empty() {
        settings.set_token(&result.token)?;
    }
    Ok(())
}
