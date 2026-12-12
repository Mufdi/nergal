use super::*;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CAP: usize = 1_048_576;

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

fn session() -> (TerminalSession, Captured) {
    let w = Captured::default();
    (TerminalSession::new(80, 24, Box::new(w.clone())), w)
}

fn osc52(selection: &str, payload: &[u8], terminator: &str) -> Vec<u8> {
    let mut out = format!("\x1b]52;{selection};").into_bytes();
    out.extend_from_slice(STANDARD.encode(payload).as_bytes());
    out.extend_from_slice(terminator.as_bytes());
    out
}

fn write_of(bytes: &[u8]) -> ClipboardWrite {
    let (mut s, _) = session();
    s.advance_bytes(bytes);
    s.take_clipboard_writes()
}

#[test]
fn a_clipboard_write_yields_its_text_once() {
    let (mut s, _) = session();
    s.advance_bytes(b"\x1b]52;c;aGVsbG8=\x07");

    assert_eq!(s.take_clipboard_writes().text.as_deref(), Some("hello"));
    assert_eq!(s.take_clipboard_writes(), ClipboardWrite::default());
}

#[test]
fn an_empty_selection_field_writes_the_clipboard() {
    assert_eq!(
        write_of(b"\x1b]52;;aGVsbG8=\x1b\\").text.as_deref(),
        Some("hello")
    );
}

#[test]
fn writes_that_must_not_touch_the_clipboard_yield_nothing() {
    let cases: [(&str, &[u8]); 4] = [
        ("primary selection", b"\x1b]52;p;aGVsbG8=\x07"),
        ("clear form", b"\x1b]52;c\x07"),
        ("empty write", b"\x1b]52;c;\x07"),
        ("invalid base64", b"\x1b]52;c;!!!\x07"),
    ];
    for (name, bytes) in cases {
        assert_eq!(write_of(bytes), ClipboardWrite::default(), "{name}");
    }
}

#[test]
fn a_payload_over_one_mebibyte_is_dropped_and_exactly_one_is_accepted() {
    let over = write_of(&osc52("c", &vec![b'a'; CAP + 1], "\x07"));
    assert_eq!(over.text, None);
    assert!(over.dropped);

    let at_cap = write_of(&osc52("c", &vec![b'a'; CAP], "\x07"));
    assert_eq!(at_cap.text.map(|t| t.len()), Some(CAP));
    assert!(!at_cap.dropped);
}

#[test]
fn a_clipboard_query_is_never_answered() {
    let (mut s, w) = session();
    s.advance_bytes(b"\x1b]52;c;?\x07");
    s.advance_bytes(b"\x1b[5n");

    let deadline = Instant::now() + Duration::from_millis(500);
    while w.0.lock().unwrap().is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }

    assert_eq!(s.take_clipboard_writes(), ClipboardWrite::default());
    assert_eq!(w.0.lock().unwrap().as_slice(), b"\x1b[0n");
}

#[test]
fn an_empty_write_does_not_replace_an_earlier_text_of_the_same_chunk() {
    let mut bytes = osc52("c", b"one", "\x07");
    bytes.extend_from_slice(b"\x1b]52;c;\x07");
    assert_eq!(write_of(&bytes).text.as_deref(), Some("one"));
}

#[test]
fn two_writes_in_one_chunk_keep_the_last() {
    let mut bytes = osc52("c", b"one", "\x07");
    bytes.extend(osc52("c", b"two", "\x07"));
    assert_eq!(write_of(&bytes).text.as_deref(), Some("two"));
}
