use super::*;

fn shared(cols: u16, rows: u16) -> Mutex<TerminalSession> {
    Mutex::new(TerminalSession::new(cols, rows, Box::new(std::io::sink())))
}

#[test]
fn entering_the_alt_screen_between_chunks_restarts_and_reports_the_alt_screen() {
    let session = shared(20, 5);
    let history: String = (1..=40).map(|i| format!("line{i}\r\n")).collect();
    session.lock().unwrap().advance_bytes(history.as_bytes());
    let mut entered = false;
    let chunked = collect_logical_lines_chunked(&session, 5, &mut |_| {
        if !entered {
            entered = true;
            session
                .lock()
                .unwrap()
                .advance_bytes(b"\x1b[?1049hmenu: save");
        }
    })
    .unwrap();

    assert!(chunked.alt_screen);
    let texts = chunked.texts();
    assert!(texts.contains(&"menu: save".to_string()), "{texts:?}");
    assert!(
        !texts.contains(&"line1".to_string()),
        "primary history leaked into an alt-screen result: {texts:?}"
    );
}
