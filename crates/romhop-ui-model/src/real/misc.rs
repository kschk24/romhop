use std::sync::Arc;

use romhop_core::mapping_cache::MappingCache;
use romhop_core::pull::{PullItem, PullOptions, pull_games};
use romhop_core::scan::run_scan;
use romhop_core::update::Updater;

use super::{Shared, svc_err};
use crate::events::{ActivityKind, AppEvent, EventSink, UpdateEvent};
use crate::services::*;
use crate::vm::conflict::{ConflictChoice, PullConflict};

pub struct RealPull(pub(super) Arc<Shared>);

impl PullService for RealPull {
    fn pull(
        &self,
        rom_ids: &[i64],
        resolve: &(dyn Fn(&PullConflict) -> ConflictChoice + Sync),
        events: &EventSink,
    ) -> ServiceResult<PullSummary> {
        let (settings, client) = self.0.connect()?;
        let cache = MappingCache::load(&self.0.paths.mapping_cache_path).map_err(svc_err)?;
        let entries: Vec<_> = cache
            .entries()
            .into_iter()
            .filter(|e| rom_ids.contains(&e.rom_id))
            .collect();
        if entries.is_empty() {
            return Err(ServiceError(
                "This game is not in the local library cache yet. Download it or run Scan first.".into(),
            ));
        }
        let mut opts = PullOptions {
            take_remote: false,
            on_conflict: Some(Box::new(|item: &PullItem, _path, mtime| {
                let conflict = PullConflict {
                    file_name: item.file_name.clone(),
                    local_modified: mtime,
                    remote_updated: item.remote_updated.clone(),
                };
                resolve(&conflict) == ConflictChoice::UseRemote
            })),
            on_written: None,
            on_error: Some(Box::new(|path, e| {
                events.activity(ActivityKind::Error, format!("Could not write {}: {e}", path.display()));
            })),
        };
        let s = pull_games(&client, &entries, &settings, &mut opts).map_err(svc_err)?;
        Ok(PullSummary {
            written: s.written,
            skipped: s.skipped,
            kept: s.kept,
            failed: s.failed,
            missing: s.missing,
        })
    }
}

pub struct RealScan(pub(super) Arc<Shared>);

impl ScanService for RealScan {
    fn scan(&self) -> ServiceResult<ScanSummary> {
        let (settings, client) = self.0.connect()?;
        let mut cache = MappingCache::load(&self.0.paths.mapping_cache_path).map_err(svc_err)?;
        // Private names copy: the scan holds it across network calls, the shared one stays readable.
        let mut names = self.0.fresh_names();
        let result = run_scan(&client, &mut cache, &mut names, &settings).map_err(svc_err)?;
        self.0.reload_names();
        Ok(ScanSummary {
            matched: result.matched.len(),
            unmatched: result
                .unmatched
                .iter()
                .map(|g| UnmatchedGame {
                    game_name: g.game_name.clone(),
                    system: g.system.clone(),
                    platform_slug: g.system.clone(),
                })
                .collect(),
            collisions: result.collisions.len(),
        })
    }
}

/// Maps the core updater to banner events.
pub struct RealUpdate(pub(super) Updater);

impl UpdateService for RealUpdate {
    fn check(&self, include_prereleases: bool) -> ServiceResult<Option<UpdateInfo>> {
        let release = self.0.check(include_prereleases).map_err(svc_err)?;
        Ok(release.map(|r| UpdateInfo {
            version: r.version,
            prerelease: r.prerelease,
            notes_url: r.notes_url,
        }))
    }
    fn install(&self, info: &UpdateInfo, events: &EventSink) -> ServiceResult<()> {
        let mut shown = None;
        self.0
            .download(&info.version, &mut |done, total| {
                let Some(total) = total.filter(|t| *t > 0) else {
                    return;
                };
                let percent = (done.saturating_mul(100) / total).min(100) as u8;
                if shown.replace(percent) != Some(percent) {
                    events.emit(AppEvent::Update(UpdateEvent::Downloading { percent }));
                }
            })
            .map_err(svc_err)?;
        events.emit(AppEvent::Update(UpdateEvent::ReadyToRestart));
        Ok(())
    }
    fn restart(&self) -> ServiceResult<()> {
        self.0.restart().map_err(svc_err)
    }
    fn apply_on_quit(&self) {
        // Core logs the outcome; there is no window left to show it in.
        let _ = self.0.install_staged();
    }
}
