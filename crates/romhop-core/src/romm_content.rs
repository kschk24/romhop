use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

use crate::error::{Error, Result};
use crate::model::RomStream;
use crate::romm_client::RommClient;

/// Python `quote(s, safe='')`: unreserved `A-Za-z0-9_.-~` stay literal, everything else is encoded.
const PATH_SEGMENT: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~');

/// Upper bound for a cover image body. ureq's default 10 MiB cap is too small for some art.
const COVER_BODY_LIMIT: u64 = 64 << 20;

/// Where to continue a download: bytes already on disk plus the validator (ETag or Last-Modified) they came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumePoint {
    pub offset: u64,
    pub validator: String,
}

/// Answer to a (possibly ranged) rom content request.
pub struct ContentStream {
    /// Body. `total` is the Content-Length of this body only (the rest after `offset` when `resumed`).
    pub stream: RomStream,
    /// True only for a `206` that starts exactly at the requested offset; the body then continues the
    /// file. False = the full file from byte 0 (server ignored the range, or the validator was stale).
    pub resumed: bool,
    /// Size of the whole file (Content-Range total, or Content-Length of a full answer).
    pub full_size: Option<u64>,
    /// `ETag` if present, else `Last-Modified`; used as `If-Range` on the next attempt.
    pub validator: Option<String>,
}

impl RommClient {
    /// GET /api/roms/{rom_id}/content/{percent-encoded out_name}; streamed, no body-size cap.
    pub fn stream_rom_content(&self, rom_id: i64, out_name: &str) -> Result<RomStream> {
        Ok(self.stream_rom_content_from(rom_id, out_name, None)?.stream)
    }

    /// Like [`stream_rom_content`](Self::stream_rom_content), but with `resume` asks for `Range: bytes=offset-`
    /// guarded by `If-Range: validator`. Never errors on a server that ignores the range: check `resumed`.
    /// A `206` that does not start at `offset` is a protocol surprise: the caller gets an `Error::Network`.
    pub fn stream_rom_content_from(
        &self,
        rom_id: i64,
        out_name: &str,
        resume: Option<&ResumePoint>,
    ) -> Result<ContentStream> {
        let path = format!(
            "/api/roms/{rom_id}/content/{}",
            utf8_percent_encode(out_name, PATH_SEGMENT)
        );
        let range = resume.map(|r| format!("bytes={}-", r.offset));
        let mut headers: Vec<(&str, &str)> = Vec::new();
        if let (Some(r), Some(range)) = (resume, range.as_deref()) {
            headers.push(("Range", range));
            headers.push(("If-Range", &r.validator));
        }
        let resp = self.send_get_with_headers(&path, &[], &headers)?;
        let header = |name: &str| {
            resp.headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned)
        };
        let total = header("content-length").and_then(|s| s.parse::<u64>().ok());
        let validator = header("etag").or_else(|| header("last-modified"));
        let partial = resp.status().as_u16() == 206;
        let (resumed, full_size) = match (partial, resume) {
            (true, Some(r)) => {
                let (start, size) = header("content-range")
                    .as_deref()
                    .and_then(parse_content_range)
                    .ok_or_else(|| Error::Config("206 without a usable Content-Range".into()))?;
                // Protocol mismatch, not a dropped connection: `download_rom` must not keep the stale `.part`.
                if start != r.offset {
                    return Err(Error::Config(format!(
                        "server resumed at byte {start}, asked for {}",
                        r.offset
                    )));
                }
                (true, size.or(total.map(|t| t + r.offset)))
            }
            (true, None) => return Err(Error::Config("206 answer to a request without Range".into())),
            (false, _) => (false, total),
        };
        let reader = resp.into_body().into_with_config().limit(u64::MAX).reader();
        Ok(ContentStream {
            stream: RomStream {
                total,
                reader: Box::new(reader),
            },
            resumed,
            full_size,
            validator,
        })
    }

    /// GET a cover url, whole body (raise the cap for images). Relative urls go to RomM with the bearer
    /// token. RomM's `url_cover` can also be an absolute (or protocol-relative) third-party url; that is
    /// fetched as is and never receives the RomM token.
    pub fn download_cover(&self, url_cover: &str) -> Result<Vec<u8>> {
        let mut resp = match self.external_cover_url(url_cover) {
            Some(url) => self.send_get_external(&url)?,
            None => self.send_get(url_cover, &[])?,
        };
        resp.body_mut()
            .with_config()
            .limit(COVER_BODY_LIMIT)
            .read_to_vec()
            .map_err(|e| Error::Network(e.to_string()))
    }

    /// `Some(absolute url)` when `url` does not point at a path on the RomM server itself.
    fn external_cover_url(&self, url: &str) -> Option<String> {
        if url.starts_with("http://") || url.starts_with("https://") {
            return Some(url.to_string());
        }
        url.starts_with("//").then(|| {
            let scheme = if self.base_url.starts_with("http://") {
                "http"
            } else {
                "https"
            };
            format!("{scheme}:{url}")
        })
    }
}

/// `bytes 100-999/1000` -> (100, Some(1000)); `/*` total -> None.
fn parse_content_range(v: &str) -> Option<(u64, Option<u64>)> {
    let rest = v.trim().strip_prefix("bytes")?.trim_start();
    let (span, size) = rest.split_once('/')?;
    let start = span.split_once('-')?.0.trim().parse().ok()?;
    Some((start, size.trim().parse().ok()))
}
