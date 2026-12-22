use super::*;
use crate::terminal::kitty_keyboard_tests::ev;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn ctrl_c_after(feed: impl FnOnce(&mut TerminalSession)) -> Vec<u8> {
    let sink = Sink::default();
    let mut s = TerminalSession::new(80, 24, Box::new(sink.clone()));
    feed(&mut s);
    s.key_down(&ev("KeyC", "c", "c")).unwrap();
    let deadline = Instant::now() + Duration::from_millis(250);
    while sink.0.lock().unwrap().is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    std::thread::sleep(Duration::from_millis(40));
    sink.0.lock().unwrap().clone()
}

const LEAVE_BY_PUSH: &[u8] = b"\x1b[>5u\x1b[>4;2m\x1b[>2u";

#[test]
fn pushing_inactive_flags_over_active_ones_clears_modify_other_keys() {
    let whole = ctrl_c_after(|s| {
        s.advance_bytes(LEAVE_BY_PUSH);
    });
    assert_eq!(whole, b"\x03", "one write");
    let split = ctrl_c_after(|s| {
        for b in LEAVE_BY_PUSH {
            s.advance_bytes(&[*b]);
        }
    });
    assert_eq!(split, b"\x03", "byte by byte");
}

#[test]
fn pushing_more_active_flags_keeps_the_agent_in_kitty_mode() {
    let got = ctrl_c_after(|s| {
        s.advance_bytes(b"\x1b[>5u\x1b[>4;2m\x1b[>9u");
    });
    assert_eq!(got, b"\x1b[99;5u");
}

#[test]
fn a_modify_other_keys_set_after_the_push_survives_it() {
    let got = ctrl_c_after(|s| {
        s.advance_bytes(b"\x1b[>5u\x1b[>4;2m\x1b[>2u\x1b[>4;2m");
    });
    assert_eq!(got, b"\x1b[27;5;99~");
}
