//! Port of `romm_client.py` (list/ping/platforms). Sync, `ureq` 3. Content streaming lives in `romm_content.rs`.
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::model::Rom;

/// Longest silence tolerated on any single read or write. Restarts with every byte moved, so long transfers pass.
const IO_TIMEOUT: Duration = Duration::from_secs(60);
/// `/complete` answers only after the server has assembled the whole file.
const COMPLETE_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// Rows per `/api/roms` page. The server caps `limit`; paging continues until `total`.
/// One large page: a request costs the server about a second however small it is.
const PAGE_SIZE: u64 = 1000;
/// Body cap for JSON responses. ureq's default (10 MiB) is too small for a full rom list.
const JSON_BODY_LIMIT: u64 = 256 << 20;

/// Detail-panel metadata of one rom (`get_rom_detail`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RomMeta {
    pub summary: Option<String>,
    pub release_year: Option<i32>,
    pub genres: Vec<String>,
    pub file_size: Option<u64>,
}

pub struct RommClient {
    pub(crate) agent: ureq::Agent,
    pub(crate) base_url: String,
    pub(crate) token: String,
    pub(crate) complete_timeout: Duration,
}

impl RommClient {
    /// Agent does NOT turn HTTP status into errors (`http_status_as_error(false)`): callers map status to `Error::Http`.
    /// Trailing `/` of `base_url` is trimmed. Empty `token` sends no Authorization header.
    pub fn new(base_url: &str, token: &str) -> Self {
        crate::diag::register(base_url, token);
        RommClient {
            agent: agent(IO_TIMEOUT),
            complete_timeout: COMPLETE_TIMEOUT,
            base_url: base_url.trim_end_matches('/').to_string(),
            token: token.to_string(),
        }
    }
    /// Shorten the network limits (tests): `io` = longest silence per read/write, `complete` = `/complete` budget.
    pub fn set_timeouts(&mut self, io: Duration, complete: Duration) {
        self.agent = agent(io);
        self.complete_timeout = complete;
    }
    pub fn set_token(&mut self, token: &str) {
        crate::diag::register("", token);
        self.token = token.to_string();
    }
    /// `base_url + path`.
    /// Server-provided paths (covers, `?ts=2025-06-01 12:34:56`) may hold characters invalid in a URI.
    pub(crate) fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, encode_uri(path))
    }
    /// `Some("Bearer <token>")` when a token is set.
    pub(crate) fn auth_header(&self) -> Option<String> {
        (!self.token.is_empty()).then(|| format!("Bearer {}", self.token))
    }

    /// GET /api/roms?limit=1&offset=0; any HTTP error -> Err.
    pub fn ping(&self) -> Result<()> {
        self.send_get("/api/roms", &[("limit", "1"), ("offset", "0")])?;
        Ok(())
    }

    /// Paginated GET /api/roms (the server may cap a page below `PAGE_SIZE`; a full page is tens of MiB), optional `search_term`.
    pub fn list_roms(&self, search_term: Option<&str>) -> Result<Vec<Rom>> {
        let mut roms = Vec::new();
        let mut offset: u64 = 0;
        let limit_s = PAGE_SIZE.to_string();
        loop {
            let offset_s = offset.to_string();
            let mut query = vec![("limit", limit_s.as_str()), ("offset", offset_s.as_str())];
            if let Some(term) = search_term.filter(|t| !t.is_empty()) {
                query.push(("search_term", term));
            }
            // Typed, never through `Value`: a page is tens of MiB and most of its fields are not kept. An untyped
            // tree of it costs hundreds of MiB that glibc does not give back to the OS.
            let text = self.get_text("/api/roms", &query)?;
            // Real RomM wraps pages as {items, total, ...}; a bare list is tolerated too.
            let (items, total) = if text.trim_start().starts_with('[') {
                (serde_json::from_str::<Vec<RawRom>>(&text)?, None)
            } else {
                let page: RomPage = serde_json::from_str(&text)?;
                (page.items, page.total)
            };
            let count = items.len();
            roms.extend(items.into_iter().map(Rom::from));
            offset += count as u64;
            let more = count > 0 && matches!(total, Some(t) if offset < t);
            if !more {
                break;
            }
        }
        Ok(roms)
    }

    /// GET /api/roms/{id}: extra metadata for the detail panel. Every field is optional on the server.
    /// Key names (`first_release_date_string`, `fs_size_bytes`) follow the Python client (unverified against a live server).
    pub fn get_rom_detail(&self, rom_id: i64) -> Result<RomMeta> {
        let item: Value = self.get_json(&format!("/api/roms/{rom_id}"), &[])?;
        let text = |key: &str| {
            item.get(key)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let genres = item
            .get("genres")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|g| match g {
                Value::String(s) => Some(s.clone()),
                Value::Object(o) => o.get("name").and_then(Value::as_str).map(str::to_owned),
                _ => None,
            })
            .filter(|s| !s.is_empty())
            .collect();
        Ok(RomMeta {
            summary: text("summary"),
            release_year: text("first_release_date_string").as_deref().and_then(year_of),
            genres,
            file_size: item.get("fs_size_bytes").and_then(Value::as_u64),
        })
    }

    /// GET /api/platforms (needs scope platforms.read; 403 -> Err(Http)).
    pub fn list_platforms(&self) -> Result<Vec<Value>> {
        let platforms: Value = self.get_json("/api/platforms", &[])?;
        Ok(serde_json::from_value(platforms)?)
    }

    /// GET with query pairs and the bearer header. Any 4xx/5xx -> `Error::Http`.
    pub(crate) fn send_get(&self, path: &str, query: &[(&str, &str)]) -> Result<ureq::http::Response<ureq::Body>> {
        self.send_get_with_headers(path, query, &[])
    }

    /// [`send_get`](Self::send_get) plus extra request headers (e.g. `Range`).
    pub(crate) fn send_get_with_headers(
        &self,
        path: &str,
        query: &[(&str, &str)],
        headers: &[(&str, &str)],
    ) -> Result<ureq::http::Response<ureq::Body>> {
        let mut req = self.agent.get(&self.url(path));
        for (key, value) in query {
            req = req.query(*key, *value);
        }
        for (key, value) in headers {
            req = req.header(*key, *value);
        }
        if let Some(header) = self.auth_header() {
            req = req.header("Authorization", header.as_str());
        }
        let mut resp = req.call().map_err(|e| {
            log::debug!("GET {path} failed: {e}");
            map_ureq_error(e)
        })?;
        let status = resp.status().as_u16();
        log::debug!("GET {path} -> {status}");
        if status >= 400 {
            // Agent may return error statuses as Ok, so check here; keep a short body snippet.
            let body = resp
                .body_mut()
                .with_config()
                .limit(4096)
                .read_to_string()
                .unwrap_or_default();
            return Err(Error::Http {
                status,
                body: body.chars().take(200).collect(),
            });
        }
        Ok(resp)
    }

    /// GET an absolute url on another host: no Authorization header. Any 4xx/5xx -> `Error::Http`.
    pub(crate) fn send_get_external(&self, url: &str) -> Result<ureq::http::Response<ureq::Body>> {
        let resp = self.agent.get(&encode_uri(url)).call().map_err(map_ureq_error)?;
        let status = resp.status().as_u16();
        if status >= 400 {
            return Err(Error::Http {
                status,
                body: String::new(),
            });
        }
        Ok(resp)
    }

    fn get_json<T: serde::de::DeserializeOwned>(&self, path: &str, query: &[(&str, &str)]) -> Result<T> {
        Ok(serde_json::from_str(&self.get_text(path, query)?)?)
    }

    fn get_text(&self, path: &str, query: &[(&str, &str)]) -> Result<String> {
        let mut resp = self.send_get(path, query)?;
        resp.body_mut()
            .with_config()
            .limit(JSON_BODY_LIMIT)
            .read_to_string()
            .map_err(map_ureq_error)
    }
}

fn agent(io: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        // No global timeout: it also covers body reads and would abort long rom streams.
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(io))
        .timeout_per_read(Some(io))
        .timeout_per_write(Some(io))
        .build()
        .into()
}

/// Characters not allowed raw in a URI (besides controls and non-ASCII, which are always encoded).
const INVALID_URI: &percent_encoding::AsciiSet = &percent_encoding::CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'<')
    .add(b'>')
    .add(b'\\')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

/// Percent-encode what is invalid in a URI; reserved separators and existing `%XX` escapes stay intact
/// (like Python httpx), so already-encoded input is not double-encoded.
pub(crate) fn encode_uri(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, INVALID_URI).to_string()
}

fn map_ureq_error(err: ureq::Error) -> Error {
    match err {
        // Status errors carry no body here; the caller sees the code only.
        ureq::Error::StatusCode(status) => Error::Http {
            status,
            body: String::new(),
        },
        other => Error::Network(other.to_string()),
    }
}

#[derive(Deserialize)]
struct RawFile {
    file_name: String,
}

#[derive(serde::Deserialize)]
struct RomPage {
    #[serde(default)]
    items: Vec<RawRom>,
    total: Option<u64>,
}

/// One item of the `/api/roms` list. Optional/nullable keys mirror the Python `.get(...) or default`.
#[derive(Deserialize)]
struct RawRom {
    id: i64,
    name: String,
    platform_slug: String,
    fs_name: String,
    fs_name_no_ext: String,
    files: Option<Vec<RawFile>>,
    has_multiple_files: Option<bool>,
    url_cover: Option<String>,
    path_cover_small: Option<String>,
    platform_name: Option<String>,
    regions: Option<Vec<String>>,
    languages: Option<Vec<String>>,
    tags: Option<Vec<String>>,
    revision: Option<String>,
    merged_screenshots: Option<Vec<String>>,
    created_at: Option<String>,
    fs_size_bytes: Option<u64>,
    missing_from_fs: Option<bool>,
    metadatum: Option<RawMetadatum>,
}

#[derive(Deserialize)]
struct RawMetadatum {
    /// Milliseconds since the Unix epoch.
    first_release_date: Option<i64>,
}

/// First run of four digits that looks like a year in a release-date string ("1994-06-01", "Jun 1, 1994").
pub fn year_of(date: &str) -> Option<i32> {
    let bytes = date.as_bytes();
    (0..bytes.len().saturating_sub(3))
        .filter(|&i| bytes[i..i + 4].iter().all(u8::is_ascii_digit))
        .filter(|&i| i == 0 || !bytes[i - 1].is_ascii_digit())
        .filter(|&i| bytes.get(i + 4).is_none_or(|b| !b.is_ascii_digit()))
        .find_map(|i| date[i..i + 4].parse().ok())
}

/// Calendar year (UTC) of a millisecond Unix timestamp (days-to-civil, Howard Hinnant).
pub fn year_from_epoch_ms(ms: i64) -> i32 {
    let z = ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let year = yoe + era * 400 + i64::from(mp >= 10);
    year as i32
}

impl From<RawRom> for Rom {
    fn from(raw: RawRom) -> Rom {
        Rom {
            id: raw.id,
            name: raw.name,
            platform_slug: raw.platform_slug,
            fs_name: raw.fs_name,
            fs_name_no_ext: raw.fs_name_no_ext,
            file_names: raw.files.unwrap_or_default().into_iter().map(|f| f.file_name).collect(),
            has_multiple_files: raw.has_multiple_files.unwrap_or(false),
            // Prefer the copy RomM caches itself over the external (IGDB) url.
            url_cover: raw.path_cover_small.filter(|p| !p.is_empty()).or(raw.url_cover),
            platform_name: raw.platform_name,
            regions: raw.regions.unwrap_or_default(),
            languages: raw.languages.unwrap_or_default(),
            tags: raw.tags.unwrap_or_default(),
            revision: raw.revision,
            screenshots: raw.merged_screenshots.unwrap_or_default(),
            created_at: raw.created_at,
            fs_size_bytes: raw.fs_size_bytes,
            release_year: raw.metadatum.and_then(|m| m.first_release_date).map(year_from_epoch_ms),
            missing_from_fs: raw.missing_from_fs.unwrap_or(false),
        }
    }
}
