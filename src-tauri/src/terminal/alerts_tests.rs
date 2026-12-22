use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use termwiz::escape::parser::Parser;
use wezterm_term::{Alert, AlertHandler};

use super::alerts::{
    AlertRelay, Clock, OutAlert, ProgressState, ProgressUpdate, owner_of, sanitize,
};

#[derive(Clone)]
struct FakeClock {
    base: Instant,
    micros: Arc<AtomicU64>,
}

impl FakeClock {
    fn new() -> Self {
        Self {
            base: Instant::now(),
            micros: Arc::new(AtomicU64::new(0)),
        }
    }

    fn set_us(&self, us: u64) {
        self.micros.store(us, Ordering::SeqCst);
    }

    fn us(&self) -> u64 {
        self.micros.load(Ordering::SeqCst)
    }

    fn now(&self) -> Instant {
        self.base + Duration::from_micros(self.us())
    }

    fn us_of(&self, at: Instant) -> u64 {
        at.saturating_duration_since(self.base).as_micros() as u64
    }

    fn as_clock(&self) -> Clock {
        let me = self.clone();
        Arc::new(move || me.now())
    }
}

type Timed = Vec<(u64, OutAlert)>;

struct Rig {
    relay: AlertRelay,
    clock: FakeClock,
    parser: RefCell<Parser>,
}

fn rig() -> Rig {
    let clock = FakeClock::new();
    Rig {
        relay: AlertRelay::with_clock(clock.as_clock()),
        clock,
        parser: RefCell::new(Parser::new()),
    }
}

fn osc(body: &str) -> Vec<u8> {
    format!("\x1b]{body}\x07").into_bytes()
}

fn osc_st(body: &str) -> Vec<u8> {
    format!("\x1b]{body}\x1b\\").into_bytes()
}

fn notify(title: Option<&str>, body: &str) -> OutAlert {
    OutAlert::Notify {
        title: title.map(str::to_string),
        body: body.to_string(),
    }
}

fn progress(state: ProgressState, value: Option<u8>) -> OutAlert {
    OutAlert::Progress(ProgressUpdate {
        state: Some(state),
        value,
    })
}

fn removal() -> OutAlert {
    OutAlert::Progress(ProgressUpdate {
        state: None,
        value: None,
    })
}

impl Rig {
    fn feed(&self, bytes: &[u8]) {
        for action in self.parser.borrow_mut().parse_as_vec(bytes) {
            self.relay.observe(&action);
        }
    }

    fn bell(&self) {
        let mut handler = self.relay.bell_handler();
        handler.alert(Alert::Bell);
    }

    fn at_ms(&self, ms: u64) {
        self.clock.set_us(ms * 1000);
    }

    fn collect(&self, out: &mut Timed) -> Option<Instant> {
        let (alerts, deadline) = self.relay.drain(self.clock.now());
        let at_ms = self.clock.us() / 1000;
        out.extend(alerts.into_iter().map(|a| (at_ms, a)));
        deadline
    }

    fn drain_now(&self) -> Vec<OutAlert> {
        self.relay.drain(self.clock.now()).0
    }

    fn run_until(&self, target_us: u64, out: &mut Timed) {
        for _ in 0..500 {
            let deadline = self.collect(out).map(|d| self.clock.us_of(d));
            match deadline {
                Some(d) if d <= target_us && d > self.clock.us() => self.clock.set_us(d),
                _ => break,
            }
        }
        if target_us > self.clock.us() {
            self.clock.set_us(target_us);
        }
    }

    fn settle(&self, out: &mut Timed) {
        self.run_until(self.clock.us() + 30_000_000, out);
    }

    fn play(&self, script: &[(u64, Vec<u8>)]) -> Timed {
        let mut out = Vec::new();
        for (t_ms, bytes) in script {
            self.run_until(t_ms * 1000, &mut out);
            self.feed(bytes);
        }
        self.settle(&mut out);
        out
    }
}

fn drain_until_closed(relay: &AlertRelay) -> Vec<OutAlert> {
    let relay = relay.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut all = Vec::new();
        while let Some(batch) = relay.wait_drain() {
            all.extend(batch);
        }
        let _ = tx.send(all);
    });
    rx.recv_timeout(Duration::from_secs(2))
        .expect("wait_drain must return None once the relay is closed and drained")
}

#[test]
fn osc_9_becomes_a_program_notification() {
    let r = rig();
    r.feed(&osc("9;Build finished"));
    assert_eq!(r.drain_now(), vec![notify(None, "Build finished")]);
}

#[test]
fn osc_9_text_with_a_semicolon_is_kept_whole() {
    let r = rig();
    r.feed(&osc("9;step 1; step 2"));
    assert_eq!(r.drain_now(), vec![notify(None, "step 1; step 2")]);
}

#[test]
fn conemu_commands_are_not_notifications() {
    let r = rig();
    for body in ["9;9;/srv/app", "9;12", "9;5", "9;1;100"] {
        r.feed(&osc(body));
    }
    assert_eq!(r.drain_now(), Vec::<OutAlert>::new());
}

#[test]
fn osc_777_notify_carries_a_title() {
    let r = rig();
    r.feed(&osc("777;notify;Deploy;Done in 12s"));
    assert_eq!(r.drain_now(), vec![notify(Some("Deploy"), "Done in 12s")]);
}

#[test]
fn osc_777_with_a_single_field_uses_it_as_the_body() {
    let r = rig();
    r.feed(&osc("777;notify;Only text"));
    assert_eq!(r.drain_now(), vec![notify(None, "Only text")]);
}

#[test]
fn osc_777_body_keeps_semicolons() {
    let r = rig();
    r.feed(&osc("777;notify;Deploy;step 1; step 2"));
    assert_eq!(
        r.drain_now(),
        vec![notify(Some("Deploy"), "step 1; step 2")]
    );
}

#[test]
fn control_characters_are_removed_from_toast_text() {
    let r = rig();
    r.feed(&osc("9;ok\tdone\x7f"));
    assert_eq!(r.drain_now(), vec![notify(None, "okdone")]);
}

#[test]
fn sanitize_drops_controls_and_cuts_by_chars() {
    assert_eq!(sanitize("ok\tdone\x7f", 400), "okdone");
    assert_eq!(sanitize(&"é".repeat(200), 80), "é".repeat(80));
}

#[test]
fn long_text_is_cut_to_80_title_and_400_body_chars() {
    let r = rig();
    let title = "t".repeat(200);
    let body = "b".repeat(1000);
    r.feed(&osc(&format!("777;notify;{title};{body}")));
    assert_eq!(
        r.drain_now(),
        vec![notify(Some(&"t".repeat(80)), &"b".repeat(400))]
    );
}

#[test]
fn a_toast_with_no_text_after_cleaning_is_dropped() {
    let r = rig();
    r.feed(&osc("9;\x01\x02"));
    r.feed(&osc("777;notify;;"));
    assert_eq!(r.drain_now(), Vec::<OutAlert>::new());
}

#[test]
fn owner_of_splits_aux_keys_and_hides_free_shells() {
    assert_eq!(owner_of("S1"), Some("S1"));
    assert_eq!(owner_of("S1::x1"), Some("S1"));
    assert_eq!(owner_of("free::x9"), None);
}

#[test]
fn toasts_not_yet_drained_pass_when_the_terminal_closes() {
    let r = rig();
    r.feed(&osc("9;4;1;50"));
    assert_eq!(
        r.drain_now(),
        vec![progress(ProgressState::Normal, Some(50))]
    );
    r.at_ms(10);
    r.feed(&osc("9;first"));
    r.at_ms(60);
    r.feed(&osc("9;second"));
    r.relay.close();
    assert_eq!(
        r.drain_now(),
        vec![notify(None, "first"), notify(None, "second"), removal()]
    );
}

#[test]
fn two_toasts_followed_by_eof_before_the_pump_wakes_are_both_delivered() {
    let r = rig();
    r.feed(&osc("9;first"));
    r.at_ms(5);
    r.feed(&osc("9;second"));
    r.relay.close();
    assert_eq!(
        drain_until_closed(&r.relay),
        vec![notify(None, "first"), notify(None, "second")]
    );
}

#[test]
fn close_flushes_the_held_toast_before_the_removal() {
    let r = rig();
    r.feed(&osc("9;4;1;50"));
    r.feed(&osc("9;first"));
    let mut seen = Vec::new();
    r.collect(&mut seen);
    assert!(seen.iter().any(|(_, a)| *a == notify(None, "first")));
    r.at_ms(100);
    r.feed(&osc("9;second"));
    assert_eq!(r.drain_now(), Vec::<OutAlert>::new());
    r.relay.close();
    assert_eq!(r.drain_now(), vec![notify(None, "second"), removal()]);
}

#[test]
fn a_held_progress_update_is_discarded_at_close() {
    let r = rig();
    r.feed(&osc("9;4;1;40"));
    assert_eq!(
        r.drain_now(),
        vec![progress(ProgressState::Normal, Some(40))]
    );
    r.at_ms(10);
    r.feed(&osc("9;4;1;60"));
    assert_eq!(r.drain_now(), Vec::<OutAlert>::new());
    r.relay.close();
    assert_eq!(r.drain_now(), vec![removal()]);
}

#[test]
fn close_queues_a_removal_and_wait_drain_ends() {
    let r = rig();
    r.feed(&osc("9;4;1;80"));
    assert_eq!(
        r.drain_now(),
        vec![progress(ProgressState::Normal, Some(80))]
    );
    r.relay.close();
    assert_eq!(drain_until_closed(&r.relay), vec![removal()]);
}

#[test]
fn alternating_states_cannot_flood() {
    let r = rig();
    let mut out = Vec::new();
    for i in 0..1000u64 {
        r.clock.set_us(i * 50);
        r.feed(&osc(if i % 2 == 0 { "9;4;3" } else { "9;4;0" }));
        r.collect(&mut out);
    }
    r.settle(&mut out);
    assert!(out.len() <= 2, "passed {} alerts: {out:?}", out.len());
    assert_eq!(out.last().map(|(_, a)| a.clone()), Some(removal()));
}

#[test]
fn a_removal_replaces_the_held_update_and_nothing_passes_after_it() {
    let r = rig();
    let out = r.play(&[
        (0, osc("9;4;1;99")),
        (10, osc("9;4;1;100")),
        (20, osc("9;4;0")),
    ]);
    assert_eq!(
        out,
        vec![
            (0, progress(ProgressState::Normal, Some(99))),
            (100, removal()),
        ]
    );
}

#[test]
fn a_state_change_replaces_the_held_update() {
    let r = rig();
    let out = r.play(&[
        (0, osc("9;4;1;50")),
        (10, osc("9;4;1;60")),
        (20, osc("9;4;2")),
    ]);
    assert_eq!(
        out,
        vec![
            (0, progress(ProgressState::Normal, Some(50))),
            (100, progress(ProgressState::Error, Some(60))),
        ]
    );
}

#[test]
fn fast_progress_ends_on_the_last_value() {
    let r = rig();
    let mut out = Vec::new();
    for n in 1..=100u64 {
        r.clock.set_us(n * 500);
        r.feed(&osc(&format!("9;4;1;{n}")));
        r.collect(&mut out);
    }
    r.settle(&mut out);
    assert!(out.len() <= 2, "passed {} alerts", out.len());
    let (at, last) = out.last().cloned().expect("a final alert");
    assert_eq!(last, progress(ProgressState::Normal, Some(100)));
    assert!(at <= 50 + 150, "final alert at {at} ms");
}

#[test]
fn burst_keeps_the_last_toast() {
    let r = rig();
    let out = r.play(&[(0, osc("9;Step 1 done")), (1000, osc("9;Build finished"))]);
    assert_eq!(
        out,
        vec![
            (0, notify(None, "Step 1 done")),
            (2000, notify(None, "Build finished")),
        ]
    );
}

#[test]
fn burst_of_notifications() {
    let r = rig();
    let script: Vec<(u64, Vec<u8>)> = (0..20u64)
        .map(|i| (i * 50, osc(&format!("9;t{i}"))))
        .collect();

    let out = r.play(&script);

    assert_eq!(out.len(), 2);
    assert_eq!(out[0].0, 0);
    assert_eq!(out[1].0, 2000);
}

#[test]
fn twenty_toasts_in_one_second_pass_the_first_and_the_last() {
    let r = rig();
    let script: Vec<(u64, Vec<u8>)> = (0..20u64)
        .map(|i| (i * 50, osc(&format!("9;t{i}"))))
        .collect();
    let out = r.play(&script);
    assert_eq!(
        out,
        vec![(0, notify(None, "t0")), (2000, notify(None, "t19"))]
    );
}

#[test]
fn window_reopens_after_2_seconds() {
    let r = rig();
    let out = r.play(&[(0, osc("9;one")), (2100, osc("9;two"))]);
    assert_eq!(
        out,
        vec![(0, notify(None, "one")), (2100, notify(None, "two"))]
    );
}

#[test]
fn terminals_do_not_share_the_window() {
    let (a, b) = (rig(), rig());
    a.feed(&osc("9;from a"));
    b.feed(&osc("9;from b"));
    assert_eq!(a.drain_now(), vec![notify(None, "from a")]);
    assert_eq!(b.drain_now(), vec![notify(None, "from b")]);
}

#[test]
fn bell_burst_is_debounced() {
    let r = rig();
    let mut out = Vec::new();
    for i in 0..50u64 {
        r.clock.set_us(i * 4000);
        r.bell();
        r.collect(&mut out);
    }
    r.settle(&mut out);
    assert_eq!(
        out.into_iter().map(|(_, a)| a).collect::<Vec<_>>(),
        vec![OutAlert::Bell]
    );
}

#[test]
fn osc_99_title_only() {
    let r = rig();
    r.feed(&osc_st("99;;Hello world"));
    assert_eq!(r.drain_now(), vec![notify(Some("Hello world"), "")]);
}

#[test]
fn title_chunk_then_body_chunk() {
    let r = rig();
    r.feed(&osc_st("99;i=7:d=0:p=title;Tests"));
    assert_eq!(r.drain_now(), Vec::<OutAlert>::new());
    r.at_ms(500);
    r.feed(&osc_st("99;i=7:p=body;3 failed"));
    assert_eq!(r.drain_now(), vec![notify(Some("Tests"), "3 failed")]);
}

#[test]
fn osc_99_base64_payload_is_decoded() {
    let r = rig();
    r.feed(&osc_st("99;e=1;SGVsbG8="));
    assert_eq!(r.drain_now(), vec![notify(Some("Hello"), "")]);
}

#[test]
fn payload_with_a_semicolon_and_unknown_keys() {
    let r = rig();
    r.feed(&osc_st("99;u=1:a=-focus:o=unfocused;a;b"));
    assert_eq!(r.drain_now(), vec![notify(Some("a;b"), "")]);
}

#[test]
fn unsupported_forms_are_ignored() {
    let r = rig();
    r.feed(&osc_st("99;i=1:p=?;"));
    r.feed(&osc_st("99;p=buttons;Yes"));
    r.feed(&osc_st("99;e=1;!!!"));
    assert_eq!(r.drain_now(), Vec::<OutAlert>::new());
}

#[test]
fn a_stale_chunk_is_dropped() {
    let r = rig();
    let out = r.play(&[
        (0, osc_st("99;i=7:d=0:p=title;Tests")),
        (3000, osc_st("99;i=7:p=body;late")),
    ]);
    assert_eq!(out, vec![(3000, notify(None, "late"))]);
}

#[test]
fn progress_states_map_to_state_and_value() {
    let cases: [(&str, OutAlert); 6] = [
        ("9;4;1;40", progress(ProgressState::Normal, Some(40))),
        ("9;4;1;250", progress(ProgressState::Normal, Some(100))),
        ("9;4;1", progress(ProgressState::Normal, Some(0))),
        ("9;4;2", progress(ProgressState::Error, Some(0))),
        ("9;4;3", progress(ProgressState::Indeterminate, None)),
        ("9;4;4", progress(ProgressState::Paused, Some(0))),
    ];
    for (bytes, expected) in cases {
        let r = rig();
        r.feed(&osc(bytes));
        assert_eq!(r.drain_now(), vec![expected], "for {bytes}");
    }
}

#[test]
fn percent_is_clamped() {
    let r = rig();
    r.feed(&osc("9;4;1;250"));
    assert_eq!(
        r.drain_now(),
        vec![progress(ProgressState::Normal, Some(100))]
    );
}

#[test]
fn error_keeps_the_previous_percent() {
    let r = rig();
    let out = r.play(&[
        (0, osc("9;4;1;60")),
        (200, osc("9;4;2")),
        (400, osc("9;4;4")),
    ]);
    assert_eq!(
        out,
        vec![
            (0, progress(ProgressState::Normal, Some(60))),
            (200, progress(ProgressState::Error, Some(60))),
            (400, progress(ProgressState::Paused, Some(60))),
        ]
    );
}

#[test]
fn remove_reports_a_removal_and_a_second_removal_is_silent() {
    let r = rig();
    let out = r.play(&[
        (0, osc("9;4;4;30")),
        (200, osc("9;4;0")),
        (400, osc("9;4;0")),
    ]);
    assert_eq!(
        out,
        vec![
            (0, progress(ProgressState::Paused, Some(30))),
            (200, removal()),
        ]
    );
}

#[test]
fn a_removal_with_no_state_is_silent() {
    let r = rig();
    let out = r.play(&[(0, osc("9;4;0")), (300, osc("9;4;0")), (600, osc("9;4;0"))]);
    assert_eq!(out, Vec::new());
}

#[test]
fn invalid_forms_are_ignored() {
    let r = rig();
    let out = r.play(&[
        (0, osc("9;4;1;40")),
        (200, osc("9;4;9;10")),
        (400, osc("9;4;1;abc")),
    ]);
    assert_eq!(out, vec![(0, progress(ProgressState::Normal, Some(40)))]);
}

#[test]
fn unchanged_state_is_repeated_as_a_heartbeat() {
    let r = rig();
    let out = r.play(&[
        (0, osc("9;4;1;99")),
        (2000, osc("9;4;1;99")),
        (6000, osc("9;4;1;99")),
    ]);
    assert_eq!(
        out,
        vec![
            (0, progress(ProgressState::Normal, Some(99))),
            (6000, progress(ProgressState::Normal, Some(99))),
        ]
    );
}
