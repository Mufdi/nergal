use super::*;
use std::sync::Mutex;
use std::time::{Duration, Instant};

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

impl Captured {
    fn drain(&self) -> String {
        let deadline = Instant::now() + Duration::from_millis(500);
        loop {
            let bytes = std::mem::take(&mut *self.0.lock().unwrap());
            if !bytes.is_empty() || Instant::now() >= deadline {
                return String::from_utf8_lossy(&bytes).into_owned();
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

fn session(cols: u16, rows: u16) -> (TerminalSession, Captured) {
    let w = Captured::default();
    (TerminalSession::new(cols, rows, Box::new(w.clone())), w)
}

#[test]
fn terminal_version() {
    let (mut s, w) = session(20, 3);
    s.advance_bytes(b"\x1b[>q");
    let expected = format!("\x1bP>|nergal {}\x1b\\", env!("CARGO_PKG_VERSION"));
    assert_eq!(w.drain(), expected);
}

#[test]
fn mode_2026_query() {
    let (mut s, w) = session(20, 3);
    s.advance_bytes(b"\x1b[?2026$p");
    assert_eq!(w.drain(), "\x1b[?2026;2$y");
}

#[test]
fn fresh_session_reports_no_title() {
    let (mut s, _w) = session(20, 3);
    assert_eq!(s.grid_snapshot().title, None);
}

#[test]
fn output_without_a_title_sequence_reports_no_title() {
    let (mut s, _w) = session(20, 3);
    s.advance_bytes(b"hello\r\n");
    assert_eq!(s.grid_snapshot().title, None);
}

#[test]
fn a_title_set_by_the_program_is_reported_even_when_it_equals_the_default() {
    let (mut s, _w) = session(20, 3);
    s.advance_bytes(b"\x1b]2;wezterm\x07");
    assert_eq!(s.grid_snapshot().title.as_deref(), Some("wezterm"));
}

#[test]
fn window_title_report_stays_silent() {
    let (mut s, w) = session(80, 24);
    s.advance_bytes(b"\x1b[21t");
    s.advance_bytes(b"\x1b[c");
    let answer = w.drain();
    assert!(answer.starts_with("\x1b[?"), "{answer:?}");
    assert!(!answer.contains("\x1b]l"), "{answer:?}");
    assert!(!answer.contains("wezterm"), "{answer:?}");
}

#[test]
fn window_title_report_alone_writes_nothing() {
    let (mut s, w) = session(80, 24);
    s.advance_bytes(b"\x1b]2;secret title\x07\x1b[21t");
    assert_eq!(w.drain(), "");
}

#[test]
fn blinking_text_stays_static() {
    let (mut s, _w) = session(20, 3);
    s.advance_bytes(b"\x1b[5mx\x1b[0m y");
    let grid = s.grid_snapshot();
    let blink = serde_json::to_value(&grid.rows[0][0]).unwrap();
    assert_eq!(blink["ch"], "x");
    assert!(
        !blink
            .as_object()
            .unwrap()
            .keys()
            .any(|k| k.contains("blink")),
        "{blink}"
    );
    let plain = serde_json::to_value(&grid.rows[0][2]).unwrap();
    let mut keys_a: Vec<_> = blink.as_object().unwrap().keys().cloned().collect();
    let mut keys_b: Vec<_> = plain.as_object().unwrap().keys().cloned().collect();
    keys_a.sort();
    keys_b.sort();
    assert_eq!(keys_a, keys_b);
}

#[test]
fn scrollback_retains_ten_thousand_rows_beyond_the_screen() {
    let (mut s, _w) = session(80, 24);
    let mut out = Vec::new();
    for n in 0..10_050 {
        out.extend_from_slice(format!("line {n}\r\n").as_bytes());
    }
    s.advance_bytes(&out);
    assert_eq!(s.terminal.screen().scrollback_rows(), 10_024);
}

fn capabilities_rows() -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let spec = [
        "openspec/specs/terminal-capabilities/spec.md",
        "openspec/changes/terminal-capabilities-title-palette/specs/terminal-capabilities/spec.md",
    ]
    .iter()
    .map(|rel| root.join(rel))
    .find(|path| path.exists())
    .expect("the terminal-capabilities spec");
    let cells = regex::Regex::new(r"(?:[^|\\]|\\.)+").unwrap();
    std::fs::read_to_string(spec)
        .unwrap()
        .lines()
        .filter(|line| line.starts_with("| ") && !line.starts_with("|---"))
        .filter_map(|line| {
            let parts: Vec<String> = cells
                .find_iter(line)
                .map(|m| m.as_str().trim().to_string())
                .collect();
            (parts.len() >= 3 && parts[1] != "Status").then(|| (parts[1].clone(), parts[2].clone()))
        })
        .collect()
}

#[test]
fn every_row_has_a_valid_status() {
    let rows = capabilities_rows();

    assert!(rows.len() > 40, "{} rows parsed", rows.len());
    for (status, evidence) in rows {
        assert!(
            ["supported", "partial", "not supported"].contains(&status.as_str()),
            "{status:?} in a row citing {evidence:?}"
        );
    }
}

#[test]
fn every_cited_file_exists() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let path = regex::Regex::new(r"`((?:src-tauri|src)/[^`\s]+\.(?:rs|ts|tsx|css))`").unwrap();
    let mut cited = 0;

    for (_, evidence) in capabilities_rows() {
        for hit in path.captures_iter(&evidence) {
            cited += 1;
            assert!(
                root.join(&hit[1]).exists(),
                "{} is cited but missing",
                &hit[1]
            );
        }
    }

    assert!(cited > 30, "{cited} paths parsed");
}
