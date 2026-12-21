use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

use crate::error::{Error, Result};
use crate::model::RomStream;
use crate::romm_client::RommClient;

/// Python `quote(s, safe='')`: unreserved `A-Za-z0-9_.-~` stay literal, everything else is encoded.
const PATH_SEGMENT: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~');

/// Upper bound for a cover image body. ureq's default 10 MiB cap is too small for some art.
const COVER_BODY_LIMIT: u64 = 64 << 20;

impl RommClient {
    /// GET /api/roms/{rom_id}/content/{percent-encoded out_name}; streamed, no body-size cap.
    pub fn stream_rom_content(&self, rom_id: i64, out_name: &str) -> Result<RomStream> {
        let path = format!(
            "/api/roms/{rom_id}/content/{}",
            utf8_percent_encode(out_name, PATH_SEGMENT)
        );
        let resp = self.send_get(&path, &[])?;
        let total = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        let reader = resp.into_body().into_with_config().limit(u64::MAX).reader();
        Ok(RomStream {
            total,
            reader: Box::new(reader),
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
