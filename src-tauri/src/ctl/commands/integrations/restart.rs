use std::time::Duration;

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn restart_after_ready(
    _wait_ready: impl FnOnce(Duration) -> bool,
    _sleep: impl FnMut(Duration),
    request: impl FnOnce(),
) {
    request();
}

#[cfg(test)]
#[path = "restart_tests.rs"]
mod tests;
