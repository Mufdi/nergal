use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::alerts::{OutAlert, ProgressState, ProgressUpdate};
use super::session::TerminalSession;

const DA1_QUERY: &[u8] = b"\x1b[c";
const DA1_ANSWER: &[u8] = b"\x1b[?65;4;6;18;22c";

#[derive(Clone, Default)]
struct CapturedWriter(Arc<Mutex<Vec<u8>>>);

impl Write for CapturedWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl CapturedWriter {
    fn wait_for(&self, len: usize) -> Vec<u8> {
        let deadline = Instant::now() + Duration::from_millis(500);
        loop {
            let bytes = self.0.lock().unwrap().clone();
            if bytes.len() >= len || Instant::now() >= deadline {
                return bytes;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

fn fresh() -> (TerminalSession, CapturedWriter) {
    let w = CapturedWriter::default();
    (TerminalSession::new(80, 24, Box::new(w.clone())), w)
}

fn alerts_after(bytes: &[u8]) -> Vec<OutAlert> {
    let (mut s, _w) = fresh();
    s.advance_bytes(bytes);
    s.alerts().drain(Instant::now()).0
}

fn notify(title: Option<&str>, body: &str) -> OutAlert {
    OutAlert::Notify {
        title: title.map(str::to_string),
        body: body.to_string(),
    }
}

#[test]
fn osc_9_through_advance_bytes_yields_exactly_one_notify() {
    assert_eq!(
        alerts_after(b"\x1b]9;Build finished\x07"),
        vec![notify(None, "Build finished")]
    );
}

#[test]
fn osc_9_4_yields_one_progress_and_no_notify() {
    assert_eq!(
        alerts_after(b"\x1b]9;4;1;40\x07"),
        vec![OutAlert::Progress(ProgressUpdate {
            state: Some(ProgressState::Normal),
            value: Some(40),
        })]
    );
}

#[test]
fn osc_9_text_with_a_semicolon_keeps_the_whole_body() {
    assert_eq!(alerts_after(b"\x1b]9;a;b\x07"), vec![notify(None, "a;b")]);
}

#[test]
fn osc_777_body_keeps_its_semicolons_through_the_session() {
    assert_eq!(
        alerts_after(b"\x1b]777;notify;T;b;c\x07"),
        vec![notify(Some("T"), "b;c")]
    );
}

#[test]
fn a_lone_bel_yields_one_bell() {
    assert_eq!(alerts_after(b"\x07"), vec![OutAlert::Bell]);
}

#[test]
fn a_bel_that_ends_an_osc_is_not_a_bell() {
    assert_eq!(alerts_after(b"\x1b]0;title\x07"), Vec::<OutAlert>::new());
}

#[test]
fn a_progress_sequence_split_across_two_reads_yields_40() {
    let (mut s, _w) = fresh();
    s.advance_bytes(b"\x1b]9;4;1;4");
    s.advance_bytes(b"0\x07");
    assert_eq!(
        s.alerts().drain(Instant::now()).0,
        vec![OutAlert::Progress(ProgressUpdate {
            state: Some(ProgressState::Normal),
            value: Some(40),
        })]
    );
}

#[test]
fn osc_99_writes_nothing_to_the_pty() {
    let (mut s, w) = fresh();
    s.advance_bytes(b"\x1b]99;i=1:p=?;\x1b\\");
    s.advance_bytes(b"\x1b]99;;Hello\x1b\\");
    s.advance_bytes(DA1_QUERY);
    assert_eq!(w.wait_for(DA1_ANSWER.len()), DA1_ANSWER);
}
