use std::cell::RefCell;
use std::sync::Arc;

use romhop_core::CancelToken;
use romhop_core::config::Settings;
use romhop_core::romm_client::RommClient;
use romhop_core::upload_flow::{PlatformEvent, UploadPlan, UploadTarget, find_unmatched, resolve_jobs, upload_jobs};
use romhop_core::upload_game::UploadOptions;
use romhop_core::upload_session::UploadSession;

use super::{Shared, svc_err, svc_err_ref};
use crate::events::{ActivityKind, AppEvent, EventSink, UploadEvent};
use crate::services::*;

pub struct RealUpload(pub(super) Arc<Shared>);

impl RealUpload {
    fn session(&self) -> UploadSession {
        UploadSession::beside(&self.0.paths.mapping_cache_path)
    }

    /// Unmatched local games with a derivable RomM platform (existing or to be created).
    fn discover(&self, settings: &Settings, client: &RommClient) -> ServiceResult<Vec<UploadTarget>> {
        Shared::check_roms_root(settings).map_err(ServiceError)?;
        let (unmatched, roms) = find_unmatched(client, settings).map_err(svc_err)?;
        self.0.names().update_from_roms(&roms);
        let platforms = client.list_platforms().map_err(svc_err)?;
        Ok(UploadPlan::new(&unmatched, &platforms, &settings.platform_overrides).targets)
    }
}

impl UploadService for RealUpload {
    fn candidates(&self) -> ServiceResult<Vec<UploadCandidate>> {
        let (settings, client) = self.0.connect()?;
        let found = self.discover(&settings, &client)?;
        // Lock only after `discover`: it locks the names itself and the mutex is not reentrant.
        let names = self.0.names();
        Ok(found
            .into_iter()
            .map(|t| UploadCandidate {
                game_name: t.game.game_name,
                platform_name: t.platform_name.unwrap_or_else(|| names.name_for(&t.slug)),
                platform_slug: t.slug,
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

        let mut targets = Vec::new();
        for want in &games {
            match found
                .iter()
                .find(|t| t.slug == want.platform_slug && t.game.game_name == want.game_name)
            {
                Some(t) => targets.push(t.clone()),
                None => message(
                    true,
                    format!("{} is no longer uploadable (already in RomM?)", want.game_name),
                ),
            }
        }
        let jobs = resolve_jobs(&client, &targets, &mut |event| match event {
            PlatformEvent::Failed { slug, error } => {
                message(
                    true,
                    format!("Could not create platform '{slug}': {}", svc_err_ref(error)),
                );
            }
            PlatformEvent::Created { .. } => {}
        });

        events.emit(AppEvent::Upload(UploadEvent::BatchStarted { total: jobs.len() }));
        let current = RefCell::new(String::new());
        let mut on_started = |index: usize, total: usize, name: &str| {
            *current.borrow_mut() = name.to_owned();
            events.emit(AppEvent::Upload(UploadEvent::ItemStarted {
                index,
                total,
                game_name: name.to_owned(),
            }));
        };
        let mut on_progress = |_file: &str, sent: u64, total: u64| {
            events.emit(AppEvent::Upload(UploadEvent::Progress {
                game_name: current.borrow().clone(),
                sent,
                total,
            }));
        };
        let mut on_event = |e: romhop_core::upload_game::UploadEvent| {
            let kind = if e.is_error {
                ActivityKind::Error
            } else {
                ActivityKind::UploadDone
            };
            let mut message = e.message;
            if e.needs_scan {
                message.push_str(", then scan the local library in Settings");
            }
            events.activity(kind, message.clone());
            events.emit(AppEvent::Upload(UploadEvent::Message {
                is_error: e.is_error,
                message,
            }));
        };
        let mut opts = UploadOptions {
            cancel: Some(cancel),
            progress: Some(&mut on_progress),
            on_event: Some(&mut on_event),
            on_item_started: Some(&mut on_started),
            ..Default::default()
        };
        let result = upload_jobs(&jobs, &client, &settings, &self.0.paths.mapping_cache_path, &mut opts);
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
