use super::*;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Captured {
    fn drain(&self) -> String {
        let deadline = Instant::now() + Duration::from_millis(500);
        loop {
            let bytes = std::mem::take(&mut *self.0.lock().unwrap());
            if !bytes.is_empty() || Instant::now() >= deadline {
                return String::from_utf8_lossy(&bytes).into_owned();
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

fn session(cols: u16, rows: u16) -> (TerminalSession, Captured) {
    let w = Captured::default();
    (TerminalSession::new(cols, rows, Box::new(w.clone())), w)
}

#[test]
fn fresh_session_reports_no_title() {
    let (mut s, _w) = session(20, 3);
    assert_eq!(s.grid_snapshot().title, None);
}

#[test]
fn output_without_a_title_sequence_reports_no_title() {
    let (mut s, _w) = session(20, 3);
    s.advance_bytes(b"hello\r\n");
    assert_eq!(s.grid_snapshot().title, None);
}

#[test]
fn a_title_set_by_the_program_is_reported_even_when_it_equals_the_default() {
    let (mut s, _w) = session(20, 3);
    s.advance_bytes(b"\x1b]2;wezterm\x07");
    assert_eq!(s.grid_snapshot().title.as_deref(), Some("wezterm"));
}

#[test]
fn window_title_report_stays_silent() {
    let (mut s, w) = session(80, 24);
    s.advance_bytes(b"\x1b[21t");
    s.advance_bytes(b"\x1b[c");
    let answer = w.drain();
    assert!(answer.starts_with("\x1b[?"), "{answer:?}");
    assert!(!answer.contains("\x1b]l"), "{answer:?}");
    assert!(!answer.contains("wezterm"), "{answer:?}");
}

#[test]
fn window_title_report_alone_writes_nothing() {
    let (mut s, w) = session(80, 24);
    s.advance_bytes(b"\x1b]2;secret title\x07\x1b[21t");
    assert_eq!(w.drain(), "");
}

#[test]
fn blinking_text_snapshots_like_plain_text() {
    let (mut s, _w) = session(20, 3);
    s.advance_bytes(b"\x1b[5mx\x1b[0m y");
    let grid = s.grid_snapshot();
    let blink = serde_json::to_value(&grid.rows[0][0]).unwrap();
    assert_eq!(blink["ch"], "x");
    assert!(
        !blink
            .as_object()
            .unwrap()
            .keys()
            .any(|k| k.contains("blink")),
        "{blink}"
    );
    let plain = serde_json::to_value(&grid.rows[0][2]).unwrap();
    let mut keys_a: Vec<_> = blink.as_object().unwrap().keys().cloned().collect();
    let mut keys_b: Vec<_> = plain.as_object().unwrap().keys().cloned().collect();
    keys_a.sort();
    keys_b.sort();
    assert_eq!(keys_a, keys_b);
}

#[test]
fn scrollback_retains_ten_thousand_rows_beyond_the_screen() {
    let (mut s, _w) = session(80, 24);
    let mut out = Vec::new();
    for n in 0..10_050 {
        out.extend_from_slice(format!("line {n}\r\n").as_bytes());
    }
    s.advance_bytes(&out);
    assert_eq!(s.terminal.screen().scrollback_rows(), 10_024);
}
