use super::*;
use crate::terminal::session::ClipboardWrite;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

fn write(text: Option<&str>, dropped: bool) -> ClipboardWrite {
    ClipboardWrite {
        text: text.map(str::to_owned),
        dropped,
    }
}

#[test]
fn clipboard_events_map_an_inbox_result_to_outcomes() {
    use ClipboardOutcome::{Blocked, Copied};
    let cases = [
        (write(Some("x"), false), vec![Copied]),
        (write(None, true), vec![Blocked]),
        (write(Some("x"), true), vec![Copied, Blocked]),
        (write(None, false), vec![]),
    ];
    for (input, expected) in cases {
        assert_eq!(clipboard_events(&input), expected, "{input:?}");
    }
}

#[derive(Clone, Default)]
struct Probe {
    writes: Arc<Mutex<Vec<String>>>,
    events: Arc<Mutex<Vec<ClipboardOutcome>>>,
}

impl Probe {
    fn worker(&self) -> Sender<ClipboardJob> {
        let writes = self.writes.clone();
        let events = self.events.clone();
        start_clipboard_worker(
            move |text| {
                if text == "big" || text == "slow" {
                    std::thread::sleep(Duration::from_millis(50));
                }
                writes.lock().unwrap().push(text.to_owned());
                if text == "bad" {
                    return Err("clipboard unavailable".to_owned());
                }
                Ok(())
            },
            move |outcome| events.lock().unwrap().push(outcome),
        )
    }

    fn wait_for_writes(&self, count: usize) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while self.writes.lock().unwrap().len() < count && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn osc(text: &str) -> ClipboardJob {
    ClipboardJob::Osc52 {
        text: text.to_owned(),
    }
}

#[test]
fn a_slow_write_does_not_let_a_later_one_overtake_it() {
    let probe = Probe::default();
    let tx = probe.worker();
    tx.send(osc("big")).unwrap();
    tx.send(ClipboardJob::Blocked).unwrap();
    tx.send(osc("small")).unwrap();
    probe.wait_for_writes(2);

    assert_eq!(*probe.writes.lock().unwrap(), ["big", "small"]);
    assert_eq!(
        *probe.events.lock().unwrap(),
        [
            ClipboardOutcome::Copied,
            ClipboardOutcome::Blocked,
            ClipboardOutcome::Copied
        ]
    );
}

#[test]
fn a_failed_write_emits_nothing_and_the_next_job_still_runs() {
    let probe = Probe::default();
    let tx = probe.worker();
    tx.send(osc("bad")).unwrap();
    tx.send(osc("ok")).unwrap();
    probe.wait_for_writes(2);

    assert_eq!(*probe.writes.lock().unwrap(), ["bad", "ok"]);
    assert_eq!(*probe.events.lock().unwrap(), [ClipboardOutcome::Copied]);
}

#[test]
fn a_user_copy_queued_behind_a_slow_osc52_write_lands_last_without_an_event() {
    let probe = Probe::default();
    let tx = probe.worker();
    let (done, answered) = std::sync::mpsc::channel();
    tx.send(osc("slow")).unwrap();
    tx.send(ClipboardJob::User {
        text: "mine".to_owned(),
        done,
    })
    .unwrap();

    let reply = answered.recv_timeout(Duration::from_secs(2));
    assert_eq!(reply, Ok(Ok(())));
    assert_eq!(*probe.writes.lock().unwrap(), ["slow", "mine"]);
    assert_eq!(*probe.events.lock().unwrap(), [ClipboardOutcome::Copied]);
}
