// Red tests for FRI-633 (seek-based tail read). Assumed API in `mod.rs`:
//   read_tail(&Path, usize) -> Result<String>            unchanged signature
//   read_tail_from<R: Read + Seek>(&mut R, len, budget)  core taking the length already read; it must
//                                                        never read past `len`, even if the reader grew
use super::*;
use std::io::Cursor;

// Copy of the previous algorithm; only meaningful for ASCII, where no slice can split a character.
fn old_read_tail_ascii(raw: &str, budget: usize) -> String {
    if raw.len() <= budget {
        return raw.to_string();
    }
    let start = raw.len() - budget;
    let aligned = raw[start..]
        .find('\n')
        .map(|nl| start + nl + 1)
        .unwrap_or(start);
    raw[aligned..].to_string()
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn random_ascii(rng: &mut Rng) -> String {
    let lines = rng.below(60);
    let mut out = String::new();
    for _ in 0..lines {
        let width = rng.below(90);
        for _ in 0..width {
            out.push((b'a' + rng.below(26) as u8) as char);
        }
        if rng.below(10) != 0 {
            out.push('\n');
        }
    }
    out
}

fn write(body: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.jsonl");
    std::fs::write(&path, body).unwrap();
    (dir, path)
}

#[test]
fn ascii_files_match_the_previous_algorithm_for_any_budget() {
    let mut rng = Rng(0x7A11_5EED);
    for case in 0..300 {
        let body = random_ascii(&mut rng);
        let (_dir, path) = write(body.as_bytes());
        let budget = rng.below(body.len() as u64 + 60) as usize;
        assert_eq!(
            read_tail(&path, budget).unwrap(),
            old_read_tail_ascii(&body, budget),
            "case {case}, len {}, budget {budget}",
            body.len()
        );
    }
}

#[test]
fn budget_equal_to_the_length_returns_the_whole_file() {
    let (_dir, path) = write(b"alpha\nbeta\n");
    assert_eq!(read_tail(&path, 11).unwrap(), "alpha\nbeta\n");
}

#[test]
fn cut_inside_a_multibyte_character_starts_at_the_next_line() {
    let body = format!("{}\ntail-line\n", "ñ".repeat(50));
    assert_eq!(body.len(), 111);
    let (_dir, path) = write(body.as_bytes());
    let budget = 60;
    assert!(!body.is_char_boundary(body.len() - budget));
    assert_eq!(read_tail(&path, budget).unwrap(), "tail-line\n");
}

#[test]
fn invalid_utf8_before_the_window_does_not_fail_the_read() {
    let mut body = b"\xff\xfe junk\n".to_vec();
    body.extend_from_slice(b"first\nsecond\n");
    assert_eq!(body.len(), 21);
    let (_dir, path) = write(&body);
    assert_eq!(read_tail(&path, 13).unwrap(), "second\n");
}

#[test]
fn missing_file_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(read_tail(&dir.path().join("absent.jsonl"), 100).is_err());
}

#[test]
fn a_file_that_grew_after_the_length_read_never_exceeds_the_budget() {
    let seen = "aaaa\nbbbb\ncccc\n";
    let grown = format!("{seen}dddd\neeee\nffff\n");
    let mut reader = Cursor::new(grown.into_bytes());
    let got = read_tail_from(&mut reader, seen.len() as u64, 8).unwrap();
    assert_eq!(got, old_read_tail_ascii(seen, 8));
    assert_eq!(got, "cccc\n");
}

#[test]
fn a_small_file_that_grew_is_returned_only_up_to_the_pinned_length() {
    let seen = "one\ntwo\n";
    let grown = format!("{seen}three\n");
    let mut reader = Cursor::new(grown.into_bytes());
    assert_eq!(
        read_tail_from(&mut reader, seen.len() as u64, 1_000).unwrap(),
        seen
    );
}
