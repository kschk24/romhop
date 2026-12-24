use std::collections::BTreeSet;
use std::sync::Arc;

use romhop_core::Rom;
use romhop_core::cover_cache::cover_bytes;
use romhop_core::library::local_game_dir;
use romhop_core::library_cache;
use romhop_core::local_index::downloaded_rom_ids;
use romhop_core::remove_local::{RemoveOptions, remove_games};

use super::{Shared, svc_err};
use crate::services::{LibraryService, RemoveSummary, RomDetail, ServiceError, ServiceResult};
use crate::vm::failure;

pub struct RealLibrary(pub(super) Arc<Shared>);

impl LibraryService for RealLibrary {
    fn remove_local(&self, roms: &[Rom], delete_saves: bool) -> ServiceResult<RemoveSummary> {
        let opts = RemoveOptions { delete_saves };
        remove_games(&self.0.settings(), &self.0.paths.mapping_cache_path, roms, &opts).map_err(svc_err)
    }

    fn list_roms(&self) -> ServiceResult<Vec<Rom>> {
        let (settings, client) = self.0.connect()?;
        let roms = client.list_roms(None).map_err(|e| {
            log::warn!("{e}");
            ServiceError(failure::library(&e))
        })?;
        self.0.names().update_from_roms(&roms);
        // Best effort: without the cache the next launch is only slower.
        let _ = library_cache::save(&self.0.library_cache_path(), &settings.romm_url, &roms);
        Ok(roms)
    }

    fn cached_roms(&self) -> Option<Vec<Rom>> {
        library_cache::load(&self.0.library_cache_path(), &self.0.settings().romm_url)
    }

    fn downloaded_ids(&self, roms: &[Rom]) -> BTreeSet<i64> {
        let settings = self.0.settings();
        if Shared::check_roms_root(&settings).is_err() {
            return BTreeSet::new();
        }
        downloaded_rom_ids(roms, &settings.roms_root, &settings.platform_overrides)
    }

    fn platform_name(&self, slug: &str) -> String {
        self.0.names().name_for(slug)
    }

    fn cover_bytes(&self, rom: &Rom) -> ServiceResult<Option<Vec<u8>>> {
        cover_bytes(&self.0.paths.cache_dir, rom, || Ok(self.0.connect()?.1))
    }

    fn rom_detail(&self, rom: &Rom) -> ServiceResult<RomDetail> {
        let (settings, client) = self.0.connect()?;
        let meta = client.get_rom_detail(rom.id).map_err(svc_err)?;
        let local_dir = if Shared::check_roms_root(&settings).is_ok() {
            local_game_dir(rom, Some(&settings.roms_root), &settings.platform_overrides)
        } else {
            None
        };
        Ok(RomDetail {
            summary: meta.summary,
            release_year: meta.release_year,
            genres: meta.genres,
            size_bytes: meta.file_size,
            romm_url: format!("{}/rom/{}", settings.romm_url.trim_end_matches('/'), rom.id),
            local_dir,
        })
    }
}
