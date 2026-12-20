//! Socket.IO quick scan and post-scan rom lookup on `RommClient` (port of `trigger_scan`, `find_roms_by_fs_names`).
//! Core stays sync: speak engine.io v4 / socket.io v5 over a `tungstenite` websocket by hand (no async runtime).
use std::collections::BTreeSet;
use std::time::Duration;

use serde_json::Value;

use crate::error::Result;
use crate::model::Rom;
use crate::romm_client::RommClient;

impl RommClient {
    /// Connect to `<base_url>/ws/socket.io/` (websocket transport, `Authorization` header from `auth_header()`), emit
    /// `scan` with `{"platforms":[platform_id],"roms_ids":[],"type":"quick","apis":[]}`, wait for `scan:done` (return its payload).
    /// Unreachable -> `Error::ScanConnect`; `scan:done_ko` -> `Error::Scan("scan:done_ko: <payload>")`; no answer in `timeout` ->
    /// `Error::Scan("Scan timed out after <secs>s")`. Always disconnect. Answer engine.io pings.
    pub fn trigger_scan(&self, _platform_id: i64, _timeout: Duration) -> Result<Value> {
        todo!("scan-trigger: trigger_scan")
    }

    /// `/api/roms` ignores platform_id: `list_roms(search_term)` then keep `platform_slug` match and `fs_name` in `fs_names`.
    pub fn find_roms_by_fs_names(&self, _platform_slug: &str, _fs_names: &BTreeSet<String>, _search_term: Option<&str>) -> Result<Vec<Rom>> {
        todo!("scan-trigger: find_roms_by_fs_names")
    }
}
