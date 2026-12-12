use std::cell::RefCell;

use termwiz::escape::parser::Parser;
use wezterm_term::AlertHandler;

use super::alerts::{AlertRelay, sanitize};

#[test]
fn sanitize_drops_hidden_format_characters() {
    assert_eq!(
        sanitize("a\u{202E}b\u{200B}c\u{2066}d\u{FEFF}e\u{061C}f", 80),
        "abcdef"
    );
}

#[test]
fn unfinished_osc_99_chunks_are_capped_while_accumulating() {
    let relay = AlertRelay::new();
    let parser = RefCell::new(Parser::new());
    let chunk = format!("\x1b]99;i=1:d=0:p=title;{}\x1b\\", "t".repeat(500));
    let body = format!("\x1b]99;i=1:d=0:p=body;{}\x1b\\", "b".repeat(2000));
    for _ in 0..50 {
        for bytes in [chunk.as_bytes(), body.as_bytes()] {
            for action in parser.borrow_mut().parse_as_vec(bytes) {
                relay.observe(&action);
            }
        }
    }
    assert_eq!(relay.pending_osc99_chars(), 80 + 400);
}

#[test]
fn control_characters_in_a_chunk_do_not_eat_the_visible_budget() {
    let relay = AlertRelay::new();
    let parser = RefCell::new(Parser::new());
    let noise = format!("\x1b]99;i=2:d=0:p=title;{}\x1b\\", "\u{202E}".repeat(500));
    let text = "\x1b]99;i=2:d=0:p=title;hello\x1b\\";
    for bytes in [noise.as_bytes(), text.as_bytes()] {
        for action in parser.borrow_mut().parse_as_vec(bytes) {
            relay.observe(&action);
        }
    }
    assert_eq!(relay.pending_osc99_chars(), 5);
}
