use std::sync::atomic::AtomicBool;

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct ShutdownOnce {
    _done: AtomicBool,
}

#[cfg_attr(not(test), allow(dead_code))]
impl ShutdownOnce {
    pub(crate) fn new() -> Self {
        Self {
            _done: AtomicBool::new(false),
        }
    }

    pub(crate) fn run(&self, cleanup: impl FnOnce()) {
        cleanup();
    }
}

#[cfg(test)]
#[path = "shutdown_tests.rs"]
mod tests;
