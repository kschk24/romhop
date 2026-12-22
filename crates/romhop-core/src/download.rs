//! Rom download into the ES-DE layout. Port of `download.py`.
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::cancel::CancelToken;
use crate::config::{Settings, roms_root_problem};
use crate::error::{Error, Result};
use crate::fsutil::{base_name, safe_component};
use crate::library::{norm, write_game};
use crate::local_index::index_local_library;
use crate::mapping_cache::{MappingCache, seed_entry};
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
    pub cancel: Option<&'a CancelToken>,
    /// KiB/s cap (0 = unlimited), re-read on every chunk so a caller can change it mid-download.
    pub rate_limit_kbps: RateLimitSource,
}

/// Source of the live rate limit; see [`fixed_limit`] for a constant one.
pub type RateLimitSource = std::sync::Arc<dyn Fn() -> u64 + Send + Sync>;

/// A constant cap (KiB/s, 0 = unlimited).
pub fn fixed_limit(kbps: u64) -> RateLimitSource {
    std::sync::Arc::new(move || kbps)
}

/// User-facing message for a failed rom download. A bare 404 from `/api/roms/<id>/content` means RomM has
/// the metadata but no file to serve; map that and auth failures to actionable text.
pub fn friendly_download_error(rom_name: &str, rom_id: i64, err: &Error) -> String {
    match err {
        Error::Http {
            status: code @ (401 | 403),
            ..
        } => format!(
            "RomM rejected the request ({}). The API token is invalid or lacks scope \
             - re-run login/setup with a valid token.",
            Error::http_status_line(*code)
        ),
        Error::Http { status: 404, .. } => format!(
            "RomM has no downloadable files for '{rom_name}' (id {rom_id}). \
             It looks unscanned/missing on the server - try a rescan in RomM."
        ),
        Error::Http { status, .. } => {
            format!("RomM returned HTTP {}.", Error::http_status_line(*status))
        }
        Error::Network(msg) => format!("Could not reach RomM: {msg}"),
        Error::Config(msg) => msg.clone(),
        other => other.to_string(),
    }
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

/// Flatten a zip into (basename, data), dropping RomM's own `.m3u` and `noload.txt` (rebuilt by `write_game`).
fn zip_to_files(payload: Vec<u8>) -> Result<Vec<(String, Vec<u8>)>> {
    let bad = |e: zip::result::ZipError| Error::Config(format!("invalid zip bundle: {e}"));
    let mut archive = zip::ZipArchive::new(Cursor::new(payload)).map_err(bad)?;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(bad)?;
        if entry.is_dir() {
            continue;
        }
        let name = base_name(&entry.name().map_err(bad)?.replace('\\', "/")).to_string();
        if name.to_lowercase().ends_with(".m3u") || name == NOLOAD {
            continue;
        }
        let mut data = Vec::new();
        entry
            .read_to_end(&mut data)
            .map_err(|e| Error::Config(format!("invalid zip bundle: {e}")))?;
        match files.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => slot.1 = data,
            None => files.push((name, data)),
        }
    }
    Ok(files)
}

/// Stream to `<system>/<name>.part`, then finalize (rename single file / extract multi-disc bundle via
/// `library::write_game`), add a `mapping_cache::seed_entry` and save the cache. Cancel -> Err(Cancelled), `.part` removed.
/// Returns the final path (single file) or the .m3u path.
pub fn download_rom(rom: &Rom, client: &RommClient, opts: DownloadOptions<'_>) -> Result<PathBuf> {
    if let Some(problem) = roms_root_problem(opts.roms_root) {
        return Err(Error::Config(problem));
    }
    let system = esde_system_for_slug(&rom.platform_slug, opts.overrides);
    let game_name = rom.fs_name_no_ext.as_str();
    let file_name = base_name(&rom.fs_name).to_string();
    if let Some(bad) = [&system, &file_name].into_iter().find(|n| !safe_component(n)) {
        return Err(Error::UnsafeName(bad.clone()));
    }
    let system_dir = opts.roms_root.join(&system);
    fs::create_dir_all(&system_dir).map_err(|e| Error::io(&system_dir, e))?;
    let part = system_dir.join(format!("{file_name}.part"));

    let meta = resume_meta_path(&part);
    let result = download_and_finalize(rom, client, opts, &system, game_name, &system_dir, &file_name, &part);
    // A dropped connection keeps `.part` + sidecar so the next attempt can continue with a Range request.
    // Everything else (done, cancel, other errors) leaves nothing behind.
    let keep = matches!(result, Err(Error::Network(_))) && meta.exists();
    if !keep {
        let _ = fs::remove_file(&part);
        let _ = fs::remove_file(&meta);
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
        cancel,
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
    match validator.filter(|_| can_resume) {
        Some(validator) => {
            let json = serde_json::to_vec(&ResumeMeta {
                size: full_size,
                validator,
            })?;
            fs::write(&meta, json).map_err(|e| Error::io(&meta, e))?;
        }
        None => {
            let _ = fs::remove_file(&meta);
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
        out.write_all(&buf[..n]).map_err(|e| Error::io(part, e))?;
        downloaded += n as u64;
        if let Some(cb) = on_progress.as_mut() {
            cb(downloaded, total);
        }
        limiter.tick(downloaded);
    }
    out.flush().map_err(|e| Error::io(part, e))?;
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
        let payload = fs::read(part).map_err(|e| Error::io(part, e))?;
        let files = zip_to_files(payload)?;
        let names: Vec<String> = files.iter().map(|(n, _)| n.clone()).collect();
        (write_game(roms_root, system, game_name, &files)?, names)
    } else {
        let target = system_dir.join(file_name);
        fs::rename(part, &target).map_err(|e| Error::io(&target, e))?;
        (target, vec![rom.fs_name.clone()])
    };

    cache.add(seed_entry(rom.id, system, game_name, &cache_files));
    cache.save()?;
    Ok(written)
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
    /// `message` is [`friendly_download_error`]; `error` is the raw cause for frontends with their own wording.
    ItemFailed {
        rom: &'a Rom,
        error: &'a Error,
        message: String,
    },
    /// This game alone was cancelled; the batch goes on.
    ItemCancelled {
        rom: &'a Rom,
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
    /// Token of one rom id: cancelling it passes over that game only. It replaces `cancel` while the game
    /// downloads, so stopping the whole batch has to cancel both.
    pub item_cancel: Option<&'a dyn Fn(i64) -> CancelToken>,
}

/// Download `roms` one after the other. An already-local game (same file name in the ES-DE layout) is mapped for
/// save sync instead of downloaded. Per-item failures are reported and counted, the batch goes on. The cache is
/// saved at the end. No printing: frontends turn `on_event` into text or UI events.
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
        let item = opts.item_cancel.map(|token| token(rom.id));
        if item.as_ref().is_some_and(|c| c.is_cancelled()) {
            on_event(BatchEvent::ItemCancelled { rom });
            continue;
        }
        on_event(BatchEvent::ItemStarted {
            rom,
            index: i + 1,
            total,
        });

        let system = esde_system_for_slug(&rom.platform_slug, &settings.platform_overrides);
        let locals = index_local_library(&settings.roms_root, &settings.platform_overrides, Some(&system));
        let target_keys = [norm(&rom.fs_name), norm(&rom.fs_name_no_ext)];
        if let Some(local) = locals.iter().find(|g| target_keys.contains(&g.match_key)) {
            cache.add(seed_entry(rom.id, &system, &rom.fs_name_no_ext, &local.file_names));
            let path = match local.file_names.first() {
                Some(f) => game_file_path(local, &settings.roms_root, f),
                None => settings.roms_root.join(&system).join(&rom.fs_name),
            };
            sum.skipped += 1;
            on_event(BatchEvent::AlreadyLocal { rom, path });
            continue;
        }

        let mut progress = |done: u64, total: Option<u64>| on_event(BatchEvent::Progress { rom, done, total });
        let result = download_rom(
            rom,
            client,
            DownloadOptions {
                roms_root: &settings.roms_root,
                cache,
                overrides: &settings.platform_overrides,
                is_multi_file: None,
                on_progress: Some(&mut progress),
                cancel: item.as_ref().or(opts.cancel),
                rate_limit_kbps: opts.rate_limit_kbps.clone(),
            },
        );
        match result {
            Ok(path) => {
                sum.downloaded += 1;
                on_event(BatchEvent::ItemFinished { rom, path });
            }
            Err(Error::Cancelled) if item.is_some() && !opts.cancel.is_some_and(|c| c.is_cancelled()) => {
                on_event(BatchEvent::ItemCancelled { rom });
            }
            Err(Error::Cancelled) => {
                sum.cancelled = true;
                on_event(BatchEvent::Cancelled);
                break;
            }
            Err(error) => {
                sum.failed += 1;
                let message = friendly_download_error(&rom.name, rom.id, &error);
                on_event(BatchEvent::ItemFailed {
                    rom,
                    error: &error,
                    message,
                });
            }
        }
    }
    cache.save()?;
    Ok(sum)
}
