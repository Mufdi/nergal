use super::*;
use std::cell::Cell;

#[test]
fn restart_runs_the_window_close_cleanup_once() {
    let once = ShutdownOnce::new();
    let runs = Cell::new(0);

    once.run(|| runs.set(runs.get() + 1));
    once.run(|| runs.set(runs.get() + 1));

    assert_eq!(
        runs.get(),
        1,
        "exit request then window close must clean up once"
    );
}
