//! What went wrong in a RomM call, typed. Each frontend words it once.
use crate::error::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// 401 / 403: the token is invalid or lacks a scope.
    Unauthorized(u16),
    /// 403 naming the scope the token lacks.
    MissingScope(String),
    /// RomM lists the game but has no file to serve.
    NoFiles,
    Status(u16),
    /// Transport failure, with its detail.
    Unreachable(String),
}

/// `None` for an error that is not a RomM answer or a transport failure.
pub fn classify(e: &Error) -> Option<Failure> {
    match e {
        Error::Http {
            status: status @ (401 | 403),
            ..
        } => Some(Failure::Unauthorized(*status)),
        Error::Http { status, .. } => Some(Failure::Status(*status)),
        Error::Network(detail) => Some(Failure::Unreachable(detail.clone())),
        Error::InsufficientScope { scope } => Some(Failure::MissingScope(scope.clone())),
        _ => None,
    }
}

/// [`classify`] for a rom content download, where a bare 404 means "no file".
pub fn classify_download(e: &Error) -> Option<Failure> {
    match e {
        Error::Http { status: 404, .. } => Some(Failure::NoFiles),
        _ => classify(e),
    }
}
