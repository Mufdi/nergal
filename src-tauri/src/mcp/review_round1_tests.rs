use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::throttle_open;

#[test]
fn the_unidentified_caller_warning_is_rate_limited_across_connections() {
    let slot = Mutex::new(None);
    let start = Instant::now();
    let every = Duration::from_secs(300);

    assert!(
        throttle_open(&slot, start, every),
        "the first one is logged"
    );
    for second in [1, 60, 299] {
        assert!(
            !throttle_open(&slot, start + Duration::from_secs(second), every),
            "a request {second}s later must stay quiet"
        );
    }
    assert!(throttle_open(&slot, start + every, every));
}

#[test]
fn the_instructions_say_agent_control_is_off_by_default() {
    let instructions = super::initialize_result()["instructions"]
        .as_str()
        .unwrap()
        .to_lowercase();

    assert!(
        instructions.contains("off by default"),
        "an agent would try ctl and read the refusal as an outage"
    );
}
