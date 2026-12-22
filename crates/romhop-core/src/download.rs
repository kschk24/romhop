//! Rom download into the ES-DE layout. Port of `download.py`.
use std::fs;
use std::io::{BufReader, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::cancel::CancelToken;
use crate::config::{RomsRootIssue, Settings, roms_root_problem};
use crate::error::{Error, Result};
use crate::fsutil::{base_name, safe_component, sync_dir, tmp_path, write_atomic};
use crate::library::{GameWriter, norm};
use crate::local_index::index_local_library;
use crate::mapping_cache::{MappingCache, RomEntry, seed_entry, update};
use crate::model::{Overrides, Rom};
use crate::platform_map::esde_system_for_slug;
use crate::romm_client::RommClient;
use crate::romm_content::{ContentStream, ResumePoint};
use crate::upload_discover::game_file_path;

/// Rom files that are themselves archives: a zip payload IS the rom, not a server bundle.
const ARCHIVE_EXTS: [&str; 2] = [".zip", ".7z"];
const NOLOAD: &str = "noload.txt";
const CHUNK: usize = 64 * 1024;

/// Paces a download to a max rate. `kbps` is KiB/s (0 = unlimited), re-read on every tick so it can change mid-download.
/// `now`/`sleep` injectable for tests.
pub struct RateLimiter {
    pub(crate) kbps: Box<dyn Fn() -> u64 + Send>,
    pub(crate) now: Box<dyn Fn() -> Duration + Send>,
    pub(crate) sleep: Box<dyn Fn(Duration) + Send>,
    pub(crate) last_total: u64,
    pub(crate) last_time: Duration,
}

impl RateLimiter {
    pub fn new(kbps: Box<dyn Fn() -> u64 + Send>) -> Self {
        let start = Instant::now();
        Self::with_clock(kbps, Box::new(move || start.elapsed()), Box::new(std::thread::sleep))
    }

    pub fn with_clock(
        kbps: Box<dyn Fn() -> u64 + Send>,
        now: Box<dyn Fn() -> Duration + Send>,
        sleep: Box<dyn Fn(Duration) + Send>,
    ) -> Self {
        let last_time = now();
        Self {
            kbps,
            now,
            sleep,
            last_total: 0,
            last_time,
        }
    }

    /// Call after each chunk with the cumulative byte count; sleeps the shortfall (token-bucket style).
    /// Each segment is priced at the cap in effect when it arrived.
    pub fn tick(&mut self, downloaded_total: u64) {
        let delta = downloaded_total.saturating_sub(self.last_total);
        let limit = (self.kbps)() as f64 * 1024.0;
        if limit > 0.0 && delta > 0 {
            let needed = Duration::from_secs_f64(delta as f64 / limit);
            let actual = (self.now)().saturating_sub(self.last_time);
            if needed > actual {
                (self.sleep)(needed - actual);
            }
        }
        self.last_total = downloaded_total;
        self.last_time = (self.now)();
    }
}

pub struct DownloadOptions<'a> {
    pub roms_root: &'a Path,
    pub cache: &'a mut MappingCache,
    pub overrides: &'a Overrides,
    /// None = decide from the rom (`has_multiple_files`) and the payload head (zip/7z single-file vs server bundle).
    pub is_multi_file: Option<bool>,
    /// (downloaded, total)
    pub on_progress: Option<&'a mut dyn FnMut(u64, Option<u64>)>,
    /// All bytes are there and the game gets unpacked, whether or not its size was known. A `cancel` set while
    /// this runs still counts; from then on `cancel` and `pause` are ignored.
    pub on_received: Option<&'a mut dyn FnMut()>,
    pub cancel: Option<&'a CancelToken>,
    /// Like `cancel`, but keeps the partial file. If both are set, `cancel` wins.
    pub pause: Option<&'a CancelToken>,
    /// KiB/s cap (0 = unlimited), re-read on every chunk so a caller can change it mid-download.
    pub rate_limit_kbps: RateLimitSource,
}

/// Source of the live rate limit; see [`fixed_limit`] for a constant one.
pub type RateLimitSource = std::sync::Arc<dyn Fn() -> u64 + Send + Sync>;

/// A constant cap (KiB/s, 0 = unlimited).
pub fn fixed_limit(kbps: u64) -> RateLimitSource {
    std::sync::Arc::new(move || kbps)
}

/// Multi-file/disc bundle (subfolder + .m3u) or single flat rom, given the first payload bytes.
fn is_multi_disc_head(rom: &Rom, head: &[u8]) -> bool {
    let ext = Path::new(&rom.fs_name)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
        .unwrap_or_default();
    if rom.has_multiple_files || ext == ".m3u" {
        return true;
    }
    if ARCHIVE_EXTS.contains(&ext.as_str()) {
        return false; // the rom is its own archive; keep it flat
    }
    head.starts_with(b"PK")
}

/// Extract a server bundle from disk, one entry at a time, dropping RomM's own `.m3u` and `noload.txt`
/// (rebuilt by [`GameWriter`]). Returns the written `.m3u` and the disc file names.
fn extract_bundle(part: &Path, roms_root: &Path, system: &str, game_name: &str) -> Result<(PathBuf, Vec<String>)> {
    let bad = |e: zip::result::ZipError| Error::Config(format!("invalid zip bundle: {e}"));
    let file = fs::File::open(part).map_err(|e| Error::io(part, e))?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file)).map_err(bad)?;
    let mut writer = GameWriter::new(roms_root, system, game_name)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(bad)?;
        if entry.is_dir() {
            continue;
        }
        let name = base_name(&entry.name().map_err(bad)?.replace('\\', "/")).to_string();
        if name.to_lowercase().ends_with(".m3u") || name == NOLOAD {
            continue;
        }
        writer.add(&name, &mut entry)?;
    }
    let names = writer.names().to_vec();
    Ok((writer.finish()?, names))
}

/// ES-DE system dir and file name of `rom`, both checked to be safe path components.
fn target_names(rom: &Rom, overrides: &Overrides) -> Result<(String, String)> {
    let system = esde_system_for_slug(&rom.platform_slug, overrides);
    let file_name = base_name(&rom.fs_name).to_string();
    if let Some(bad) = [&system, &file_name].into_iter().find(|n| !safe_component(n)) {
        return Err(Error::UnsafeName(bad.clone()));
    }
    Ok((system, file_name))
}

fn part_path(system_dir: &Path, file_name: &str) -> PathBuf {
    system_dir.join(format!("{file_name}.part"))
}

/// Where the partial file of `rom` goes, below the ROMs folder: games of two platforms can share it.
pub(crate) fn partial_target(rom: &Rom, overrides: &Overrides) -> Option<(String, String)> {
    target_names(rom, overrides).ok()
}

/// Delete the partial file (and its sidecar) of a game that will not be downloaded any further.
pub fn discard_partial(rom: &Rom, settings: &Settings) -> Result<()> {
    // Without a ROMs folder there is nowhere a partial file could be; the path would start at the current directory.
    if matches!(roms_root_problem(&settings.roms_root), Some(RomsRootIssue::NotSet)) {
        return Ok(());
    }
    let (system, file_name) = target_names(rom, &settings.platform_overrides)?;
    let part = part_path(&settings.roms_root.join(system), &file_name);
    remove_resume_meta(&resume_meta_path(&part));
    remove_if_there(&part)
}

/// Bytes on disk and the whole size of a game whose download can be continued.
pub(crate) fn partial_size(rom: &Rom, settings: &Settings) -> Option<(u64, Option<u64>)> {
    if matches!(roms_root_problem(&settings.roms_root), Some(RomsRootIssue::NotSet)) {
        return None;
    }
    let (system, file_name) = target_names(rom, &settings.platform_overrides).ok()?;
    let part = part_path(&settings.roms_root.join(system), &file_name);
    let point = load_resume(&part, &resume_meta_path(&part))?;
    Some((point.offset, rom.fs_size_bytes))
}

fn remove_if_there(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(Error::io(path, e)),
        _ => Ok(()),
    }
}

/// The sidecar, and the temp file a kill during its write can leave. Best effort: their names are longer than
/// the game's and can be too long for the disk, and a sidecar without its `.part` resumes nothing.
fn remove_resume_meta(meta: &Path) {
    let _ = fs::remove_file(meta);
    let _ = fs::remove_file(tmp_path(meta));
}

/// Ends of a download after which a later attempt can continue the partial file.
fn keeps_partial(e: &Error) -> bool {
    match e {
        Error::Network(_) | Error::Paused | Error::InsufficientScope { .. } => true,
        // A rejected token (401, 403) is fixed in Settings; the file on the server is still the same.
        Error::Http { status, .. } => matches!(status, 401 | 403 | 500..600),
        Error::Io { source, .. } => source.kind() == ErrorKind::StorageFull,
        _ => false,
    }
}

/// Stream to `<system>/<name>.part`, then finalize (rename single file / extract multi-disc bundle via
/// `library::GameWriter`), add a `mapping_cache::seed_entry` and save the cache. Cancel -> Err(Cancelled), `.part` removed.
/// Pause -> Err(Paused), `.part` kept if resumable (see `keeps_partial`); once all bytes are there it is ignored.
/// Returns the final path (single file) or the .m3u path.
pub fn download_rom(rom: &Rom, client: &RommClient, opts: DownloadOptions<'_>) -> Result<PathBuf> {
    if let Some(problem) = roms_root_problem(opts.roms_root) {
        return Err(Error::RomsRoot(problem));
    }
    let (system, file_name) = target_names(rom, opts.overrides)?;
    let game_name = rom.fs_name_no_ext.as_str();
    let system_dir = opts.roms_root.join(&system);
    fs::create_dir_all(&system_dir).map_err(|e| Error::io(&system_dir, e))?;
    let part = part_path(&system_dir, &file_name);

    let meta = resume_meta_path(&part);
    let result = download_and_finalize(rom, client, opts, &system, game_name, &system_dir, &file_name, &part);
    // Some failures keep `.part` + sidecar so the next attempt can continue with a Range request. Without both
    // there is nothing to continue. Everything else (done, cancel, other errors) leaves nothing behind.
    let keep = result.as_ref().is_err_and(keeps_partial) && meta.exists() && part.exists();
    if !keep {
        let _ = fs::remove_file(&part);
        remove_resume_meta(&meta);
    }
    result
}

/// What the `.part` file is a prefix of: lets a later attempt ask for the rest only (`Range` + `If-Range`).
#[derive(serde::Serialize, serde::Deserialize)]
struct ResumeMeta {
    /// Size of the whole file, if the server said.
    size: Option<u64>,
    /// ETag or Last-Modified of the file the bytes came from.
    validator: String,
}

fn resume_meta_path(part: &Path) -> PathBuf {
    let mut name = part.as_os_str().to_owned();
    name.push(".json");
    PathBuf::from(name)
}

/// Single-file roms only: a multi-disc server bundle is a zip made on the fly, so a prefix of it is worthless.
fn resumable(rom: &Rom, is_multi_file: Option<bool>) -> bool {
    let m3u = Path::new(&rom.fs_name)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("m3u"));
    !rom.has_multiple_files && !m3u && is_multi_file != Some(true)
}

/// The `.part` prefix and its sidecar, when both are usable and the file is not already complete.
fn load_resume(part: &Path, meta: &Path) -> Option<ResumePoint> {
    let m: ResumeMeta = serde_json::from_slice(&fs::read(meta).ok()?).ok()?;
    let offset = fs::metadata(part).ok()?.len();
    let short = m.size.is_none_or(|s| offset < s);
    (offset > 0 && short && !m.validator.is_empty()).then_some(ResumePoint {
        offset,
        validator: m.validator,
    })
}

#[allow(clippy::too_many_arguments)]
fn download_and_finalize(
    rom: &Rom,
    client: &RommClient,
    opts: DownloadOptions<'_>,
    system: &str,
    game_name: &str,
    system_dir: &Path,
    file_name: &str,
    part: &Path,
) -> Result<PathBuf> {
    let DownloadOptions {
        roms_root,
        cache,
        is_multi_file,
        mut on_progress,
        on_received,
        cancel,
        pause,
        rate_limit_kbps,
        ..
    } = opts;
    let mut limiter = RateLimiter::new(Box::new(move || rate_limit_kbps()));

    let can_resume = resumable(rom, is_multi_file);
    let meta = resume_meta_path(part);
    let point = if can_resume { load_resume(part, &meta) } else { None };
    let ContentStream {
        mut stream,
        resumed,
        full_size,
        validator,
    } = match client.stream_rom_content_from(rom.id, &rom.fs_name, point.as_ref()) {
        // Range not satisfiable (the prefix is longer than the file now): start over.
        Err(Error::Http { status: 416, .. }) if point.is_some() => {
            client.stream_rom_content_from(rom.id, &rom.fs_name, None)?
        }
        other => other?,
    };
    let mut downloaded = match (&point, resumed) {
        (Some(p), true) => p.offset,
        _ => 0,
    };
    let mut out = if resumed {
        fs::OpenOptions::new().append(true).open(part)
    } else {
        fs::File::create(part)
    }
    .map_err(|e| Error::io(part, e))?;
    // A resumed download already has its sidecar; writing it again could only lose it (disk still full).
    if !resumed {
        match validator.filter(|_| can_resume) {
            Some(validator) => {
                let json = serde_json::to_vec(&ResumeMeta {
                    size: full_size,
                    validator,
                })?;
                // Without it the download cannot be continued; it can still be finished.
                if let Err(e) = write_atomic(&meta, &json) {
                    log::warn!("rom {} cannot be resumed: {e}", rom.id);
                    remove_resume_meta(&meta);
                }
            }
            None => remove_resume_meta(&meta),
        }
    }
    let total = full_size.or(stream.total);
    limiter.last_total = downloaded;
    let mut buf = vec![0u8; CHUNK];
    loop {
        let n = stream
            .reader
            .read(&mut buf)
            .map_err(|e| Error::Network(e.to_string()))?;
        if n == 0 {
            break;
        }
        if cancel.is_some_and(|c| c.is_cancelled()) {
            return Err(Error::Cancelled);
        }
        if pause.is_some_and(|p| p.is_cancelled()) {
            return Err(Error::Paused);
        }
        out.write_all(&buf[..n]).map_err(|e| Error::io(part, e))?;
        downloaded += n as u64;
        if let Some(cb) = on_progress.as_mut() {
            cb(downloaded, total);
        }
        limiter.tick(downloaded);
    }
    if let Some(received) = on_received {
        received();
    }
    // Set after the last chunk: the loop above looks only while there is more.
    if cancel.is_some_and(|c| c.is_cancelled()) {
        return Err(Error::Cancelled);
    }
    // On disk before the rename makes the game count as downloaded. After `received`: it can take a while.
    out.sync_all().map_err(|e| Error::io(part, e))?;
    drop(out);

    let multi = match is_multi_file {
        Some(v) => v,
        None => {
            let mut head = [0u8; 2];
            let mut f = fs::File::open(part).map_err(|e| Error::io(part, e))?;
            let n = f.read(&mut head).map_err(|e| Error::io(part, e))?;
            is_multi_disc_head(rom, &head[..n])
        }
    };

    let (written, cache_files) = if multi {
        extract_bundle(part, roms_root, system, game_name)?
    } else {
        let target = system_dir.join(file_name);
        fs::rename(part, &target).map_err(|e| Error::io(&target, e))?;
        sync_dir(system_dir);
        (target, vec![rom.fs_name.clone()])
    };

    remember(cache, seed_entry(rom.id, system, game_name, &cache_files))?;
    Ok(written)
}

/// Add `entry` to the cache file, keeping what others wrote since `cache` was loaded.
fn remember(cache: &mut MappingCache, entry: RomEntry) -> Result<()> {
    *cache = update(&cache.path, |fresh| fresh.add(entry))?;
    Ok(())
}

/// What [`download_game`] did; the path is the game's first local file or its `.m3u`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameOutcome {
    Downloaded(PathBuf),
    AlreadyLocal(PathBuf),
}

pub struct GameOptions<'a> {
    pub rate_limit_kbps: RateLimitSource,
    pub cancel: Option<&'a CancelToken>,
    pub pause: Option<&'a CancelToken>,
    /// (downloaded, total)
    pub on_progress: &'a mut dyn FnMut(u64, Option<u64>),
    /// See [`DownloadOptions::on_received`].
    pub on_received: Option<&'a mut dyn FnMut()>,
}

/// One game: an already-local one (same file name in the ES-DE layout) is only mapped for save sync, any other is
/// downloaded with [`download_rom`]. Either way the mapping is saved.
pub fn download_game(
    rom: &Rom,
    client: &RommClient,
    settings: &Settings,
    cache: &mut MappingCache,
    opts: GameOptions<'_>,
) -> Result<GameOutcome> {
    let system = esde_system_for_slug(&rom.platform_slug, &settings.platform_overrides);
    let locals = index_local_library(&settings.roms_root, &settings.platform_overrides, Some(&system));
    let target_keys = [norm(&rom.fs_name), norm(&rom.fs_name_no_ext)];
    if let Some(local) = locals.iter().find(|g| target_keys.contains(&g.match_key)) {
        remember(
            cache,
            seed_entry(rom.id, &system, &rom.fs_name_no_ext, &local.file_names),
        )?;
        // Left by a download that stopped before the game got here another way.
        if let Err(e) = discard_partial(rom, settings) {
            log::warn!("partial file of rom {} not deleted: {e}", rom.id);
        }
        let path = match local.file_names.first() {
            Some(f) => game_file_path(local, &settings.roms_root, f),
            None => settings.roms_root.join(&system).join(&rom.fs_name),
        };
        return Ok(GameOutcome::AlreadyLocal(path));
    }
    let written = download_rom(
        rom,
        client,
        DownloadOptions {
            roms_root: &settings.roms_root,
            cache,
            overrides: &settings.platform_overrides,
            is_multi_file: None,
            on_progress: Some(opts.on_progress),
            on_received: opts.on_received.map(|received| received as _),
            cancel: opts.cancel,
            pause: opts.pause,
            rate_limit_kbps: opts.rate_limit_kbps,
        },
    )?;
    Ok(GameOutcome::Downloaded(written))
}

/// Progress of [`download_batch`]. Borrowed data lives only for the callback.
#[derive(Debug)]
pub enum BatchEvent<'a> {
    /// About to handle `rom` (`index` is 1-based). Sent for every item, also ones that end up skipped.
    ItemStarted {
        rom: &'a Rom,
        index: usize,
        total: usize,
    },
    /// Bytes of the current item.
    Progress {
        rom: &'a Rom,
        done: u64,
        total: Option<u64>,
    },
    /// The game is already in the ES-DE library: the mapping cache was seeded for save sync, nothing downloaded.
    /// `path` is its first local file.
    AlreadyLocal {
        rom: &'a Rom,
        path: PathBuf,
    },
    ItemFinished {
        rom: &'a Rom,
        path: PathBuf,
    },
    /// Frontends word `error` (see `http_error::classify_download`).
    ItemFailed {
        rom: &'a Rom,
        error: &'a Error,
    },
    /// The cancel token fired; the rest of the batch is dropped.
    Cancelled,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadBatchSummary {
    pub downloaded: usize,
    /// Already local (mapped, not downloaded).
    pub skipped: usize,
    pub failed: usize,
    pub cancelled: bool,
}

pub struct BatchOptions<'a> {
    pub rate_limit_kbps: RateLimitSource,
    pub cancel: Option<&'a CancelToken>,
}

/// [`download_game`] for `roms`, one after the other. Per-item failures are reported and counted, the batch goes on.
/// The cache is saved after each game. No printing: frontends turn `on_event` into text or UI events.
pub fn download_batch(
    roms: &[Rom],
    client: &RommClient,
    settings: &Settings,
    cache: &mut MappingCache,
    opts: BatchOptions<'_>,
    on_event: &mut dyn FnMut(BatchEvent<'_>),
) -> Result<DownloadBatchSummary> {
    let total = roms.len();
    let mut sum = DownloadBatchSummary::default();
    for (i, rom) in roms.iter().enumerate() {
        if opts.cancel.is_some_and(|c| c.is_cancelled()) {
            sum.cancelled = true;
            on_event(BatchEvent::Cancelled);
            break;
        }
        log::info!("download {}/{total} started: {} (rom {})", i + 1, rom.name, rom.id);
        on_event(BatchEvent::ItemStarted {
            rom,
            index: i + 1,
            total,
        });

        let mut progress = |done: u64, total: Option<u64>| on_event(BatchEvent::Progress { rom, done, total });
        let result = download_game(
            rom,
            client,
            settings,
            cache,
            GameOptions {
                rate_limit_kbps: opts.rate_limit_kbps.clone(),
                cancel: opts.cancel,
                pause: None,
                on_progress: &mut progress,
                on_received: None,
            },
        );
        match result {
            Ok(GameOutcome::AlreadyLocal(path)) => {
                sum.skipped += 1;
                log::info!("rom {} already local: {}", rom.id, path.display());
                on_event(BatchEvent::AlreadyLocal { rom, path });
            }
            Ok(GameOutcome::Downloaded(path)) => {
                sum.downloaded += 1;
                log::info!("rom {} downloaded to {}", rom.id, path.display());
                on_event(BatchEvent::ItemFinished { rom, path });
            }
            Err(Error::Cancelled) => {
                sum.cancelled = true;
                on_event(BatchEvent::Cancelled);
                break;
            }
            Err(error) => {
                sum.failed += 1;
                log::warn!("rom {} failed: {error}", rom.id);
                on_event(BatchEvent::ItemFailed { rom, error: &error });
            }
        }
    }
    log::info!("download batch done: {sum:?}");
    Ok(sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_full_keeps_the_part() {
        let http = |status| Error::Http {
            status,
            body: String::new(),
        };
        let disk_full = Error::io("Big.gba.part", std::io::ErrorKind::StorageFull.into());
        for e in [
            Error::Network("reset".into()),
            Error::Paused,
            http(401),
            http(403),
            Error::InsufficientScope {
                scope: "roms.read".into(),
            },
            http(500),
            http(503),
            disk_full,
        ] {
            assert!(keeps_partial(&e), "{e:?}");
        }
        let denied = Error::io("Big.gba.part", std::io::ErrorKind::PermissionDenied.into());
        for e in [Error::Cancelled, http(400), http(404), http(416), denied] {
            assert!(!keeps_partial(&e), "{e:?}");
        }
    }
}
