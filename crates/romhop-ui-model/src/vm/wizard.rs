//! Setup wizard view-model (unit wizard, TASK-072.10). Checklist: Python tests/test_gui_setup_wizard.py.
//! Pages: Connection (url + token + Test; Next blocked until Test ok, editing url/token resets the
//! test), Paths (roms root, saves, states; pre-filled from RetroArch detection), Finish (opt-in scan).
use std::path::PathBuf;

use romhop_core::config::Settings;

use crate::services::RetroarchDetect;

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
}

/// Auto-launch at startup when the connection is incomplete: `!config::is_configured(settings) || !has_token`.
pub fn should_auto_launch(settings: &Settings, has_token: bool) -> bool {
    todo!("wizard: should_auto_launch {settings:?} {has_token}")
}

impl WizardVm {
    /// Starts on Connection with values from `settings`; empty saves/states dirs take `detected`.
    pub fn new(settings: Settings, detected: Option<RetroarchDetect>) -> Self {
        todo!("wizard: new {settings:?} {detected:?}")
    }
    pub fn page(&self) -> WizardPage {
        self.page
    }
    pub fn url(&self) -> &str {
        &self.url
    }
    pub fn set_url(&mut self, url: &str) {
        todo!("wizard: set_url {url} {:?}", (&self.base, &self.token))
    }
    pub fn set_token(&mut self, token: &str) {
        todo!("wizard: set_token {token}")
    }
    pub fn test(&self) -> &TestState {
        &self.test
    }
    /// Test pressed: `Testing`. The view then calls `SettingsService::test_connection` off-thread.
    pub fn test_started(&mut self) {
        todo!("wizard: test_started")
    }
    pub fn test_finished(&mut self, result: Result<(), String>) {
        todo!("wizard: test_finished {result:?}")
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
        todo!("wizard: set_roms_root {p:?}")
    }
    pub fn set_saves_dir(&mut self, p: PathBuf) {
        todo!("wizard: set_saves_dir {p:?}")
    }
    pub fn set_states_dir(&mut self, p: PathBuf) {
        todo!("wizard: set_states_dir {p:?} {:?}", self.scan)
    }
    pub fn set_scan(&mut self, scan: bool) {
        todo!("wizard: set_scan {scan}")
    }
    pub fn can_next(&self) -> bool {
        todo!("wizard: can_next")
    }
    pub fn can_back(&self) -> bool {
        todo!("wizard: can_back")
    }
    pub fn next(&mut self) {
        todo!("wizard: next")
    }
    pub fn back(&mut self) {
        todo!("wizard: back")
    }
    /// Only on Finish. Settings = base with url/paths replaced.
    pub fn finish(&self) -> Option<WizardResult> {
        todo!("wizard: finish")
    }
}
