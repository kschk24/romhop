use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Cheap clonable stop flag (replaces Python `threading.Event`). Checked between chunks/files.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}
