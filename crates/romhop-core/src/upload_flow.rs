//! Upload orchestration shared by the CLI and the GUI: find unmatched local games, plan their RomM platforms,
//! create missing platforms, run the batch. Frontends only choose inputs (filters, picks) and show events.
use std::path::Path;

use serde_json::Value;

use crate::config::Settings;
use crate::error::{Error, Result};
use crate::local_index::{LocalGame, index_local_library, match_to_roms};
use crate::mapping_cache::MappingCache;
use crate::model::{Overrides, Rom};
use crate::romm_client::RommClient;
use crate::upload_discover::discover_uploadable;
use crate::upload_game::{UploadOptions, run_upload_batch};
use crate::upload_session::UploadSession;

/// `(game, RomM platform id, RomM platform slug)`: ready for [`upload_jobs`].
pub type UploadJob = (LocalGame, i64, String);

/// One uploadable local game and its RomM platform.
#[derive(Debug, Clone)]
pub struct UploadTarget {
    pub game: LocalGame,
    /// `None`: the platform does not exist on RomM yet and must be created first.
    pub platform_id: Option<i64>,
    /// RomM platform slug (existing: `slug`, else `fs_slug`, else the ES-DE dir; missing: the slug to create).
    pub slug: String,
    /// RomM's display name for an existing platform.
    pub platform_name: Option<String>,
}

impl UploadTarget {
    /// The job, when the platform already exists.
    pub fn job(&self) -> Option<UploadJob> {
        self.platform_id
            .map(|id| (self.game.clone(), id, self.slug.clone()))
    }
}

#[derive(Debug, Clone, Default)]
pub struct UploadPlan {
    /// Existing-platform games first, then games whose platform is missing (discovery order inside each group).
    pub targets: Vec<UploadTarget>,
    /// No RomM slug derivable.
    pub unresolvable: Vec<LocalGame>,
}

impl UploadPlan {
    /// Bucket `games` against RomM's platform list.
    pub fn new(games: &[LocalGame], romm_platforms: &[Value], overrides: &Overrides) -> Self {
        let cats = discover_uploadable(games, romm_platforms, overrides);
        let mut targets = Vec::new();
        for (game, platform) in cats.resolvable {
            let text = |k: &str| {
                platform
                    .get(k)
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
            };
            targets.push(UploadTarget {
                platform_id: Some(platform["id"].as_i64().unwrap_or_default()),
                slug: text("slug")
                    .or_else(|| platform.get("fs_slug").and_then(|v| v.as_str()))
                    .unwrap_or(&game.system)
                    .to_string(),
                platform_name: text("name").map(str::to_owned),
                game,
            });
        }
        for (game, slug) in cats.missing_platform {
            targets.push(UploadTarget {
                game,
                platform_id: None,
                slug,
                platform_name: None,
            });
        }
        UploadPlan {
            targets,
            unresolvable: cats.unresolvable,
        }
    }

    /// Jobs for games whose platform exists.
    pub fn existing_jobs(&self) -> Vec<UploadJob> {
        self.targets.iter().filter_map(UploadTarget::job).collect()
    }

    /// Games whose platform has to be created.
    pub fn missing(&self) -> Vec<UploadTarget> {
        self.targets
            .iter()
            .filter(|t| t.platform_id.is_none())
            .cloned()
            .collect()
    }
}

/// Local games RomM does not have yet (discovery only: nothing is seeded), plus the roms fetched on the way.
pub fn find_unmatched(
    client: &RommClient,
    settings: &Settings,
) -> Result<(Vec<LocalGame>, Vec<Rom>)> {
    let roms = client.list_roms(None)?;
    let locals = index_local_library(&settings.roms_root, &settings.platform_overrides, None);
    let unmatched = match_to_roms(&locals, &roms, &settings.platform_overrides).unmatched;
    Ok((unmatched, roms))
}

/// Result of trying to create a missing platform.
#[derive(Debug)]
pub enum PlatformEvent<'a> {
    Created { slug: &'a str, id: i64 },
    Failed { slug: &'a str, error: &'a Error },
}

/// Turn targets into jobs, creating missing platforms on RomM. A platform that cannot be created drops its game
/// (reported through `on_event`); existing platforms need no request.
pub fn resolve_jobs(
    client: &RommClient,
    targets: &[UploadTarget],
    on_event: &mut dyn FnMut(PlatformEvent<'_>),
) -> Vec<UploadJob> {
    let mut jobs = Vec::new();
    for target in targets {
        if let Some(job) = target.job() {
            jobs.push(job);
            continue;
        }
        match client.create_platform(&target.slug) {
            Ok(created) => {
                let id = created["id"].as_i64().unwrap_or_default();
                let slug = created["slug"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .or_else(|| created["fs_slug"].as_str())
                    .unwrap_or(&target.slug)
                    .to_string();
                on_event(PlatformEvent::Created {
                    slug: &target.slug,
                    id,
                });
                jobs.push((target.game.clone(), id, slug));
            }
            Err(error) => on_event(PlatformEvent::Failed {
                slug: &target.slug,
                error: &error,
            }),
        }
    }
    jobs
}

/// Upload `jobs`: loads the mapping cache, takes timeout and chunk size from `settings`, and keeps the crash-recovery
/// session beside the cache. `Ok(false)` = cancelled through `opts.cancel`.
pub fn upload_jobs(
    jobs: &[UploadJob],
    client: &RommClient,
    settings: &Settings,
    mapping_cache_path: &Path,
    opts: &mut UploadOptions<'_>,
) -> Result<bool> {
    let mut cache = MappingCache::load(mapping_cache_path)?;
    let session = UploadSession::beside(mapping_cache_path);
    opts.scan_timeout = std::time::Duration::from_secs(settings.scan_timeout_seconds.max(0) as u64);
    opts.chunk_size = settings.upload_chunk_size_mb.max(1) as u64 * (1 << 20);
    run_upload_batch(jobs, client, &settings.roms_root, &mut cache, &session, opts)
}
