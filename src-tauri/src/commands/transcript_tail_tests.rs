use std::cell::Cell;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::rc::Rc;

use super::*;

struct Counting {
    inner: Cursor<Vec<u8>>,
    read: Rc<Cell<usize>>,
}

impl Read for Counting {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.read.set(self.read.get() + n);
        Ok(n)
    }
}

impl Seek for Counting {
    fn seek(&mut self, from: SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(from)
    }
}

fn line(kind: &str, text: &str) -> String {
    serde_json::json!({"type": kind, "message": {"content": text}}).to_string()
}

fn transcript(entries: usize) -> Vec<u8> {
    let mut lines = Vec::new();
    for n in 0..entries {
        lines.push(line("assistant", &format!("entry {n} {}", "x".repeat(80))));
        if n % 7 == 0 {
            lines.push("not json".to_string());
            lines.push(line("system", "ignored"));
            lines.push(line("user", ""));
        }
    }
    lines.join("\n").into_bytes()
}

fn counting(bytes: Vec<u8>) -> (Counting, Rc<Cell<usize>>) {
    let read = Rc::new(Cell::new(0));
    (
        Counting {
            inner: Cursor::new(bytes),
            read: read.clone(),
        },
        read,
    )
}

#[test]
fn a_short_tail_reads_only_the_end_of_the_file() {
    let bytes = transcript(5000);
    let total = bytes.len();
    let (mut reader, read) = counting(bytes);

    let entries = tail_entries(&mut reader, 3, 4096).unwrap();

    let contents: Vec<_> = entries.iter().map(|e| e.content.as_str()).collect();
    assert!(contents[2].starts_with("entry 4999 "), "{contents:?}");
    assert!(contents[0].starts_with("entry 4997 "), "{contents:?}");
    assert!(read.get() < total / 20, "read {} of {total}", read.get());
}

#[test]
fn a_tail_spanning_several_chunks_matches_a_full_read() {
    let bytes = transcript(900);
    let all = tail_entries(&mut Cursor::new(bytes.clone()), usize::MAX, 1000).unwrap();
    let (mut reader, _) = counting(bytes);

    let tail = tail_entries(&mut reader, 700, 1000).unwrap();

    assert_eq!(all.len(), 900);
    let expected: Vec<_> = all[200..].iter().map(|e| e.content.clone()).collect();
    let got: Vec<_> = tail.iter().map(|e| e.content.clone()).collect();
    assert_eq!(got, expected);
}

#[test]
fn a_file_shorter_than_the_tail_returns_everything() {
    let bytes = transcript(10);

    let entries = tail_entries(&mut Cursor::new(bytes), 50, 64).unwrap();

    assert_eq!(entries.len(), 10);
    assert!(entries[0].content.starts_with("entry 0 "));
}

#[test]
fn an_empty_file_and_a_zero_tail_return_nothing() {
    assert!(
        tail_entries(&mut Cursor::new(Vec::new()), 5, 64)
            .unwrap()
            .is_empty()
    );
    assert!(
        tail_entries(&mut Cursor::new(transcript(3)), 0, 64)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn the_viewer_keeps_only_assistant_and_human_entries() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("proj");
    std::fs::create_dir_all(&project).unwrap();
    let lines = [
        line("user", "typed by the user"),
        line("human", "legacy human entry"),
        line("assistant", "answer"),
    ];
    std::fs::write(project.join("abc.jsonl"), lines.join("\n")).unwrap();

    let entries = viewer_transcript_core(dir.path(), "abc").unwrap();

    let roles: Vec<_> = entries.iter().map(|e| e.role.as_str()).collect();
    assert_eq!(roles, ["human", "assistant"]);
}
