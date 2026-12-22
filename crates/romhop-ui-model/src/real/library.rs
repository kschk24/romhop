use std::collections::BTreeSet;
use std::sync::Arc;

use romhop_core::Rom;
use romhop_core::library::local_game_dir;
use romhop_core::library_cache;
use romhop_core::local_index::downloaded_rom_ids;
use romhop_core::mapping_cache::MappingCache;
use romhop_core::remove_local::{RemoveOptions, remove_local};

use super::{Shared, svc_err};
use crate::services::{LibraryService, RemoveSummary, RomDetail, ServiceResult};

pub struct RealLibrary(pub(super) Arc<Shared>);

impl LibraryService for RealLibrary {
    fn remove_local(&self, roms: &[Rom], delete_saves: bool) -> ServiceResult<RemoveSummary> {
        let settings = self.0.settings();
        let mut cache = MappingCache::load(&self.0.paths.mapping_cache_path).map_err(svc_err)?;
        let opts = RemoveOptions { delete_saves };
        let mut summary = RemoveSummary::default();
        let mut kept = BTreeSet::new();
        for rom in roms {
            let report = remove_local(&settings, &mut cache, rom, &opts);
            summary.files_removed += report.files_removed;
            summary.saves_removed += report.saves_removed;
            kept.extend(report.saves_kept);
            if report.errors.is_empty() {
                summary.games_removed += 1;
                summary.removed_ids.push(rom.id);
            }
            summary
                .errors
                .extend(report.errors.into_iter().map(|e| format!("{}: {e}", rom.name)));
        }
        cache.save().map_err(svc_err)?;
        // A later game of the same batch may have deleted a file an earlier one kept.
        summary.saves_kept = kept.iter().filter(|p| p.exists()).count();
        Ok(summary)
    }

    fn list_roms(&self) -> ServiceResult<Vec<Rom>> {
        let (settings, client) = self.0.connect()?;
        let roms = client.list_roms(None).map_err(svc_err)?;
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
        let Some(url) = rom.url_cover.as_deref().filter(|u| !u.is_empty()) else {
            return Ok(None);
        };
        let dest = self.0.paths.cache_dir.join("covers").join(format!("{}.img", rom.id));
        // A zero-byte file is a truncated earlier write: refetch instead of serving it forever.
        if let Ok(bytes) = std::fs::read(&dest)
            && !bytes.is_empty()
        {
            return Ok(Some(bytes));
        }
        let (_, client) = self.0.connect()?;
        let bytes = client.download_cover(url).map_err(svc_err)?;
        if let Some(dir) = dest.parent() {
            // Caching is best effort: a read-only cache dir must not hide the cover.
            let _ = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&dest, &bytes));
        }
        Ok(Some(bytes))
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
            release_year: meta.release_date.as_deref().and_then(year_of),
            genres: meta.genres,
            size_bytes: meta.file_size,
            romm_url: format!("{}/rom/{}", settings.romm_url.trim_end_matches('/'), rom.id),
            local_dir,
        })
    }
}

/// First run of four digits that looks like a year in a release-date string ("1994-06-01", "Jun 1, 1994").
fn year_of(date: &str) -> Option<i32> {
    let bytes = date.as_bytes();
    (0..bytes.len().saturating_sub(3))
        .filter(|&i| bytes[i..i + 4].iter().all(u8::is_ascii_digit))
        .filter(|&i| i == 0 || !bytes[i - 1].is_ascii_digit())
        .filter(|&i| bytes.get(i + 4).is_none_or(|b| !b.is_ascii_digit()))
        .find_map(|i| date[i..i + 4].parse().ok())
}

#[cfg(test)]
mod tests {
    use super::year_of;

    #[test]
    fn finds_the_year() {
        assert_eq!(year_of("1994-06-01"), Some(1994));
        assert_eq!(year_of("Jun 1, 1994"), Some(1994));
        assert_eq!(year_of("1994"), Some(1994));
        assert_eq!(year_of("n/a"), None);
        assert_eq!(year_of("123456"), None);
    }
}
