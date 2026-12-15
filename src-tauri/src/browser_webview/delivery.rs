use std::sync::Mutex;
use std::sync::mpsc::Sender;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Open,
    Delivered,
    Abandoned,
}

/// Settles who owns the outcome of a main-thread request that the caller may stop
/// waiting for: exactly one of "delivered to the caller" and "abandoned by the caller".
pub struct Delivery {
    state: Mutex<State>,
}

impl Delivery {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(State::Open),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn is_abandoned(&self) -> bool {
        *self.lock() == State::Abandoned
    }

    /// Returns true when the caller had not given up, so the outcome was handed over.
    pub fn deliver(&self, hand_over: impl FnOnce()) -> bool {
        let mut state = self.lock();
        if *state != State::Open {
            return false;
        }
        hand_over();
        *state = State::Delivered;
        true
    }

    /// Returns true when the caller gave up before any delivery.
    pub fn abandon(&self) -> bool {
        let mut state = self.lock();
        if *state != State::Open {
            return false;
        }
        *state = State::Abandoned;
        true
    }
}

/// An outcome nobody will read must not leave its side effect behind: `undo` receives it.
pub fn finish<T>(
    delivery: &Delivery,
    tx: &Sender<anyhow::Result<T>>,
    result: anyhow::Result<T>,
    undo: impl FnOnce(T),
) {
    let mut pending = Some(result);
    let delivered = delivery.deliver(|| {
        if let Some(result) = pending.take() {
            let _ = tx.send(result);
        }
    });
    if !delivered && let Some(Ok(value)) = pending {
        undo(value);
    }
}
