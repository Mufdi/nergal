use super::*;

fn shared(cols: u16, rows: u16) -> Mutex<TerminalSession> {
    Mutex::new(TerminalSession::new(cols, rows, Box::new(std::io::sink())))
}

fn feed(session: &Mutex<TerminalSession>, text: &str) {
    session.lock().unwrap().advance_bytes(text.as_bytes());
}

fn lines(n: usize) -> String {
    (1..=n).map(|i| format!("line{i}\r\n")).collect()
}

fn texts(lines: &LogicalLines) -> Vec<String> {
    lines.texts()
}

#[test]
fn the_chunked_copy_matches_the_single_lock_copy() {
    let session = shared(20, 5);
    feed(&session, &lines(60));
    let whole = session.lock().unwrap().collect_logical_lines();
    let chunked = collect_logical_lines_chunked(&session, 7, &mut |_| {}).unwrap();

    assert_eq!(texts(&chunked), texts(&whole));
    assert_eq!(chunked.epoch, whole.epoch);
}

#[test]
fn a_wrapped_chain_across_a_chunk_boundary_stays_one_logical_line() {
    let session = shared(10, 5);
    feed(&session, "aaaaaaaaaabbbbbbbbbbcccccccccc\r\nnext\r\n");
    let chunked = collect_logical_lines_chunked(&session, 1, &mut |_| {}).unwrap();

    let found = texts(&chunked);
    assert!(
        found.contains(&"aaaaaaaaaabbbbbbbbbbcccccccccc".to_string()),
        "{found:?}"
    );
    assert!(found.contains(&"next".to_string()));
}

#[test]
fn a_column_change_between_chunks_restarts_with_the_new_epoch() {
    let session = shared(20, 5);
    feed(&session, &lines(40));
    let mut resized = false;
    let chunked = collect_logical_lines_chunked(&session, 5, &mut |_| {
        if !resized {
            resized = true;
            session
                .lock()
                .unwrap()
                .resize_with_pixels(30, 5, None, None);
        }
    })
    .unwrap();

    assert_eq!(chunked.epoch, 1);
    assert!(texts(&chunked).contains(&"line40".to_string()));
}

#[test]
fn rows_evicted_between_chunks_are_skipped_without_a_panic() {
    let session = Mutex::new(TerminalSession::with_config(
        20,
        5,
        Box::new(std::io::sink()),
        crate::terminal::config::NergalTerminalConfig::new().with_scrollback(20),
    ));
    feed(&session, &lines(25));
    let mut flooded = false;
    let chunked = collect_logical_lines_chunked(&session, 4, &mut |_| {
        if !flooded {
            flooded = true;
            session.lock().unwrap().advance_bytes(lines(200).as_bytes());
        }
    })
    .unwrap();

    assert!(!texts(&chunked).is_empty());
}

#[test]
fn constant_column_changes_fall_back_to_one_full_lock_copy() {
    let session = shared(20, 5);
    feed(&session, &lines(40));
    let mut cols = 20;
    let chunked = collect_logical_lines_chunked(&session, 5, &mut |_| {
        cols += 1;
        session
            .lock()
            .unwrap()
            .resize_with_pixels(cols, 5, None, None);
    })
    .unwrap();

    assert_eq!(chunked.epoch, session.lock().unwrap().reflow_epoch);
}
