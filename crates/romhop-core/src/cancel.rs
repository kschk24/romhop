use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Cheap clonable stop flag (replaces Python `threading.Event`). Checked between chunks/files.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        todo!("seam: cancel token")
    }
    pub fn cancel(&self) {
        todo!("seam: cancel token")
    }
    pub fn is_cancelled(&self) -> bool {
        todo!("seam: cancel token")
    }
}

#[allow(dead_code)]
fn _uses(a: &AtomicBool) -> bool { a.load(Ordering::SeqCst) }
