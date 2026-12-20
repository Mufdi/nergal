use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

pub(crate) const RESTART_FLOOR: Duration = Duration::from_secs(1);
pub(crate) const RESTART_CAP: Duration = Duration::from_secs(6);

/// The caller's result and activity row are written after the executor returns, so the restart
/// never starts before the floor; the frontend report only ends the wait early.
pub(crate) fn restart_after_ready(
    wait_ready: impl FnOnce(Duration) -> Option<Duration>,
    mut sleep: impl FnMut(Duration),
    request: impl FnOnce(),
) {
    if let Some(waited) = wait_ready(RESTART_CAP) {
        sleep(RESTART_FLOOR.saturating_sub(waited));
    }
    request();
}

#[derive(Default)]
pub(crate) struct RestartReady {
    pending: Mutex<Option<Sender<()>>>,
}

impl RestartReady {
    pub(crate) fn arm(&self) -> Option<Receiver<()>> {
        let (tx, rx) = channel();
        *self.pending.lock().ok()? = Some(tx);
        Some(rx)
    }

    pub(crate) fn signal(&self) {
        if let Ok(mut pending) = self.pending.lock()
            && let Some(tx) = pending.take()
        {
            let _ = tx.send(());
        }
    }
}

#[cfg(test)]
#[path = "restart_tests.rs"]
mod tests;
