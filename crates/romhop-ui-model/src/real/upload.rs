use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use romhop_core::CancelToken;
use romhop_core::config::Settings;
use romhop_core::local_index::{LocalGame, index_local_library, match_to_roms};
use romhop_core::mapping_cache::MappingCache;
use romhop_core::romm_client::RommClient;
use romhop_core::upload_discover::discover_uploadable;
use romhop_core::upload_game::{UploadOptions, run_upload_batch};
use romhop_core::upload_session::UploadSession;

use super::{Shared, svc_err};
use crate::events::{ActivityKind, AppEvent, EventSink, UploadEvent};
use crate::services::*;

pub struct RealUpload(pub(super) Arc<Shared>);

/// One uploadable local game and where it goes. `platform_id = None`: the platform must be created first.
struct Found {
    game: LocalGame,
    platform_id: Option<i64>,
    slug: String,
    platform_name: String,
}

impl RealUpload {
    fn session(&self) -> UploadSession {
        UploadSession::new(&self.0.paths.data_file("upload_session.json"))
    }

    /// Unmatched local games with a derivable RomM platform (existing or to be created).
    fn discover(&self, settings: &Settings, client: &RommClient) -> ServiceResult<Vec<Found>> {
        Shared::check_roms_root(settings).map_err(ServiceError)?;
        let roms = client.list_roms(None).map_err(svc_err)?;
        self.0.names().update_from_roms(&roms);
        let locals = index_local_library(&settings.roms_root, &settings.platform_overrides, None);
        let unmatched = match_to_roms(&locals, &roms, &settings.platform_overrides).unmatched;
        let platforms = client.list_platforms().map_err(svc_err)?;
        let cats = discover_uploadable(&unmatched, &platforms, &settings.platform_overrides);
        let names = self.0.names();
        let mut found = Vec::new();
        for (game, platform) in cats.resolvable {
            let text = |k: &str| platform.get(k).and_then(|v| v.as_str()).filter(|s| !s.is_empty());
            let slug = text("slug").or(text("fs_slug")).unwrap_or(&game.system).to_string();
            let platform_name = text("name").map_or_else(|| names.name_for(&slug), str::to_owned);
            found.push(Found { platform_id: platform["id"].as_i64(), slug, platform_name, game });
        }
        for (game, slug) in cats.missing_platform {
            found.push(Found { platform_id: None, platform_name: names.name_for(&slug), slug, game });
        }
        Ok(found)
    }
}

impl UploadService for RealUpload {
    fn candidates(&self) -> ServiceResult<Vec<UploadCandidate>> {
        let (settings, client) = self.0.connect()?;
        Ok(self
            .discover(&settings, &client)?
            .into_iter()
            .map(|f| UploadCandidate {
                game_name: f.game.game_name,
                platform_slug: f.slug,
                platform_name: f.platform_name,
                already_uploaded: false,
            })
            .collect())
    }

    fn upload(&self, games: Vec<UploadCandidate>, events: &EventSink, cancel: &CancelToken) -> ServiceResult<()> {
        let (settings, client) = self.0.connect()?;
        let found = self.discover(&settings, &client)?;
        let message = |is_error: bool, message: String| {
            events.emit(AppEvent::Upload(UploadEvent::Message { is_error, message }));
        };

        let mut jobs = Vec::new();
        for want in &games {
            let Some(f) = found
                .iter()
                .find(|f| f.slug == want.platform_slug && f.game.game_name == want.game_name)
            else {
                message(true, format!("{} is no longer uploadable (already in RomM?)", want.game_name));
                continue;
            };
            let (id, slug) = match f.platform_id {
                Some(id) => (id, f.slug.clone()),
                None => match client.create_platform(&f.slug) {
                    Ok(created) => {
                        let slug = created["slug"].as_str().filter(|s| !s.is_empty()).unwrap_or(&f.slug);
                        (created["id"].as_i64().unwrap_or_default(), slug.to_string())
                    }
                    Err(e) => {
                        message(true, format!("Could not create platform '{}': {}", f.slug, svc_err(e)));
                        continue;
                    }
                },
            };
            jobs.push((f.game.clone(), id, slug));
        }

        events.emit(AppEvent::Upload(UploadEvent::BatchStarted { total: jobs.len() }));
        let mut cache = match MappingCache::load(&self.0.paths.mapping_cache_path) {
            Ok(c) => c,
            Err(e) => {
                events.emit(AppEvent::Upload(UploadEvent::BatchFinished { cancelled: false }));
                return Err(svc_err(e));
            }
        };
        let current = RefCell::new(String::new());
        let mut on_started = |index: usize, total: usize, name: &str| {
            *current.borrow_mut() = name.to_owned();
            events.emit(AppEvent::Upload(UploadEvent::ItemStarted { index, total, game_name: name.to_owned() }));
        };
        let mut on_progress = |_file: &str, sent: u64, total: u64| {
            events.emit(AppEvent::Upload(UploadEvent::Progress {
                game_name: current.borrow().clone(),
                sent,
                total,
            }));
        };
        let mut on_event = |e: romhop_core::upload_game::UploadEvent| {
            let kind = if e.is_error { ActivityKind::Error } else { ActivityKind::UploadDone };
            events.activity(kind, e.message.clone());
            events.emit(AppEvent::Upload(UploadEvent::Message { is_error: e.is_error, message: e.message }));
        };
        let mut opts = UploadOptions {
            scan_timeout: Duration::from_secs(settings.scan_timeout_seconds.max(0) as u64),
            chunk_size: settings.upload_chunk_size_mb.max(1) as u64 * (1 << 20),
            cancel: Some(cancel),
            progress: Some(&mut on_progress),
            on_event: Some(&mut on_event),
            on_item_started: Some(&mut on_started),
            on_item_error: None,
        };
        let result = run_upload_batch(&jobs, &client, &settings.roms_root, &mut cache, &self.session(), &mut opts);
        match result {
            Ok(completed) => {
                events.emit(AppEvent::Upload(UploadEvent::BatchFinished { cancelled: !completed }));
                Ok(())
            }
            Err(e) => {
                events.emit(AppEvent::Upload(UploadEvent::BatchFinished { cancelled: false }));
                Err(svc_err(e))
            }
        }
    }

    fn interrupted_session(&self) -> Option<String> {
        let settings = self.0.settings();
        // Recovery cancels leftover server-side uploads best effort; without credentials it still clears the flag.
        let token = self.0.tokens.get().unwrap_or_default();
        let client = RommClient::new(&settings.romm_url, &token);
        let info = self.session().recover(&client).ok()?;
        info.was_dirty
            .then(|| "previous upload was interrupted — re-run scan or upload to continue".to_string())
    }
}
