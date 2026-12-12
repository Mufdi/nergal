use super::*;
use crate::terminal::kitty_keyboard::encode;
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

fn session() -> (TerminalSession, Sink) {
    let sink = Sink::default();
    let s = TerminalSession::new(80, 24, Box::new(sink.clone()));
    (s, sink)
}

fn ctrl_c_after(feed: impl FnOnce(&mut TerminalSession)) -> Vec<u8> {
    let (mut s, sink) = session();
    feed(&mut s);
    s.key_down(&ev("KeyC", "c", "c")).unwrap();
    let deadline = Instant::now() + Duration::from_millis(250);
    while sink.0.lock().unwrap().is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    std::thread::sleep(Duration::from_millis(40));
    sink.0.lock().unwrap().clone()
}

fn encoded(code: &str, key: &str, mods: &str, flags: u16) -> String {
    let bytes = encode(&ev(code, key, mods), flags).unwrap();
    String::from_utf8_lossy(&bytes).replace('\x1b', "ESC")
}

#[test]
fn the_num_lock_bit_is_only_set_for_keypad_digits_under_flag_8() {
    let mut failures = Vec::new();
    for (flags, ctrl, alt) in [
        (1, "ESC[49;5u", "ESC[49;3u"),
        (5, "ESC[49;5u", "ESC[49;3u"),
        (9, "ESC[57400;133u", "ESC[57400;131u"),
        (13, "ESC[57400;133u", "ESC[57400;131u"),
    ] {
        for (mods, want) in [("c", ctrl), ("a", alt)] {
            let got = encoded("Numpad1", "1", mods, flags);
            if got != want {
                failures.push(format!("flags {flags} mods {mods}: {got}, want {want}"));
            }
        }
    }
    assert_eq!(failures, Vec::<String>::new());
}

const PUSH_SET_POP: &[u8] = b"\x1b[>5u\x1b[>4;2m\x1b[<u";

#[test]
fn push_set_and_pop_in_one_write_leaves_the_shell_with_ctrl_c() {
    let got = ctrl_c_after(|s| {
        s.advance_bytes(PUSH_SET_POP);
    });
    assert_eq!(got, b"\x03");
}

#[test]
fn push_set_and_pop_byte_by_byte_leaves_the_shell_with_ctrl_c() {
    let got = ctrl_c_after(|s| {
        for b in PUSH_SET_POP {
            s.advance_bytes(&[*b]);
        }
    });
    assert_eq!(got, b"\x03");
}

fn flags_after(bytes: &[u8]) -> u16 {
    let (mut s, _sink) = session();
    s.advance_bytes(bytes);
    s.kitty_flags()
}

#[test]
fn flags_left_on_the_alternate_screen_do_not_reach_the_next_program_that_enters_it() {
    assert_eq!(flags_after(b"\x1b[?1049h\x1b[>1u\x1b[?1049l\x1b[?1049h"), 0);
}

#[test]
fn a_program_that_dies_in_the_alternate_screen_leaves_no_flags_after_the_screen_is_left() {
    assert_eq!(flags_after(b"\x1b[?1049h\x1b[>1u\x1b[?1049l"), 0);
}

#[test]
fn entering_the_alternate_screen_again_starts_with_an_empty_stack() {
    assert_eq!(flags_after(b"\x1b[?1049h\x1b[>1u\x1b[?1049h"), 0);
}

#[test]
fn the_alternate_screen_cleanup_leaves_the_primary_screen_stack_alone() {
    assert_eq!(flags_after(b"\x1b[>5u\x1b[?1049h\x1b[>1u\x1b[?1049l"), 5);
}

#[test]
fn flags_pushed_after_entering_the_alternate_screen_still_apply_there() {
    assert_eq!(flags_after(b"\x1b[?1049h\x1b[>5u"), 5);
}
