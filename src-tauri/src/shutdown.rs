use std::sync::atomic::{AtomicBool, Ordering};

/// A user close raises the window close and then, once the last window is gone, the exit request;
/// a restart raises only the exit request. The shells and compose projects stop exactly once.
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
