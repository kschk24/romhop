use std::path::PathBuf;

/// Core error type. Edges (CLI/GUI) convert with `anyhow`.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("io error at {path:?}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    /// Non-2xx response. `status` is the HTTP code, `body` a short snippet.
    #[error("HTTP {status}: {body}")]
    Http { status: u16, body: String },
    /// Transport failure (DNS, connect, TLS, timeout).
    #[error("network error: {0}")]
    Network(String),
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Config(String),
    #[error("{0}")]
    RomsRoot(#[from] crate::config::RomsRootIssue),
    /// Game/file name unsafe as a path component (separators, `.`/`..`, empty).
    #[error("unsafe name for filesystem: {0:?}")]
    UnsafeName(String),
    /// Operation aborted through a `CancelToken`.
    #[error("cancelled")]
    Cancelled,
    /// Download stopped through its pause token; the partial file is kept when it can be resumed.
    #[error("paused")]
    Paused,
    /// A queued game that RomM no longer lists.
    #[error("not found on the server any more")]
    NotOnServer,
    /// The download queue could not connect. Each frontend words it.
    #[error("not logged in: {0:?} is missing")]
    LoginMissing(crate::connect::LoginMissing),
    /// The next queued game was queued from another RomM address than the current one.
    #[error("queued from another RomM address")]
    OtherServer,
    /// RomM already holds this rom file on the platform (`/api/roms/upload/start` 400 "already exists"). Payload = file name.
    #[error("already exists on RomM: {0}")]
    AlreadyExists(String),
    /// `/complete` gave no usable answer: RomM may or may not hold the file. Payload = file name.
    #[error("upload unconfirmed: {0}")]
    Unconfirmed(String),
    /// RomM answered 403: the API token lacks `scope` (e.g. `roms.write`, `platforms.write`).
    #[error("token lacks scope {scope}")]
    InsufficientScope { scope: String },
    /// Socket.IO endpoint unreachable. Caller falls back to hand-off (seed a basic cache entry).
    #[error("scan connect failed: {0}")]
    ScanConnect(String),
    /// Scan ran but failed (`scan:done_ko`) or timed out.
    #[error("scan failed: {0}")]
    Scan(String),
    /// The keyring is unavailable or did not keep the token. Payload = why.
    #[error("token not stored in the keyring: {0}")]
    TokenNotStored(String),
    /// Self-update refused or failed (bad checksum, installer exit code).
    #[error("{0}")]
    Update(String),
    /// Paths an uninstall could not remove, one per line.
    #[error("could not remove everything:\n{0}")]
    Uninstall(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// `500 Internal Server Error`: code plus the canonical reason phrase (what Python's httpx prints).
    pub fn http_status_line(status: u16) -> String {
        match ureq::http::StatusCode::from_u16(status)
            .ok()
            .and_then(|c| c.canonical_reason())
        {
            Some(reason) => format!("{status} {reason}"),
            None => status.to_string(),
        }
    }

    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Error::Io {
            path: path.into(),
            source,
        }
    }
}
