use super::*;
use std::cell::{Cell, RefCell};

struct Clock {
    now: Cell<Duration>,
    requests: RefCell<Vec<Duration>>,
}

impl Clock {
    fn new() -> Self {
        Self {
            now: Cell::new(Duration::ZERO),
            requests: RefCell::new(Vec::new()),
        }
    }

    fn advance(&self, by: Duration) {
        self.now.set(self.now.get() + by);
    }

    fn run(&self, ready_after: Option<Duration>) {
        restart_after_ready(
            |budget| match ready_after.filter(|after| *after <= budget) {
                Some(after) => {
                    self.advance(after);
                    Some(after)
                }
                None => {
                    self.advance(budget);
                    None
                }
            },
            |pause| self.advance(pause),
            || self.requests.borrow_mut().push(self.now.get()),
        );
    }
}

#[test]
fn silent_frontend_does_not_hold_the_restart() {
    let clock = Clock::new();

    clock.run(None);

    assert_eq!(*clock.requests.borrow(), vec![Duration::from_secs(6)]);
}

#[test]
fn an_early_ready_signal_still_waits_for_the_result_to_be_written() {
    let clock = Clock::new();

    clock.run(Some(Duration::from_millis(200)));

    assert_eq!(*clock.requests.borrow(), vec![Duration::from_secs(1)]);
}

#[test]
fn a_ready_signal_after_the_floor_restarts_at_once() {
    let clock = Clock::new();

    clock.run(Some(Duration::from_secs(3)));

    assert_eq!(*clock.requests.borrow(), vec![Duration::from_secs(3)]);
}
