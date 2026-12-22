//! Socket.IO quick scan and post-scan rom lookup on `RommClient` (port of `trigger_scan`, `find_roms_by_fs_names`).
//! Core stays sync: speak engine.io v4 / socket.io v5 over a `tungstenite` websocket by hand (no async runtime).
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use serde_json::Value;
use tungstenite::client::IntoClientRequest;
use tungstenite::handshake::client::Request;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

use crate::error::{Error, Result};
use crate::model::Rom;
use crate::romm_client::RommClient;

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

/// Longest single blocking read, so the deadline is re-checked regularly.
const POLL: Duration = Duration::from_millis(500);

fn set_read_timeout(ws: &mut Socket, d: Duration) {
    let d = Some(d.max(Duration::from_millis(1)));
    match ws.get_mut() {
        MaybeTlsStream::Plain(s) => {
            let _ = s.set_read_timeout(d);
        }
        MaybeTlsStream::Rustls(s) => {
            let _ = s.get_mut().set_read_timeout(d);
        }
        _ => {}
    }
}

fn is_timeout(e: &tungstenite::Error) -> bool {
    matches!(e, tungstenite::Error::Io(io) if matches!(io.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut))
}

/// Python's `f"{timeout}"` for the common float cases: `60.0` prints as `60.0`, `0.05` as `0.05`.
fn secs_text(d: Duration) -> String {
    let s = d.as_secs_f64();
    if s.fract() == 0.0 {
        format!("{s:.1}")
    } else {
        s.to_string()
    }
}

impl RommClient {
    /// Connect to `<base_url>/ws/socket.io/` (websocket transport, `Authorization` header from `auth_header()`), emit
    /// `scan` with `{"platforms":[platform_id],"roms_ids":[],"type":"quick","apis":[]}`, wait for `scan:done` (return its payload).
    /// Unreachable -> `Error::ScanConnect`; `scan:done_ko` -> `Error::Scan("scan:done_ko: <payload>")`; no answer in `timeout` ->
    /// `Error::Scan("Scan timed out after <secs>s")`. Always disconnect. Answer engine.io pings.
    pub fn trigger_scan(&self, platform_id: i64, timeout: Duration) -> Result<Value> {
        let ws_base = if let Some(rest) = self.base_url.strip_prefix("https://") {
            format!("wss://{rest}")
        } else if let Some(rest) = self.base_url.strip_prefix("http://") {
            format!("ws://{rest}")
        } else {
            self.base_url.clone()
        };
        let url = format!("{ws_base}/ws/socket.io/?EIO=4&transport=websocket");
        let mut request = url
            .into_client_request()
            .map_err(|e| Error::ScanConnect(e.to_string()))?;
        if let Some(h) = self.auth_header() {
            let v = h
                .parse()
                .map_err(|_| Error::ScanConnect("invalid Authorization header".into()))?;
            request.headers_mut().insert("Authorization", v);
        }
        let deadline = Instant::now() + timeout;
        let mut ws = connect(request, deadline)?;
        let outcome = scan_session(&mut ws, platform_id, timeout, deadline);
        let _ = ws.send(Message::text("41"));
        let _ = ws.close(None);
        let _ = ws.flush();
        outcome
    }

    /// `/api/roms` ignores platform_id: `list_roms(search_term)` then keep `platform_slug` match and `fs_name` in `fs_names`.
    pub fn find_roms_by_fs_names(
        &self,
        platform_slug: &str,
        fs_names: &BTreeSet<String>,
        search_term: Option<&str>,
    ) -> Result<Vec<Rom>> {
        Ok(self
            .list_roms(search_term)?
            .into_iter()
            .filter(|r| r.platform_slug == platform_slug && fs_names.contains(&r.fs_name))
            .collect())
    }
}

/// TCP connect, TLS and websocket upgrade, all against `deadline` (`tungstenite::connect` has none).
/// Only the DNS lookup is left to the OS resolver's own limit. Redirects are not followed.
fn connect(request: Request, deadline: Instant) -> Result<Socket> {
    let fail = |e: &dyn std::fmt::Display| Error::ScanConnect(e.to_string());
    let left = || {
        Some(deadline.saturating_duration_since(Instant::now()))
            .filter(|d| !d.is_zero())
            .ok_or_else(|| Error::ScanConnect("timed out".into()))
    };
    let uri = request.uri();
    let host = uri.host().ok_or_else(|| Error::ScanConnect("no host in URL".into()))?;
    let port = uri
        .port_u16()
        .unwrap_or(if uri.scheme_str() == Some("wss") { 443 } else { 80 });
    // IPv6 literals are bracketed in a URL but not in a socket address lookup.
    let addrs = (host.trim_matches(['[', ']']), port)
        .to_socket_addrs()
        .map_err(|e| fail(&e))?;
    let mut last = Error::ScanConnect(format!("no address for {host}"));
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, left()?) {
            Ok(stream) => {
                let limit = Some(left()?);
                stream.set_read_timeout(limit).map_err(|e| fail(&e))?;
                stream.set_write_timeout(limit).map_err(|e| fail(&e))?;
                stream.set_nodelay(true).map_err(|e| fail(&e))?;
                let (ws, _) = tungstenite::client_tls(request, stream).map_err(|e| fail(&e))?;
                return Ok(ws);
            }
            Err(e) => last = fail(&e),
        }
    }
    Err(last)
}

/// Socket.IO handshake, emit, and wait for the scan result. The caller disconnects.
fn scan_session(ws: &mut Socket, platform_id: i64, timeout: Duration, deadline: Instant) -> Result<Value> {
    let timed_out = || Error::Scan(format!("Scan timed out after {}s", secs_text(timeout)));
    // Keys written in sorted order: gpui turns on serde_json `preserve_order` workspace-wide, so
    // insertion order is what goes on the wire; sorted keeps the frame identical either way.
    let scan_payload = serde_json::json!({"apis": [], "platforms": [platform_id], "roms_ids": [], "type": "quick"});
    let mut emitted = false;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(timed_out());
        }
        set_read_timeout(ws, left.min(POLL));
        let text = match ws.read() {
            Ok(Message::Text(t)) => t.to_string(),
            Ok(Message::Close(_)) => {
                return Err(Error::Scan("connection closed before scan finished".into()));
            }
            Ok(_) => continue,
            Err(e) if is_timeout(&e) => continue,
            Err(e) => return Err(Error::Scan(e.to_string())),
        };
        match text.as_bytes().first() {
            // engine.io open: join the default socket.io namespace.
            Some(b'0') => ws
                .send(Message::text("40"))
                .map_err(|e| Error::ScanConnect(e.to_string()))?,
            // engine.io ping -> pong.
            Some(b'2') => ws.send(Message::text("3")).map_err(|e| Error::Scan(e.to_string()))?,
            Some(b'4') => match text.as_bytes().get(1) {
                // socket.io CONNECT ack: now emit the scan.
                Some(b'0') if !emitted => {
                    emitted = true;
                    let frame = format!("42{}", serde_json::json!(["scan", scan_payload]));
                    ws.send(Message::text(frame)).map_err(|e| Error::Scan(e.to_string()))?;
                }
                // socket.io CONNECT_ERROR.
                Some(b'4') => return Err(Error::ScanConnect(text[2..].to_string())),
                // socket.io EVENT: `["name", payload]`.
                Some(b'2') => {
                    let Ok(Value::Array(mut ev)) = serde_json::from_str::<Value>(&text[2..]) else {
                        continue;
                    };
                    let payload = if ev.len() > 1 { ev.swap_remove(1) } else { Value::Null };
                    match ev.first().and_then(Value::as_str) {
                        Some("scan:done") => return Ok(payload),
                        Some("scan:done_ko") => {
                            return Err(Error::Scan(format!("scan:done_ko: {payload}")));
                        }
                        _ => {}
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}
