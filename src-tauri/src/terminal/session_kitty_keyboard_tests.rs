use super::*;
use crate::terminal::config::kitty_keyboard_enabled;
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

impl Sink {
    fn bytes(&self) -> Vec<u8> {
        self.0.lock().unwrap().clone()
    }
}

// Legacy keys and query replies reach the sink through wezterm's writer thread, so a
// negative assertion needs the full wait; a positive one stops 40 ms after the first byte.
fn settle(sink: &Sink) -> Vec<u8> {
    let deadline = Instant::now() + Duration::from_millis(250);
    while sink.bytes().is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    std::thread::sleep(Duration::from_millis(40));
    sink.bytes()
}

fn session_with(setup: &[u8], config: NergalTerminalConfig) -> (TerminalSession, Sink) {
    let sink = Sink::default();
    let mut s = TerminalSession::with_config(80, 24, Box::new(sink.clone()), config);
    s.advance_bytes(setup);
    (s, sink)
}

fn press(setup: &[u8], event: &TerminalKeyEvent) -> Vec<u8> {
    let (mut s, sink) = session_with(setup, NergalTerminalConfig::new());
    s.key_down(event).unwrap();
    settle(&sink)
}

fn answer_to(setup: &[u8]) -> Vec<u8> {
    let (mut s, sink) = session_with(b"", NergalTerminalConfig::new());
    s.advance_bytes(setup);
    settle(&sink)
}

const fn all(bytes: &'static [u8]) -> [&'static [u8]; 4] {
    [bytes, bytes, bytes, bytes]
}

const CONTEXTS: [&[u8]; 4] = [b"", b"\x1b[>1u", b"\x1b[>5u", b"\x1b[>9u"];

type Row = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    [&'static [u8]; 4],
);

// Columns: S0, F1, F5, F9. Row 29 is its own test because it is a bug fix, not a baseline.
#[rustfmt::skip]
const ROWS: &[Row] = &[
    ("1 Enter", "Enter", "Enter", "", [b"\r", b"\r", b"\r", b"\x1b[13;1u"]),
    ("2 Shift+Enter", "Enter", "Enter", "s", [b"\r", b"\x1b[13;2u", b"\x1b[13;2u", b"\x1b[13;2u"]),
    ("3 Ctrl+Enter", "Enter", "Enter", "c", [b"\r", b"\x1b[13;5u", b"\x1b[13;5u", b"\x1b[13;5u"]),
    ("4 Alt+Enter", "Enter", "Enter", "a", [b"\x1b\r", b"\x1b[13;3u", b"\x1b[13;3u", b"\x1b[13;3u"]),
    ("5 Escape", "Escape", "Escape", "", [b"\x1b", b"\x1b[27u", b"\x1b[27u", b"\x1b[27;1u"]),
    ("6 Ctrl+Escape", "Escape", "Escape", "c", [b"\x1b", b"\x1b[27;5u", b"\x1b[27;5u", b"\x1b[27;5u"]),
    ("6 Alt+Escape", "Escape", "Escape", "a", [b"\x1b\x1b", b"\x1b[27;3u", b"\x1b[27;3u", b"\x1b[27;3u"]),
    ("6 Shift+Escape", "Escape", "Escape", "s", [b"\x1b", b"\x1b[27;2u", b"\x1b[27;2u", b"\x1b[27;2u"]),
    ("7 Tab", "Tab", "Tab", "", [b"\t", b"\t", b"\t", b"\x1b[9;1u"]),
    ("8 Shift+Tab", "Tab", "Tab", "s", [b"\x1b[Z", b"\x1b[9;2u", b"\x1b[9;2u", b"\x1b[9;2u"]),
    ("9 Backspace", "Backspace", "Backspace", "", [b"\x7f", b"\x7f", b"\x7f", b"\x1b[127;1u"]),
    ("10 Ctrl+Backspace", "Backspace", "Backspace", "c", [b"\x17", b"\x1b[127;5u", b"\x1b[127;5u", b"\x1b[127;5u"]),
    ("11 Delete", "Delete", "Delete", "", all(b"\x1b[3~")),
    ("12 Ctrl+Delete", "Delete", "Delete", "c", all(b"\x1b[3;5~")),
    ("13 a", "KeyA", "a", "", all(b"a")),
    ("14 Shift+a", "KeyA", "A", "s", all(b"A")),
    ("15 Shift+Space", "Space", " ", "s", all(b" ")),
    ("16 Alt+a", "KeyA", "a", "a", [b"\x1ba", b"\x1b[97;3u", b"\x1b[97;3u", b"\x1b[97;3u"]),
    ("17 Ctrl+c", "KeyC", "c", "c", [b"\x03", b"\x1b[99;5u", b"\x1b[99;5u", b"\x1b[99;5u"]),
    ("18 Ctrl+Shift+a", "KeyA", "A", "cs", [b"\x01", b"\x1b[97;6u", b"\x1b[97:65;6u", b"\x1b[97;6u"]),
    ("19 Ctrl+Space", "Space", " ", "c", [b"\x00", b"\x1b[32;5u", b"\x1b[32;5u", b"\x1b[32;5u"]),
    ("20 Space", "Space", " ", "", [b" ", b" ", b" ", b"\x1b[32;1u"]),
    ("21 e-acute", "Semicolon", "é", "", [b"\xc3\xa9", b"\xc3\xa9", b"\xc3\xa9", b"\x1b[233;1u"]),
    ("22 Alt+e-acute", "Semicolon", "é", "a", [b"\x1b\xc3\xa9", b"\x1b[233;3u", b"\x1b[233;3u", b"\x1b[233;3u"]),
    ("23 IME text", "IME", "é", "", all(b"\xc3\xa9")),
    ("24 Up", "ArrowUp", "ArrowUp", "", all(b"\x1b[A")),
    ("24 Ctrl+Up", "ArrowUp", "ArrowUp", "c", all(b"\x1b[1;5A")),
    ("25 Home", "Home", "Home", "", all(b"\x1b[H")),
    ("25 End", "End", "End", "", all(b"\x1b[F")),
    ("25 PageUp", "PageUp", "PageUp", "", all(b"\x1b[5~")),
    ("25 Insert", "Insert", "Insert", "", all(b"\x1b[2~")),
    ("26 F1", "F1", "F1", "", all(b"\x1bOP")),
    ("26 Ctrl+F5", "F5", "F5", "c", all(b"\x1b[15;5~")),
    ("27 F13", "F13", "F13", "", [b"\x1b[25~", b"\x1b[57376;1u", b"\x1b[57376;1u", b"\x1b[57376;1u"]),
    ("28 Numpad1 typed 1", "Numpad1", "1", "", [b"1", b"1", b"1", b"\x1b[57400;129u"]),
    ("30 NumpadEnter", "NumpadEnter", "Enter", "", [b"\r", b"\r", b"\r", b"\x1b[57414;1u"]),
    ("31 Ctrl+NumpadEnter", "NumpadEnter", "Enter", "c", [b"\r", b"\x1b[13;5u", b"\x1b[13;5u", b"\x1b[57414;5u"]),
    ("31 Shift+NumpadEnter", "NumpadEnter", "Enter", "s", [b"\r", b"\x1b[13;2u", b"\x1b[13;2u", b"\x1b[57414;2u"]),
    ("32 Shift alone", "ShiftLeft", "Shift", "s", all(b"")),
    ("32 Ctrl alone", "ControlLeft", "Control", "c", all(b"")),
];

fn matrix_failures(setup: &[u8], column: usize, config_off: bool) -> Vec<String> {
    ROWS.iter()
        .filter_map(|(name, code, key, mods, expected)| {
            let config = NergalTerminalConfig::new().with_kitty_keyboard(!config_off);
            let (mut s, sink) = session_with(setup, config);
            s.key_down(&ev(code, key, mods)).unwrap();
            let got = settle(&sink);
            (got != expected[column]).then(|| {
                format!(
                    "{name}: got {:?}, want {:?}",
                    String::from_utf8_lossy(&got),
                    String::from_utf8_lossy(expected[column])
                )
            })
        })
        .collect()
}

#[test]
fn flags_zero_keeps_every_legacy_key_byte_for_byte() {
    assert_eq!(matrix_failures(CONTEXTS[0], 0, false), Vec::<String>::new());
}

#[test]
fn flags_1_routes_keys_per_the_matrix() {
    assert_eq!(matrix_failures(CONTEXTS[1], 1, false), Vec::<String>::new());
}

#[test]
fn flags_5_routes_keys_per_the_matrix() {
    assert_eq!(matrix_failures(CONTEXTS[2], 2, false), Vec::<String>::new());
}

#[test]
fn flags_9_routes_keys_per_the_matrix() {
    assert_eq!(matrix_failures(CONTEXTS[3], 3, false), Vec::<String>::new());
}

#[test]
fn flags_13_escapes_unshifted_text_and_keeps_shifted_text() {
    let cases: [(&str, &str, &str, &[u8]); 3] = [
        ("KeyA", "a", "", b"\x1b[97;1u"),
        ("KeyA", "A", "s", b"A"),
        ("Semicolon", "é", "", b"\x1b[233;1u"),
    ];
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|(code, key, mods, want)| {
            let got = press(b"\x1b[>13u", &ev(code, key, mods));
            (got != *want).then(|| format!("{key}: got {got:?}"))
        })
        .collect();
    assert_eq!(failures, Vec::<String>::new());
}

#[test]
fn the_kill_switch_leaves_every_legacy_key_unchanged_after_a_push() {
    assert_eq!(matrix_failures(b"\x1b[>5u", 0, true), Vec::<String>::new());
}

#[test]
fn keypad_navigation_keys_with_num_lock_off_send_the_navigation_bytes_in_every_context() {
    let cases: [(&str, &str); 2] = [("Numpad1", "End"), ("Numpad8", "ArrowUp")];
    let wants: [&[u8]; 2] = [b"\x1b[F", b"\x1b[A"];
    let mut failures = Vec::new();
    for setup in CONTEXTS {
        for ((code, key), want) in cases.iter().zip(wants) {
            let got = press(setup, &ev(code, key, ""));
            if got != want {
                failures.push(format!("{code} typed {key} after {setup:?}: got {got:?}"));
            }
        }
    }
    assert_eq!(failures, Vec::<String>::new());
}

#[test]
fn flags_that_hold_neither_disambiguate_nor_all_keys_behave_like_flags_zero() {
    assert_eq!(press(b"\x1b[>2u", &ev("Enter", "Enter", "c")), b"\r");
    assert_eq!(
        press(b"\x1b[>2u", &ev("Backspace", "Backspace", "c")),
        b"\x17"
    );
}

#[test]
fn flags_3_write_ctrl_enter_exactly_once() {
    assert_eq!(
        press(b"\x1b[>3u", &ev("Enter", "Enter", "c")),
        b"\x1b[13;5u"
    );
}

#[test]
fn ctrl_backspace_deletes_a_word_again_after_the_push_is_popped() {
    assert_eq!(
        press(b"\x1b[>5u\x1b[<u", &ev("Backspace", "Backspace", "c")),
        b"\x17"
    );
}

#[test]
fn keys_pressed_in_order_reach_the_sink_in_order_while_kitty_keys_are_active() {
    let (mut s, sink) = session_with(b"\x1b[>5u", NergalTerminalConfig::new());
    for (code, key, mods) in [
        ("KeyH", "h", ""),
        ("KeyI", "i", ""),
        ("Enter", "Enter", "s"),
        ("KeyX", "x", ""),
    ] {
        s.key_down(&ev(code, key, mods)).unwrap();
    }
    assert_eq!(settle(&sink), b"hi\x1b[13;2ux");
}

#[test]
fn modify_other_keys_never_rewrites_text_once_the_agent_pushed_kitty_flags() {
    let (mut s, sink) = session_with(b"\x1b[>4;2m\x1b[>5u", NergalTerminalConfig::new());
    s.key_down(&ev("Space", " ", "s")).unwrap();
    s.key_down(&ev("Semicolon", "É", "s")).unwrap();
    let got = settle(&sink);
    assert!(
        !got.windows(3).any(|w| w == b"\x1b[2"),
        "no ESC[27;... form: {got:?}"
    );
    assert_eq!(got, b" \xc3\x89");
}

// Columns: MOK0, CC, POP, EXIT, RIS. CC is what Claude Code writes at startup.
type MokRow = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    [&'static [u8]; 5],
);

#[rustfmt::skip]
const MOK_ROWS: &[MokRow] = &[
    ("M1 Shift+Space", "Space", " ", "s", [b"\x1b[27;2;32~", b" ", b" ", b" ", b" "]),
    ("M2 Shift+E-acute", "Semicolon", "É", "s", [b"\x1b[27;2;201~", b"\xc3\x89", b"\xc3\x89", b"\xc3\x89", b"\xc3\x89"]),
    ("M3 Ctrl+Enter", "Enter", "Enter", "c", [b"\x1b[27;5;13~", b"\x1b[13;5u", b"\r", b"\r", b"\r"]),
    ("M4 Ctrl+c", "KeyC", "c", "c", [b"\x1b[27;5;99~", b"\x1b[99;5u", b"\x03", b"\x03", b"\x03"]),
    ("M5 Ctrl+r", "KeyR", "r", "c", [b"\x1b[27;5;114~", b"\x1b[114;5u", b"\x12", b"\x12", b"\x12"]),
    ("M5 Ctrl+Backspace", "Backspace", "Backspace", "c", [b"\x1b[27;5;119~", b"\x1b[127;5u", b"\x17", b"\x17", b"\x17"]),
    ("M6 a", "KeyA", "a", "", all5(b"a")),
    ("M6 Enter", "Enter", "Enter", "", all5(b"\r")),
];

const fn all5(bytes: &'static [u8]) -> [&'static [u8]; 5] {
    [bytes, bytes, bytes, bytes, bytes]
}

const MOK_CONTEXTS: [&[u8]; 5] = [
    b"\x1b[>4;2m",
    b"\x1b[>4;2m\x1b[>5u",
    b"\x1b[>4;2m\x1b[>5u\x1b[<u",
    b"\x1b[>4;2m\x1b[>5u\x1b[<u\x1b[>4m",
    b"\x1b[>4;2m\x1b[>5u\x1bc",
];

fn mok_failures(column: usize) -> Vec<String> {
    MOK_ROWS
        .iter()
        .filter_map(|(name, code, key, mods, expected)| {
            let got = press(MOK_CONTEXTS[column], &ev(code, key, mods));
            (got != expected[column]).then(|| {
                format!(
                    "{name}: got {:?}, want {:?}",
                    String::from_utf8_lossy(&got),
                    String::from_utf8_lossy(expected[column])
                )
            })
        })
        .collect()
}

#[test]
fn modify_other_keys_alone_still_encodes_chords_when_kitty_is_not_involved() {
    assert_eq!(mok_failures(0), Vec::<String>::new());
}

#[test]
fn while_kitty_keys_are_active_modify_other_keys_has_no_effect() {
    assert_eq!(mok_failures(1), Vec::<String>::new());
}

#[test]
fn a_pop_to_flags_zero_clears_modify_other_keys_without_the_agent_resetting_it() {
    assert_eq!(mok_failures(2), Vec::<String>::new());
}

#[test]
fn an_agent_that_resets_modify_other_keys_itself_leaves_legacy_keys_after_exit() {
    assert_eq!(mok_failures(3), Vec::<String>::new());
}

#[test]
fn a_full_reset_to_flags_zero_clears_modify_other_keys() {
    assert_eq!(mok_failures(4), Vec::<String>::new());
}

#[test]
fn entering_the_alternate_screen_is_not_a_pop_so_modify_other_keys_stays_set() {
    let got = press(b"\x1b[>4;2m\x1b[>5u\x1b[?1049h", &ev("Enter", "Enter", "c"));
    assert_eq!(got, b"\x1b[27;5;13~");
}

#[test]
fn a_modify_other_keys_set_after_the_pop_survives_it() {
    let got = press(b"\x1b[>5u\x1b[<u\x1b[>4;2m", &ev("KeyC", "c", "c"));
    assert_eq!(got, b"\x1b[27;5;99~");
}

const SHELL_KEYS: [(&str, &str, &str); 3] = [
    ("KeyC", "c", "c"),
    ("KeyR", "r", "c"),
    ("Backspace", "Backspace", "c"),
];
const SHELL_BYTES: &[u8] = b"\x03\x12\x17";

fn shell_keys_after(feed: impl FnOnce(&mut TerminalSession)) -> Vec<u8> {
    let (mut s, sink) = session_with(b"", NergalTerminalConfig::new());
    feed(&mut s);
    for (code, key, mods) in SHELL_KEYS {
        s.key_down(&ev(code, key, mods)).unwrap();
    }
    settle(&sink)
}

fn feed_whole(bytes: &[u8]) -> Vec<u8> {
    shell_keys_after(|s| {
        s.advance_bytes(bytes);
    })
}

fn feed_byte_by_byte(bytes: &[u8]) -> Vec<u8> {
    shell_keys_after(|s| {
        for b in bytes {
            s.advance_bytes(&[*b]);
        }
    })
}

#[test]
fn the_shell_gets_legacy_keys_after_the_agent_exits_however_the_bytes_were_split() {
    let exit = b"\x1b[>4;2m\x1b[>5u\x1b[<u";
    assert_eq!(feed_whole(exit), SHELL_BYTES, "one write");
    assert_eq!(feed_byte_by_byte(exit), SHELL_BYTES, "byte by byte");
}

struct Xorshift(u64);

impl Xorshift {
    fn next(&mut self, below: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % below
    }
}

// An agent only asks for modifyOtherKeys while its kitty flags are active, so the generator
// models the stack to emit that request only then. Pushes use active flags only: leaving the
// active state by a push is not a boundary action of D8. The invariant is that any run ending at
// flags 0 leaves the shell with legacy keys.
fn generated_run(rng: &mut Xorshift) -> Vec<u8> {
    const PUSH_FLAGS: [u16; 4] = [1, 5, 9, 13];
    const SET_FLAGS: [u16; 6] = [1, 2, 4, 5, 9, 13];
    let mut stack: Vec<u16> = Vec::new();
    let mut out: Vec<u8> = Vec::new();
    for _ in 0..(1 + rng.next(12)) {
        let top = stack.last().copied().unwrap_or(0);
        match rng.next(7) {
            0 => {
                let f = PUSH_FLAGS[rng.next(4) as usize];
                stack.push(f);
                out.extend(format!("\x1b[>{f}u").bytes());
            }
            1 => {
                stack.pop();
                out.extend(b"\x1b[<u");
            }
            2 => {
                let n = 2 + rng.next(2) as usize;
                for _ in 0..n {
                    stack.pop();
                }
                out.extend(format!("\x1b[<{n}u").bytes());
            }
            3 => {
                let f = SET_FLAGS[rng.next(6) as usize];
                let mode = 1 + rng.next(3);
                let next = match mode {
                    1 => f,
                    2 => top | f,
                    _ => top & !f,
                };
                stack.pop();
                stack.push(next);
                out.extend(format!("\x1b[={f};{mode}u").bytes());
            }
            4 => {
                stack.clear();
                out.extend(b"\x1bc");
            }
            5 if top & 0b1001 != 0 => out.extend(b"\x1b[>4;2m"),
            _ => out.extend(b"\x1b[>4m"),
        }
    }
    out.extend(b"\x1b[<999u");
    out
}

#[test]
fn any_run_that_ends_at_flags_zero_leaves_the_shell_with_legacy_keys() {
    let mut rng = Xorshift(0x9E37_79B9_7F4A_7C15);
    let mut failures = Vec::new();
    for _ in 0..30 {
        let run = generated_run(&mut rng);
        let whole = feed_whole(&run);
        let split = feed_byte_by_byte(&run);
        if whole != SHELL_BYTES || split != SHELL_BYTES {
            failures.push(format!(
                "{:?}: whole {whole:?}, split {split:?}",
                String::from_utf8_lossy(&run)
            ));
        }
    }
    assert_eq!(failures, Vec::<String>::new());
}

#[test]
fn the_kitty_stack_answers_queries_per_the_protocol() {
    let cases: [(&[u8], &[u8], &str); 8] = [
        (b"", b"\x1b[?0u", "empty stack"),
        (b"\x1b[>5u", b"\x1b[?5u", "push"),
        (
            b"\x1b[>1u\x1b[>5u\x1b[<u",
            b"\x1b[?1u",
            "pop restores the previous entry",
        ),
        (
            b"\x1b[?1049h\x1b[>1u",
            b"\x1b[?1u",
            "alternate screen holds its own entry",
        ),
        (
            b"\x1b[?1049h\x1b[>1u\x1b[?1049l",
            b"\x1b[?0u",
            "main screen stack untouched by the alternate one",
        ),
        (b"\x1b[=1;1u", b"\x1b[?1u", "set"),
        (b"\x1b[>5u\x1bc", b"\x1b[?0u", "full reset clears the stack"),
        (b"\x1b[>5u\x1b[>5u", b"\x1b[?5u", "repeated push"),
    ];
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|(setup, want, why)| {
            let got = answer_to(&[*setup, b"\x1b[?u"].concat());
            (got != *want).then(|| format!("{why}: got {got:?}, want {want:?}"))
        })
        .collect();
    assert_eq!(failures, Vec::<String>::new());
}

#[test]
fn two_hundred_pushes_do_not_panic_and_the_newest_entry_wins() {
    let setup = b"\x1b[>5u".repeat(200);
    assert_eq!(
        answer_to(&[setup.as_slice(), b"\x1b[?u"].concat()),
        b"\x1b[?5u"
    );
}

#[test]
fn the_kill_switch_session_stays_silent_after_a_push_and_a_query() {
    let (mut s, sink) = session_with(b"", NergalTerminalConfig::new().with_kitty_keyboard(false));
    s.advance_bytes(b"\x1b[>5u\x1b[?u");
    assert_eq!(settle(&sink), b"");
}

#[test]
fn the_kill_switch_env_value_disables_only_on_one() {
    assert!(kitty_keyboard_enabled(None));
    assert!(!kitty_keyboard_enabled(Some("1")));
    assert!(kitty_keyboard_enabled(Some("0")));
}
