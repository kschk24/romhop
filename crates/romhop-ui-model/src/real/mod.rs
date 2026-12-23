//! Core-backed services: the real `AppServices` behind `romhop gui`. One file per domain.
//!
//! Settings are live: every operation re-reads `settings.ini` and the token and builds a fresh
//! `RommClient`. So Settings saves, the wizard and token changes apply without a restart. Only caches
//! (platform names) are shared between services.
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::vm::failure;
use romhop_core::config::{self, Settings};
use romhop_core::connect;
use romhop_core::error::Error;
use romhop_core::platform_names::PlatformNames;
use romhop_core::romm_client::RommClient;
use romhop_core::update::Updater;
use romhop_core::{
    paths,
    token::{self, SessionToken},
};

use crate::services::{AppServices, ServiceError, ServiceResult, UpdateService};

mod download;
mod library;
mod misc;
mod settings;
mod sync;
mod upload;

/// Where the real services read and write. Tests point these at temp dirs.
#[derive(Debug, Clone)]
pub struct RealPaths {
    pub settings_path: PathBuf,
    pub mapping_cache_path: PathBuf,
    pub platform_names_path: PathBuf,
    /// Covers and the last library list; names in `romhop_core::paths`.
    pub cache_dir: PathBuf,
    pub log_dir: PathBuf,
}

impl RealPaths {
    /// Real per-OS locations (honours `XDG_CONFIG_HOME` / `XDG_DATA_HOME` / `XDG_CACHE_HOME`).
    pub fn from_env() -> Self {
        Self {
            settings_path: paths::settings_path(),
            mapping_cache_path: paths::mapping_cache_path(),
            platform_names_path: paths::platform_names_path(),
            cache_dir: paths::cache_dir(),
            log_dir: paths::log_dir(),
        }
    }
}

/// Where the API token lives. The real one is the OS keyring; tests use [`MemoryTokens`].
pub trait TokenStore: Send + Sync {
    fn get(&self) -> Option<String>;
    fn set(&self, token: &str) -> Result<(), Error>;
}

/// The OS keyring (`romhop` / `api_token`).
pub struct KeyringTokens;

impl TokenStore for KeyringTokens {
    fn get(&self) -> Option<String> {
        token::get_token()
    }
    fn set(&self, t: &str) -> Result<(), Error> {
        token::set_token(t)
    }
}

/// `inner`, plus the token it did not take (`SessionToken`), so this run keeps working.
struct WithSession {
    inner: Arc<dyn TokenStore>,
    session: SessionToken,
}

impl TokenStore for WithSession {
    fn get(&self) -> Option<String> {
        self.session.get(|| self.inner.get())
    }
    fn set(&self, t: &str) -> Result<(), Error> {
        self.session.set(t, |t| self.inner.set(t))
    }
}

/// In-memory token store for tests and isolated runs.
#[derive(Default)]
pub struct MemoryTokens(Mutex<Option<String>>);

impl MemoryTokens {
    pub fn new(token: Option<&str>) -> Self {
        Self(Mutex::new(token.map(str::to_owned)))
    }
}

impl TokenStore for MemoryTokens {
    fn get(&self) -> Option<String> {
        lock(&self.0).clone()
    }
    fn set(&self, t: &str) -> Result<(), Error> {
        *lock(&self.0) = Some(t.to_owned());
        Ok(())
    }
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// User-facing text for a core error: friendly RomM wording when there is one, else the plain message.
pub(crate) fn svc_err(e: Error) -> ServiceError {
    svc_err_ref(&e)
}

pub(crate) fn svc_err_ref(e: &Error) -> ServiceError {
    log::warn!("{e}");
    ServiceError(failure::describe(e))
}

/// State shared by all real services.
pub(crate) struct Shared {
    pub paths: RealPaths,
    pub tokens: Arc<dyn TokenStore>,
    names: Mutex<PlatformNames>,
}

impl Shared {
    /// The last server list on disk.
    pub fn library_cache_path(&self) -> PathBuf {
        paths::library_cache_path(&self.paths.cache_dir)
    }

    fn new(paths: RealPaths, tokens: Arc<dyn TokenStore>) -> Self {
        let names = load_names(&paths);
        Self {
            paths,
            tokens,
            names: Mutex::new(names),
        }
    }

    pub fn settings(&self) -> Settings {
        config::load_settings(&self.paths.settings_path)
    }

    /// Current settings plus a client with the current token.
    pub fn connect(&self) -> ServiceResult<(Settings, RommClient)> {
        let settings = self.settings();
        let client = connect::connect(&settings, || self.tokens.get())
            .map_err(|missing| ServiceError(failure::login_missing(missing)))?;
        Ok((settings, client))
    }

    pub fn names(&self) -> MutexGuard<'_, PlatformNames> {
        lock(&self.names)
    }

    /// Re-read the names file after a core call (scan) rewrote it.
    pub fn reload_names(&self) {
        *lock(&self.names) = load_names(&self.paths);
    }

    /// A private copy of the names file for core calls that need `&mut PlatformNames` across a network call.
    pub fn fresh_names(&self) -> PlatformNames {
        load_names(&self.paths)
    }

    /// `roms_root` MUST be set and usable; the message says what to fix.
    pub fn check_roms_root(settings: &Settings) -> Result<(), String> {
        config::check_roms_root(settings).map_err(|problem| failure::roms_folder_problem(&problem))
    }
}

/// Names cache; a missing or unreadable file starts empty (the next RomM list refills it).
fn load_names(paths: &RealPaths) -> PlatformNames {
    PlatformNames::load(paths.platform_names_path.clone()).unwrap_or_else(|_| {
        let mut empty = PlatformNames::load(paths.platform_names_path.with_extension("unreadable"))
            .expect("a missing file loads as empty");
        empty.path = paths.platform_names_path.clone();
        empty
    })
}

/// Real services on the user's real config/data/cache dirs and the OS keyring.
pub fn services() -> AppServices {
    services_with(RealPaths::from_env(), Arc::new(KeyringTokens))
}

/// Real services on explicit paths and token store (tests, isolated runs).
pub fn services_with(paths: RealPaths, tokens: Arc<dyn TokenStore>) -> AppServices {
    let tokens = Arc::new(WithSession {
        inner: tokens,
        session: SessionToken::default(),
    });
    let shared = Arc::new(Shared::new(paths, tokens));
    let updater = Updater::from_env(env!("CARGO_PKG_VERSION"), shared.paths.cache_dir.clone());
    AppServices {
        library: Arc::new(library::RealLibrary(shared.clone())),
        downloads: Arc::new(download::RealDownloads::new(shared.clone())),
        settings: Arc::new(settings::RealSettings(shared.clone())),
        sync: Arc::new(sync::RealSync(shared.clone())),
        pull: Arc::new(misc::RealPull(shared.clone())),
        upload: Arc::new(upload::RealUpload(shared.clone())),
        scan: Arc::new(misc::RealScan(shared)),
        update: update_service(updater),
    }
}

/// The update service on an explicit updater (tests).
pub fn update_service(updater: Updater) -> Arc<dyn UpdateService> {
    Arc::new(misc::RealUpdate(updater))
}
