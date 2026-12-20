use std::sync::atomic::{AtomicBool, Ordering};

/// A restart raises an exit request and then the window close, and both must stop the shells and
/// compose projects exactly once.
#[derive(Default)]
pub(crate) struct ShutdownOnce {
    done: AtomicBool,
}

impl ShutdownOnce {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn run(&self, cleanup: impl FnOnce()) {
        if !self.done.swap(true, Ordering::SeqCst) {
            cleanup();
        }
    }
}

#[cfg(test)]
#[path = "shutdown_tests.rs"]
mod tests;
