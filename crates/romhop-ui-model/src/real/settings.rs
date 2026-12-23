use std::sync::Arc;

use romhop_core::config::{self, Settings};
use romhop_core::connect;
use romhop_core::diag;
use romhop_core::paths;
use romhop_core::retroarch_cfg;
use romhop_core::romm_client::RommClient;
use romhop_core::whats_new;

use super::{Shared, svc_err};
use crate::services::{RetroarchDetect, ServiceError, ServiceResult, SettingsService};
use crate::vm::failure;

pub struct RealSettings(pub(super) Arc<Shared>);

impl SettingsService for RealSettings {
    fn detect_roms_root(&self) -> Option<std::path::PathBuf> {
        romhop_core::esde_cfg::detect_rom_dir()
    }
    fn whats_new_due(&self) -> bool {
        let seen = paths::whats_new_seen_path(&self.0.paths.mapping_cache_path);
        whats_new::due(&self.0.paths.settings_path, &seen, env!("CARGO_PKG_VERSION"))
    }

    fn mark_whats_new_seen(&self) {
        let seen = paths::whats_new_seen_path(&self.0.paths.mapping_cache_path);
        if let Err(e) = whats_new::mark_seen(&seen, env!("CARGO_PKG_VERSION")) {
            log::warn!("storing the seen version failed: {e}");
        }
    }

    fn load(&self) -> Settings {
        self.0.settings()
    }

    fn save(&self, settings: &Settings) -> ServiceResult<()> {
        config::save_settings(settings, &self.0.paths.settings_path).map_err(svc_err)?;
        diag::apply_settings(settings);
        Ok(())
    }

    fn has_token(&self) -> bool {
        self.0.tokens.get().is_some_and(|t| !t.is_empty())
    }

    fn save_connection(&self, settings: &Settings, token: Option<&str>) -> ServiceResult<Option<String>> {
        let not_stored =
            connect::save_connection(settings, &self.0.paths.settings_path, token, |t| self.0.tokens.set(t))
                .map_err(svc_err)?;
        diag::apply_settings(settings);
        Ok(not_stored.map(|why| {
            log::warn!("token not stored in the keyring: {why}");
            failure::token_not_stored(&why)
        }))
    }

    fn log_dir(&self) -> std::path::PathBuf {
        // Opening a missing folder fails; a failure to create it shows up there.
        let _ = std::fs::create_dir_all(&self.0.paths.log_dir);
        self.0.paths.log_dir.clone()
    }

    fn export_logs(&self, dest: &std::path::Path) -> ServiceResult<()> {
        diag::export_logs(&self.0.paths.log_dir, dest).map_err(svc_err)
    }

    fn test_connection(&self, url: &str, token: &str) -> ServiceResult<()> {
        let url = url.trim();
        if url.is_empty() {
            return Err(ServiceError("Enter the RomM URL first.".into()));
        }
        let token = if token.is_empty() {
            self.0.tokens.get().unwrap_or_default()
        } else {
            token.to_owned()
        };
        if token.is_empty() {
            return Err(ServiceError("Enter an API token first.".into()));
        }
        RommClient::new(url, &token)
            .ping()
            .map_err(|e| ServiceError(failure::connection_test(url, &e)))
    }

    fn detect_retroarch(&self) -> Option<RetroarchDetect> {
        let found = retroarch_cfg::detect(None);
        if found.saves_dir.is_none() && found.states_dir.is_none() {
            return None;
        }
        Some(RetroarchDetect {
            saves_dir: found.saves_dir.unwrap_or_default(),
            states_dir: found.states_dir.unwrap_or_default(),
        })
    }
}
