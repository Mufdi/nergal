use super::TerminalSession;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use vtparse::{CsiParam, VTActor, VTParser};

const CAN: u8 = 0x18;
const DA1: &[u8] = b"\x1b[?65;4;6;18;22c";

#[derive(Clone, Default)]
struct CapturedWriter(Arc<Mutex<Vec<u8>>>);

impl CapturedWriter {
    fn wait_for(&self, len: usize) -> Vec<u8> {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let bytes = self.0.lock().unwrap().clone();
            if bytes.len() >= len || Instant::now() >= deadline {
                return bytes;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

impl Write for CapturedWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct PayloadLens(Vec<usize>);

impl VTActor for PayloadLens {
    fn print(&mut self, _b: char) {}
    fn execute_c0_or_c1(&mut self, _control: u8) {}
    fn dcs_hook(&mut self, _mode: u8, _params: &[i64], _intermediates: &[u8], _ignored: bool) {}
    fn dcs_put(&mut self, _byte: u8) {}
    fn dcs_unhook(&mut self) {}
    fn esc_dispatch(&mut self, _params: &[i64], _intermediates: &[u8], _ignored: bool, _byte: u8) {}
    fn csi_dispatch(&mut self, _params: &[CsiParam], _truncated: bool, _byte: u8) {}
    fn osc_dispatch(&mut self, _params: &[&[u8]]) {}
    fn apc_dispatch(&mut self, data: Vec<u8>) {
        self.0.push(data.len());
    }
}

fn dispatched_lens(bytes: &[u8]) -> Vec<usize> {
    let mut parser = VTParser::new();
    let mut actor = PayloadLens::default();
    parser.parse(bytes, &mut actor);
    actor.0
}

fn session() -> TerminalSession {
    TerminalSession::new_with_pixels(80, 24, Some(800), Some(480), Box::new(std::io::sink()))
}

// Production hands the same write queue to wezterm and to `set_status_reply`.
fn session_with_replies() -> (TerminalSession, CapturedWriter) {
    let writer = CapturedWriter::default();
    let mut s =
        TerminalSession::new_with_pixels(80, 24, Some(800), Some(480), Box::new(writer.clone()));
    s.set_status_reply(Box::new(writer.clone()));
    (s, writer)
}

fn apc(keys: &str, payload: &str) -> Vec<u8> {
    format!("\x1b_G{keys};{payload}\x1b\\").into_bytes()
}

fn row_text(s: &mut TerminalSession, row: usize) -> String {
    s.grid_snapshot().rows[row]
        .iter()
        .map(|c| c.ch.as_str())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

fn total_runs(s: &mut TerminalSession) -> usize {
    s.grid_snapshot().images.iter().map(Vec::len).sum()
}

fn noise_rgba(side: usize) -> Vec<u8> {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    (0..side * side * 4)
        .map(|_| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as u8
        })
        .collect()
}

// The gate refuses a direct PNG outside a virtual placement, so the open transfer needs raw pixels.
const CUT_HEADER: &str = "Ga=t,f=32,s=100,v=100,i=9,q=0,m=1;";
const CUT_QUERY_HEADER: &str = "Ga=q,i=9,q=0,m=1;";
// A multiple of 4 that the canonical-padding decoder accepts as one first chunk.
const KEPT_BASE64: usize = 40;

#[test]
fn an_oversized_apc_leaves_the_guard_cut_at_the_cap_and_the_text_after_it_renders() {
    const CAP: usize = 1024 * 1024;
    let mut s = session();
    s.set_apc_guard_cap(CAP);
    s.tap_guarded_bytes();

    s.advance_bytes(b"\x1b_X");
    for read in vec![b'A'; 2 * CAP].chunks(64 * 1024) {
        s.advance_bytes(read);
    }

    let out = s.take_guarded_bytes();
    let expected = [b"\x1b_X".to_vec(), vec![b'A'; CAP - 1], vec![CAN]].concat();
    assert!(
        out == expected,
        "guard output was {} bytes, expected {} (cap body plus one CAN)",
        out.len(),
        expected.len()
    );
    assert_eq!(dispatched_lens(&out), vec![CAP]);

    s.advance_bytes(b"\x1b\\hello");
    assert_eq!(row_text(&mut s, 0), "hello");
}

#[test]
fn the_kitty_record_still_pairs_with_its_action_after_an_oversized_non_kitty_apc() {
    let mut s = session();
    s.set_apc_guard_cap(4096);
    s.tap_guarded_bytes();
    let oversized = [b"\x1b_X".to_vec(), vec![b'A'; 10_000]].concat();
    let kitty = apc("a=T,U=1,q=2,f=32,s=1,v=1,i=42,c=1,r=1", "AAAAAA==");

    s.advance_bytes(&[oversized.as_slice(), kitty.as_slice()].concat());

    let out = s.take_guarded_bytes();
    assert!(
        out.len() < oversized.len(),
        "the oversized APC reached the parsers uncut ({} bytes)",
        out.len()
    );
    assert!(out.ends_with(&kitty));
    assert_eq!(s.virtual_images().len(), 1);
    assert_eq!(total_runs(&mut s), 0);
}

#[test]
fn a_1_mib_kitty_image_in_one_apc_passes_the_guard_unchanged_and_draws() {
    let mut s = session();
    s.tap_guarded_bytes();
    let encoded = STANDARD.encode(noise_rgba(512));
    assert!(encoded.len() > 1024 * 1024);
    let input = apc("a=T,f=32,s=512,v=512,i=7,c=2,r=2", &encoded);

    s.advance_bytes(&input);

    assert_eq!(s.take_guarded_bytes(), input);
    assert!(total_runs(&mut s) > 0);
}

#[test]
fn a_1_mib_kitty_image_chunked_at_4096_bytes_passes_the_guard_unchanged_and_draws() {
    let mut s = session();
    s.tap_guarded_bytes();
    let encoded = STANDARD.encode(noise_rgba(512));
    let parts: Vec<&str> = encoded
        .as_bytes()
        .chunks(4096)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect();
    let last = parts.len() - 1;
    let mut input = Vec::new();
    for (n, part) in parts.iter().enumerate() {
        input.extend(match n {
            0 => apc("a=T,f=32,s=512,v=512,i=7,c=2,r=2,m=1", part),
            n if n == last => apc("m=0", part),
            _ => apc("m=1", part),
        });
    }

    for read in input.chunks(10_000) {
        s.advance_bytes(read);
    }

    assert_eq!(s.take_guarded_bytes(), input);
    assert!(total_runs(&mut s) > 0);
}

fn cut_chunked_transmit() -> Vec<u8> {
    [
        b"\x1b_".to_vec(),
        CUT_HEADER.as_bytes().to_vec(),
        vec![b'A'; 100],
    ]
    .concat()
}

#[test]
fn a_cut_chunked_kitty_transfer_stays_open_until_the_next_action_drops_it_and_never_replies() {
    let (mut s, writer) = session_with_replies();
    s.set_apc_guard_cap(CUT_HEADER.len() + KEPT_BASE64);
    s.tap_guarded_bytes();

    s.advance_bytes(&cut_chunked_transmit());

    let expected = [
        b"\x1b_".to_vec(),
        CUT_HEADER.as_bytes().to_vec(),
        vec![b'A'; KEPT_BASE64],
        vec![CAN],
    ]
    .concat();
    assert!(
        s.take_guarded_bytes() == expected,
        "the guard did not cut at the header plus 40 base64 characters"
    );
    assert!(
        s.kitty_gate.has_open_transfer(),
        "the cut chunk left no open transfer in the gate"
    );

    s.advance_bytes(b"\x1b_Ga=d\x1b\\");
    s.advance_bytes(b"\x1b[c");
    s.advance_bytes(&apc("m=0", "AAAA"));

    assert_eq!(writer.wait_for(DA1.len()), DA1);
    assert!(!s.kitty_gate.has_open_transfer());
    assert_eq!(total_runs(&mut s), 0);
}

#[test]
fn a_cut_chunked_kitty_query_gets_no_reply() {
    let (mut s, writer) = session_with_replies();
    s.set_apc_guard_cap(CUT_QUERY_HEADER.len() + KEPT_BASE64);
    s.tap_guarded_bytes();
    let query = [
        b"\x1b_".to_vec(),
        CUT_QUERY_HEADER.as_bytes().to_vec(),
        vec![b'A'; 100],
    ]
    .concat();

    s.advance_bytes(&query);
    s.advance_bytes(b"\x1b[c");

    let out = s.take_guarded_bytes();
    assert!(
        out.contains(&CAN),
        "the guard never cut the query ({} bytes through)",
        out.len()
    );
    assert_eq!(writer.wait_for(DA1.len()), DA1);
}
