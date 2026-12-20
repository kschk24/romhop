use std::io::Read;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

use crate::error::{Error, Result};
use crate::model::RomStream;
use crate::romm_client::RommClient;

/// Python `quote(s, safe='')`: unreserved `A-Za-z0-9_.-~` stay literal, everything else is encoded.
const PATH_SEGMENT: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~');

/// Bytes of an error body kept in `Error::Http::body`.
const ERROR_SNIPPET_BYTES: u64 = 256;

/// Upper bound for a cover image body. ureq's default 10 MiB cap is too small for some art.
const COVER_BODY_LIMIT: u64 = 64 << 20;

impl RommClient {
    /// GET /api/roms/{rom_id}/content/{percent-encoded out_name}; streamed, no body-size cap.
    pub fn stream_rom_content(&self, rom_id: i64, out_name: &str) -> Result<RomStream> {
        let path = format!(
            "/api/roms/{rom_id}/content/{}",
            utf8_percent_encode(out_name, PATH_SEGMENT)
        );
        let resp = self.get(&path)?;
        let total = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        let reader = resp.into_body().into_with_config().limit(u64::MAX).reader();
        Ok(RomStream { total, reader: Box::new(reader) })
    }

    /// GET a relative cover url, whole body (raise the cap for images).
    pub fn download_cover(&self, url_cover: &str) -> Result<Vec<u8>> {
        let resp = self.get(url_cover)?;
        resp.into_body()
            .into_with_config()
            .limit(COVER_BODY_LIMIT)
            .read_to_vec()
            .map_err(|e| Error::Network(e.to_string()))
    }

    /// GET `path` relative to the base url with the bearer header. Any non-2xx becomes `Error::Http`.
    fn get(&self, path: &str) -> Result<ureq::http::Response<ureq::Body>> {
        // Status is checked here, not by ureq, so the error can carry the body snippet.
        let mut req = self
            .agent
            .get(&self.url(path))
            .config()
            .http_status_as_error(false)
            .build();
        if let Some(auth) = self.auth_header() {
            req = req.header("Authorization", auth);
        }
        let resp = req.call().map_err(|e| Error::Network(e.to_string()))?;
        if resp.status().is_success() {
            return Ok(resp);
        }
        let status = resp.status().as_u16();
        let mut snippet = Vec::new();
        // Read errors while collecting the snippet are not worth masking the HTTP status.
        let _ = resp
            .into_body()
            .into_reader()
            .take(ERROR_SNIPPET_BYTES)
            .read_to_end(&mut snippet);
        Err(Error::Http { status, body: String::from_utf8_lossy(&snippet).into_owned() })
    }
}
