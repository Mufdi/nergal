use super::*;
use std::time::Instant;

const ROWS: usize = 10_000;
const COLS: u16 = 200;
const LOCK_BUDGET_MS: f64 = 10.0;

#[test]
#[ignore = "timing spike: run with `cargo test --release --lib search_spike -- --ignored --nocapture`"]
fn search_spike_lock_budget() {
    let session = Mutex::new(TerminalSession::new(COLS, 50, Box::new(std::io::sink())));
    let row = "abcdefghij".repeat(19);
    let text: String = (0..ROWS).map(|i| format!("{row}{i:04}\r\n")).collect();
    session.lock().unwrap().advance_bytes(text.as_bytes());

    let started = Instant::now();
    let lines = session.lock().unwrap().collect_logical_lines();
    let single_lock_ms = started.elapsed().as_secs_f64() * 1000.0;

    let started = Instant::now();
    let result = find_matches(&lines, "abcdefghij0042", false);
    let find_ms = started.elapsed().as_secs_f64() * 1000.0;

    let started = Instant::now();
    let mut mark = Instant::now();
    let mut longest_chunk_ms = 0.0_f64;
    let mut chunks = 0;
    let chunked = collect_logical_lines_chunked(&session, SEARCH_CHUNK_ROWS, &mut |_| {
        longest_chunk_ms = longest_chunk_ms.max(mark.elapsed().as_secs_f64() * 1000.0);
        chunks += 1;
        mark = Instant::now();
    })
    .unwrap();
    let chunked_ms = started.elapsed().as_secs_f64() * 1000.0;

    println!(
        "search spike: single-lock collect_logical_lines {single_lock_ms:.2} ms, find_matches {find_ms:.2} ms off the lock ({} matches), chunked total {chunked_ms:.2} ms over {} chunks, longest lock hold {longest_chunk_ms:.2} ms, budget {LOCK_BUDGET_MS} ms",
        result.matches.len(),
        chunks + 1,
    );
    assert_eq!(chunked.texts().len(), lines.texts().len());
    assert!(
        longest_chunk_ms <= LOCK_BUDGET_MS,
        "a chunk held the lock for {longest_chunk_ms:.2} ms"
    );
}
