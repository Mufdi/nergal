use super::*;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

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
                if text == "slow" {
                    std::thread::sleep(Duration::from_millis(80));
                }
                writes.lock().unwrap().push(text.to_owned());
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
        std::thread::sleep(Duration::from_millis(150));
    }
}

fn osc(text: &str) -> ClipboardJob {
    ClipboardJob::Osc52 {
        text: text.to_owned(),
    }
}

fn user(text: &str) -> (ClipboardJob, std::sync::mpsc::Receiver<Result<(), String>>) {
    let (done, answered) = std::sync::mpsc::channel();
    (
        ClipboardJob::User {
            text: text.to_owned(),
            done,
        },
        answered,
    )
}

#[test]
fn osc52_writes_queued_behind_a_slow_write_coalesce_to_the_latest() {
    let probe = Probe::default();
    let tx = probe.worker();
    tx.send(osc("slow")).unwrap();
    for text in ["a", "b", "c"] {
        tx.send(osc(text)).unwrap();
    }
    probe.wait_for_writes(2);

    assert_eq!(*probe.writes.lock().unwrap(), ["slow", "c"]);
    assert_eq!(
        *probe.events.lock().unwrap(),
        [ClipboardOutcome::Copied, ClipboardOutcome::Copied]
    );
}

#[test]
fn a_user_copy_waits_behind_at_most_the_write_in_flight() {
    let probe = Probe::default();
    let tx = probe.worker();
    let (job, answered) = user("mine");
    tx.send(osc("slow")).unwrap();
    tx.send(osc("a")).unwrap();
    tx.send(osc("b")).unwrap();
    tx.send(job).unwrap();
    tx.send(osc("d")).unwrap();
    tx.send(osc("e")).unwrap();

    assert_eq!(answered.recv_timeout(Duration::from_secs(2)), Ok(Ok(())));
    probe.wait_for_writes(3);
    assert_eq!(*probe.writes.lock().unwrap(), ["slow", "mine", "e"]);
}

#[test]
fn repeated_blocked_notices_collapse_to_one() {
    let probe = Probe::default();
    let tx = probe.worker();
    tx.send(osc("slow")).unwrap();
    for _ in 0..5 {
        tx.send(ClipboardJob::Blocked).unwrap();
    }
    probe.wait_for_writes(1);

    assert_eq!(
        *probe.events.lock().unwrap(),
        [ClipboardOutcome::Copied, ClipboardOutcome::Blocked]
    );
}

#[test]
fn outcomes_carry_the_session_that_produced_them() {
    type Seen = Vec<(Option<String>, ClipboardOutcome)>;
    let seen: Arc<Mutex<Seen>> = Arc::default();
    let sink = seen.clone();
    let tx = start_session_clipboard_worker(
        |_| Ok(()),
        move |session, outcome| {
            sink.lock()
                .unwrap()
                .push((session.map(str::to_owned), outcome));
        },
    );
    tx.send(ClipboardJob::FromSession {
        session_id: "s1".to_owned(),
        job: Box::new(osc("x")),
    })
    .unwrap();
    tx.send(ClipboardJob::FromSession {
        session_id: "s2".to_owned(),
        job: Box::new(ClipboardJob::Blocked),
    })
    .unwrap();
    std::thread::sleep(Duration::from_millis(150));

    assert_eq!(
        *seen.lock().unwrap(),
        [
            (Some("s1".to_owned()), ClipboardOutcome::Copied),
            (Some("s2".to_owned()), ClipboardOutcome::Blocked),
        ]
    );
}

#[test]
fn the_event_payload_has_session_id_and_outcome() {
    let payload = clipboard_payload(Some("s1"), ClipboardOutcome::Blocked);
    assert_eq!(
        payload,
        serde_json::json!({ "session_id": "s1", "outcome": "blocked" })
    );
}
