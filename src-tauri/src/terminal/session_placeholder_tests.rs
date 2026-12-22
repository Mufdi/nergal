use super::TerminalSession;
use crate::terminal::config::NergalTerminalConfig;
use crate::terminal::image_fetch::{image_payload, parse_hash_hex};
use crate::terminal::kitty_gate::{GateLimits, KittyGate};
use crate::terminal::program_status::ProgramStatusScanner;
use crate::terminal::types::ImageRun;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use termwiz::escape::parser::Parser;
use wezterm_term::{Terminal, TerminalSize};

const RGBA_2X2_B64: &str = "/wAA/wD/AP8AAP///////w==";
const PROBE_KEYS: &str = "i=31,s=1,v=1,a=q,t=d,f=24";
const OK_31: &[u8] = b"\x1b_Gi=31;OK\x1b\\";
const DA1: &[u8] = b"\x1b[?65;4;6;18;22c";

// Indexes 0 to 23 of kitty's row/column diacritic table.
const DIACRITICS: [char; 24] = [
    '\u{305}', '\u{30D}', '\u{30E}', '\u{310}', '\u{312}', '\u{33D}', '\u{33E}', '\u{33F}',
    '\u{346}', '\u{34A}', '\u{34B}', '\u{34C}', '\u{350}', '\u{351}', '\u{352}', '\u{357}',
    '\u{35B}', '\u{363}', '\u{364}', '\u{365}', '\u{366}', '\u{367}', '\u{368}', '\u{369}',
];

#[derive(Clone, Default)]
struct CapturedWriter(Arc<Mutex<Vec<u8>>>);

impl CapturedWriter {
    fn bytes(&self) -> Vec<u8> {
        self.0.lock().unwrap().clone()
    }

    // wezterm writes from a background thread, so its bytes arrive late.
    fn wait_for(&self, len: usize) -> Vec<u8> {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let bytes = self.bytes();
            if bytes.len() >= len || Instant::now() >= deadline {
                return bytes;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn after_quiet_period(&self) -> Vec<u8> {
        std::thread::sleep(Duration::from_millis(200));
        self.bytes()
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

// Production hands the same write queue to wezterm and to `set_status_reply`.
fn session_with_replies() -> (TerminalSession, CapturedWriter) {
    let writer = CapturedWriter::default();
    let mut s =
        TerminalSession::new_with_pixels(80, 24, Some(800), Some(480), Box::new(writer.clone()));
    s.set_status_reply(Box::new(writer.clone()));
    (s, writer)
}

fn session() -> TerminalSession {
    TerminalSession::new_with_pixels(80, 24, Some(800), Some(480), Box::new(std::io::sink()))
}

fn apc(keys: &str, payload: &str) -> Vec<u8> {
    if payload.is_empty() {
        format!("\x1b_G{keys}\x1b\\").into_bytes()
    } else {
        format!("\x1b_G{keys};{payload}\x1b\\").into_bytes()
    }
}

fn b64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

fn zeros_b64(len: usize) -> String {
    b64(&vec![0u8; len])
}

fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

fn distinct_pixel_b64(n: u32) -> String {
    b64(&n.to_le_bytes())
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(width, height)
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

fn feed_in_reads(s: &mut TerminalSession, bytes: &[u8], size: usize) {
    for read in bytes.chunks(size) {
        s.advance_bytes(read);
    }
}

fn runs(s: &mut TerminalSession) -> Vec<Vec<ImageRun>> {
    s.grid_snapshot().images
}

fn total_runs(s: &mut TerminalSession) -> usize {
    runs(s).iter().map(Vec::len).sum()
}

fn row_text(s: &mut TerminalSession, row: usize) -> String {
    s.grid_snapshot().rows[row]
        .iter()
        .map(|c| c.ch.as_str())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

type Shape = (usize, usize, f32, f32, f32, f32, [u16; 4], i32);

fn shape(run: &ImageRun) -> Shape {
    (
        run.col,
        run.span,
        run.u0,
        run.v0,
        run.u1,
        run.v1,
        [run.pad_left, run.pad_top, run.pad_right, run.pad_bottom],
        run.z,
    )
}

fn shapes(runs: &[ImageRun]) -> Vec<Shape> {
    runs.iter().map(shape).collect()
}

fn assert_blank_cells(s: &mut TerminalSession, row: usize, columns: usize) {
    let grid = s.grid_snapshot();
    assert!(
        grid.rows[row].len() >= columns,
        "row {row} is shorter than {columns} columns"
    );
    for (col, cell) in grid.rows[row].iter().take(columns).enumerate() {
        assert_eq!(cell.ch, " ", "row {row} column {col}");
    }
}

fn cell(row: usize, col: usize) -> String {
    format!("\u{10EEEE}{}{}", DIACRITICS[row], DIACRITICS[col])
}

fn placeholder_row(color: &str, row: usize, columns: usize) -> String {
    let cells: String = (0..columns).map(|col| cell(row, col)).collect();
    format!("\x1b[{color}m{cells}\x1b[39m")
}

// Claude Code's layout: a palette color per row, both diacritics per cell, then the default
// foreground again.
fn claude_2x2_rows(origin: &str) -> Vec<u8> {
    format!(
        "{origin}{}\r\n{}",
        placeholder_row("38;5;42", 0, 2),
        placeholder_row("38;5;42", 1, 2)
    )
    .into_bytes()
}

fn expected_2x2() -> (Vec<Shape>, Vec<Shape>) {
    (
        vec![(0, 2, 0.0, 0.0, 1.0, 0.5, [0, 0, 0, 0], 0)],
        vec![(0, 2, 0.0, 0.5, 1.0, 1.0, [0, 0, 0, 0], 0)],
    )
}

// The head carries the first 4096 base64 characters, like Claude Code; later chunks carry `q=2`.
fn claude_transmit(head_keys: &str, encoded: &str) -> Vec<Vec<u8>> {
    let parts: Vec<&str> = encoded
        .as_bytes()
        .chunks(4096)
        .map(|piece| std::str::from_utf8(piece).unwrap())
        .collect();
    if parts.len() == 1 {
        return vec![apc(head_keys, parts[0])];
    }
    let last = parts.len() - 1;
    parts
        .iter()
        .enumerate()
        .map(|(n, part)| match n {
            0 => apc(&format!("{head_keys},m=1"), part),
            n if n == last => apc("m=0,q=2", part),
            _ => apc("m=1,q=2", part),
        })
        .collect()
}

fn store_claude_image(s: &mut TerminalSession, pixels: &[u8]) {
    for bytes in claude_transmit("a=T,U=1,q=2,f=32,s=20,v=40,i=42,c=2,r=2", &b64(pixels)) {
        s.advance_bytes(&bytes);
    }
}

fn place_2x2(keys: &str) -> Vec<u8> {
    apc(&format!("a=T,f=32,s=2,v=2,{keys}"), RGBA_2X2_B64)
}

fn place_pixel_at_cursor(id: u32, footprint: &str) -> Vec<u8> {
    apc(
        &format!("a=T,f=32,s=1,v=1,i={id},{footprint},C=1"),
        &distinct_pixel_b64(id),
    )
}

fn probe_with_da1() -> Vec<u8> {
    let mut bytes = apc(PROBE_KEYS, "AAAA");
    bytes.extend_from_slice(b"\x1b[c");
    bytes
}

fn probe_then_da1_reply() -> Vec<u8> {
    [OK_31, DA1].concat()
}

#[test]
fn kitty_query_when_enabled() {
    let (mut s, writer) = session_with_replies();

    s.advance_bytes(&apc(PROBE_KEYS, "AAAA"));

    assert_eq!(writer.wait_for(OK_31.len()), OK_31);
}

#[test]
fn claude_codes_probe_and_da1_in_one_read_are_answered_in_that_order() {
    let (mut s, writer) = session_with_replies();

    s.advance_bytes(&probe_with_da1());

    let expected = probe_then_da1_reply();
    assert_eq!(writer.wait_for(expected.len()), expected);
}

#[test]
fn a_probe_split_across_two_reads_at_any_byte_is_answered_once() {
    let probe = apc(PROBE_KEYS, "AAAA");

    for split in 1..probe.len() {
        let (mut s, writer) = session_with_replies();

        s.advance_bytes(&probe[..split]);
        s.advance_bytes(&[&probe[split..], b"\x1b[c"].concat());

        let expected = probe_then_da1_reply();
        assert_eq!(
            writer.wait_for(expected.len()),
            expected,
            "split at byte {split}"
        );
    }
}

#[test]
fn file_probes_write_nothing_and_leave_the_file_untouched() {
    let (mut s, writer) = session_with_replies();
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(b"not an image").unwrap();
    let path = b64(file.path().to_str().unwrap().as_bytes());
    let before = std::fs::read(file.path()).unwrap();

    for medium in ["f", "t", "s"] {
        s.advance_bytes(&apc(&format!("i=31,s=1,v=1,a=q,t={medium},f=32"), &path));
    }
    s.advance_bytes(b"\x1b[c");

    assert_eq!(writer.wait_for(DA1.len()), DA1);
    assert!(file.path().exists(), "the file must still exist");
    assert_eq!(std::fs::read(file.path()).unwrap(), before);
}

#[test]
fn claude_codes_chunked_virtual_transmission_in_7_byte_reads_draws_nothing_and_keeps_the_cursor() {
    let mut s = session();
    let pixels = pattern(3200);
    let sequences = claude_transmit("a=T,U=1,q=2,f=32,s=20,v=40,i=42,c=2,r=2", &b64(&pixels));
    assert_eq!(sequences.len(), 2, "the case needs a continuation chunk");

    feed_in_reads(&mut s, &sequences.concat(), 7);

    let cursor = s.terminal().cursor_pos();
    assert_eq!((cursor.x, cursor.y), (0, 0));
    assert_eq!(total_runs(&mut s), 0);
    let image = s.virtual_images().get(42).expect("image 42 must be held");
    assert_eq!(
        (image.width, image.height, image.columns, image.rows),
        (20, 40, 2, 2)
    );
}

#[test]
fn a_2x2_placeholder_draws_two_runs_and_sends_blank_cell_text() {
    let mut s = session();
    store_claude_image(&mut s, &pattern(3200));

    s.advance_bytes(&claude_2x2_rows("\x1b[H"));

    let images = runs(&mut s);
    let (row0, row1) = expected_2x2();
    assert_eq!(shapes(&images[0]), row0);
    assert_eq!(shapes(&images[1]), row1);
    assert_blank_cells(&mut s, 0, 2);
    assert_blank_cells(&mut s, 1, 2);
}

#[test]
fn placeholder_cells_carry_no_decorations_and_still_resolve_to_their_tile() {
    let mut s = session();
    store_claude_image(&mut s, &pattern(3200));

    s.advance_bytes(
        format!(
            "\x1b[H\x1b[38;5;42;58;5;7;9;4:3m{}{}\x1b[0m",
            cell(0, 0),
            cell(0, 1)
        )
        .as_bytes(),
    );

    let snapshot = s.grid_snapshot();
    let decorations: Vec<_> = snapshot.rows[0][..2]
        .iter()
        .map(|c| (c.underline_color, c.strike, c.underline_style, c.underline))
        .collect();
    assert_eq!(decorations, [(None, false, None, false); 2]);
    assert_eq!(snapshot.images[0].len(), 1);
}

#[test]
fn deleting_the_image_removes_the_runs_and_keeps_the_cell_text_blank() {
    let mut s = session();
    store_claude_image(&mut s, &pattern(3200));
    s.advance_bytes(&claude_2x2_rows("\x1b[H"));
    assert_eq!(
        total_runs(&mut s),
        2,
        "the rows must draw before the delete"
    );

    s.advance_bytes(&apc("a=d,d=I,i=42,q=2", ""));

    assert_eq!(total_runs(&mut s), 0);
    assert_eq!(s.virtual_images().len(), 0);
    assert_blank_cells(&mut s, 0, 2);
    assert_blank_cells(&mut s, 1, 2);
}

#[test]
fn the_image_payload_of_a_virtual_rgba_image_is_kind_0_and_errors_after_the_delete() {
    let mut s = session();
    let pixels = pattern(3200);
    store_claude_image(&mut s, &pixels);
    s.advance_bytes(&claude_2x2_rows("\x1b[H"));
    let hash = parse_hash_hex(&runs(&mut s)[0][0].hash).unwrap();

    let payload = image_payload(&s, &hash).unwrap();
    s.advance_bytes(&apc("a=d,d=I,i=42,q=2", ""));

    assert_eq!(payload[0], 0);
    assert_eq!(u32::from_le_bytes(payload[1..5].try_into().unwrap()), 20);
    assert_eq!(u32::from_le_bytes(payload[5..9].try_into().unwrap()), 40);
    assert_eq!(&payload[9..], pixels.as_slice());
    assert!(image_payload(&s, &hash).is_err());
}

#[test]
fn yazi_style_output_draws_one_span_3_run_per_row_and_none_after_the_delete_of_all() {
    let mut s = session();
    s.advance_bytes(&apc(
        "q=2,a=T,C=1,U=1,f=32,s=30,v=40,i=658188,m=0",
        &zeros_b64(30 * 40 * 4),
    ));
    for row in 0..2 {
        s.advance_bytes(
            format!(
                "\x1b[{};1H{}",
                row + 1,
                placeholder_row("38;2;10;11;12", row, 3)
            )
            .as_bytes(),
        );
    }

    let drawn = runs(&mut s);
    assert_eq!(
        shapes(&drawn[0]),
        vec![(0, 3, 0.0, 0.0, 1.0, 0.5, [0, 0, 0, 0], 0)]
    );
    assert_eq!(
        shapes(&drawn[1]),
        vec![(0, 3, 0.0, 0.5, 1.0, 1.0, [0, 0, 0, 0], 0)]
    );
    s.advance_bytes(&apc("q=2,a=d,d=A", ""));
    assert_eq!(total_runs(&mut s), 0);
}

#[test]
fn a_placeholder_whose_diacritics_arrive_in_the_next_read_resolves_through_its_left_neighbor() {
    let mut s = session();
    store_claude_image(&mut s, &pattern(3200));

    s.advance_bytes(format!("\x1b[H\x1b[38;5;42m{}\u{10EEEE}", cell(0, 0)).as_bytes());
    s.advance_bytes(format!("{}{}\x1b[39m", DIACRITICS[0], DIACRITICS[1]).as_bytes());

    let images = runs(&mut s);
    assert_eq!(
        shapes(&images[0]),
        vec![(0, 2, 0.0, 0.0, 1.0, 0.5, [0, 0, 0, 0], 0)]
    );
}

#[test]
fn placeholder_rows_scrolled_into_history_keep_their_runs() {
    let mut s = session();
    store_claude_image(&mut s, &pattern(3200));
    s.advance_bytes(&claude_2x2_rows("\x1b[H"));
    let drawn = runs(&mut s);

    for line in 0..30 {
        s.advance_bytes(format!("\r\nline {line}").as_bytes());
    }
    s.set_scroll_offset(s.max_scroll_offset());

    let scrolled = runs(&mut s);
    assert!(s.scroll_offset() > 0, "the view must be in the history");
    assert_eq!(scrolled[0], drawn[0]);
    assert_eq!(scrolled[1], drawn[1]);
}

#[test]
fn nine_virtual_images_at_one_cursor_are_all_kept_without_a_notice() {
    let mut s = session();

    for id in 1..=9 {
        s.advance_bytes(&apc(
            &format!("a=T,U=1,q=2,C=1,f=32,s=1,v=1,i={id},c=2,r=2"),
            &distinct_pixel_b64(id),
        ));
    }

    assert_eq!(s.virtual_images().len(), 9);
    assert!(!s.take_kitty_capped_notice());
    assert_eq!(total_runs(&mut s), 0);
}

#[test]
fn a_png_virtual_image_draws_the_same_runs_as_rgba_and_serves_the_png_bytes() {
    let mut s = session();
    let file = png(20, 40);
    let encoded = b64(&file);
    let half = encoded.len().div_ceil(2).next_multiple_of(4);
    let (head, rest) = encoded.split_at(half);
    s.advance_bytes(&apc("a=T,U=1,q=2,f=100,i=42,c=2,r=2,m=1", head));
    s.advance_bytes(&apc("m=0,q=2", rest));

    s.advance_bytes(&claude_2x2_rows("\x1b[H"));

    let images = runs(&mut s);
    let (row0, row1) = expected_2x2();
    assert_eq!(shapes(&images[0]), row0);
    assert_eq!(shapes(&images[1]), row1);
    let hash = parse_hash_hex(&images[0][0].hash).unwrap();
    let payload = image_payload(&s, &hash).unwrap();
    assert_eq!(payload[0], 1);
    assert_eq!(u32::from_le_bytes(payload[1..5].try_into().unwrap()), 20);
    assert_eq!(u32::from_le_bytes(payload[5..9].try_into().unwrap()), 40);
    assert_eq!(&payload[9..], file.as_slice());
}

#[test]
fn a_direct_png_placement_places_nothing() {
    let mut s = session();

    s.advance_bytes(&apc("a=T,f=100,c=1,r=1", &b64(&png(2, 2))));
    s.advance_bytes(b"ok");

    assert_eq!(total_runs(&mut s), 0);
    assert_eq!(s.virtual_images().len(), 0);
    assert_eq!(row_text(&mut s, 0), "ok");
}

#[test]
fn a_chafa_style_direct_transmission_still_draws_one_z0_run_at_the_cursor() {
    let mut s = session();

    s.advance_bytes(&place_2x2("i=1,c=1,r=1"));

    let images = runs(&mut s);
    assert_eq!(
        (images[0][0].col, images[0][0].span, images[0][0].z),
        (0, 1, 0)
    );
    assert_eq!(images.iter().map(Vec::len).sum::<usize>(), 1);
}

#[test]
fn the_yazi_preview_loop_under_a_small_budget_draws_every_round_and_never_pauses() {
    let mut s = session();
    s.set_kitty_limits(GateLimits {
        max_virtual_bytes: 1 << 20,
        max_virtual_images: 4,
        ..GateLimits::default()
    });
    let pixels = zeros_b64(100 * 100 * 4);
    let rows: Vec<u8> = (0..5)
        .flat_map(|row| {
            format!("\x1b[{};1H{}", row + 1, placeholder_row("38;5;7", row, 10)).into_bytes()
        })
        .collect();

    for round in 0..500 {
        s.advance_bytes(&apc("a=T,U=1,q=2,C=1,f=32,s=100,v=100,i=7", &pixels));
        s.advance_bytes(&rows);

        assert_eq!(total_runs(&mut s), 5, "round {round}");
        assert!(s.virtual_images().len() <= 1, "round {round}");
        s.advance_bytes(&apc("q=2,a=d,d=A", ""));
        assert_eq!(s.virtual_images().len(), 0, "round {round}");
    }

    assert!(!s.take_kitty_capped_notice());
}

#[test]
fn five_thousand_deletes_of_all_in_a_fresh_session_set_no_notice_and_keep_direct_images_working() {
    let mut s = session();
    let delete = apc("q=2,a=d,d=A", "");

    for _ in 0..5000 {
        s.advance_bytes(&delete);
    }
    s.advance_bytes(&place_2x2("i=1,c=1,r=1"));

    assert!(!s.take_kitty_capped_notice());
    assert_eq!(total_runs(&mut s), 1);
}

#[test]
fn a_session_past_its_emulator_cap_still_answers_the_probe_and_draws_a_virtual_image() {
    let (mut s, writer) = session_with_replies();
    s.set_kitty_limits(GateLimits {
        max_bytes: 4096,
        ..GateLimits::default()
    });
    s.advance_bytes(&place_pixel_at_cursor(1, "c=1,r=1"));
    s.advance_bytes(&place_pixel_at_cursor(2, "c=1,r=1"));
    assert!(
        s.take_kitty_capped_notice(),
        "the cap must be reached first"
    );

    s.advance_bytes(&probe_with_da1());
    store_claude_image(&mut s, &pattern(3200));
    s.advance_bytes(&claude_2x2_rows("\x1b[11;1H"));

    let expected = probe_then_da1_reply();
    assert_eq!(writer.wait_for(expected.len()), expected);
    let images = runs(&mut s);
    assert_eq!(images[10].len(), 1);
    assert_eq!(images[11].len(), 1);
}

#[test]
fn a_cap_reached_mid_transfer_keeps_the_virtual_image() {
    let mut s = session();
    for id in 1..=8 {
        s.advance_bytes(&place_pixel_at_cursor(id, "c=2,r=2"));
    }
    let sequences = claude_transmit(
        "a=T,U=1,q=2,f=32,s=20,v=40,i=42,c=2,r=2",
        &b64(&pattern(3200)),
    );
    assert_eq!(sequences.len(), 2);

    s.advance_bytes(&[place_pixel_at_cursor(9, "c=2,r=2"), sequences[0].clone()].concat());
    s.advance_bytes(&sequences[1]);

    assert!(s.take_kitty_capped_notice());
    assert!(s.virtual_images().get(42).is_some());
}

#[test]
fn with_query_answers_off_the_probe_writes_nothing_and_a_direct_image_still_draws() {
    let (mut s, writer) = session_with_replies();
    s.set_kitty_query_answers(false);

    s.advance_bytes(&probe_with_da1());
    s.advance_bytes(&place_2x2("i=1,c=1,r=1"));

    assert_eq!(writer.wait_for(DA1.len()), DA1);
    assert_eq!(writer.after_quiet_period(), DA1);
    assert_eq!(total_runs(&mut s), 1);
}

#[test]
fn after_tmux_control_mode_starts_a_probe_gets_no_kitty_reply() {
    let (mut s, writer) = session_with_replies();
    s.advance_bytes(b"\x1bP1000p");

    s.advance_bytes(b"%garbage line\n%output %1 \\033\n%begin\n");
    s.advance_bytes(&apc(&format!("{PROBE_KEYS},q=2"), "AAAA"));

    let written = writer.after_quiet_period();
    assert!(!written.windows(3).any(|w| w == b"\x1b_G"), "{written:?}");
}

fn full_screen_placeholders() -> Vec<u8> {
    let mut bytes = Vec::new();
    for row in 0..24 {
        bytes.extend_from_slice(
            format!(
                "\x1b[{};1H\x1b[38;5;42m{}{}\x1b[39m",
                row + 1,
                cell(row, 0),
                "\u{10EEEE}".repeat(79)
            )
            .as_bytes(),
        );
    }
    bytes
}

#[test]
#[ignore = "timing bound for the release profile: cargo test --release -- --ignored"]
fn a_hundred_snapshots_of_a_screen_full_of_placeholders_stay_under_two_seconds() {
    let mut s = session();
    s.advance_bytes(&apc(
        "a=T,U=1,q=2,C=1,f=32,s=80,v=48,i=42,c=80,r=24",
        &zeros_b64(80 * 48 * 4),
    ));
    s.advance_bytes(&full_screen_placeholders());
    assert_eq!(total_runs(&mut s), 24, "every row must draw one run");

    let start = Instant::now();
    for _ in 0..100 {
        let snapshot = s.grid_snapshot();
        assert_eq!(snapshot.images.iter().map(Vec::len).sum::<usize>(), 24);
    }
    let elapsed = start.elapsed();

    eprintln!("100 placeholder snapshots: {elapsed:?}");
    assert!(elapsed < Duration::from_secs(2), "took {elapsed:?}");
}

fn mixed_output(total: usize) -> Vec<u8> {
    let mut block = Vec::new();
    for line in 0..1500 {
        block.extend_from_slice(
            format!(
                "\x1b[{};{}H\x1b[38;5;{}mline {line} of mixed output to scroll and color\x1b[0m\r\n",
                line % 24 + 1,
                line % 40 + 1,
                line % 256
            )
            .as_bytes(),
        );
        if line % 50 == 0 {
            block.extend_from_slice(format!("\x1b]0;title {line}\x07").as_bytes());
            block.extend_from_slice(b"\x1b_Xnot kitty\x1b\\");
        }
    }
    block.repeat(total / block.len() + 1)
}

fn fastest_of_two(mut run: impl FnMut() -> Duration) -> Duration {
    run().min(run())
}

#[test]
#[ignore = "throughput record for the release profile: cargo test --release -- --ignored --nocapture"]
fn advance_bytes_over_64_mib_costs_at_most_a_quarter_more_with_the_key_reader_and_a_tenth_more_with_the_guard()
 {
    let data = mixed_output(64 * 1024 * 1024);

    let with_reader = fastest_of_two(|| {
        let mut s = session();
        s.bypass_apc_guard(true);
        let start = Instant::now();
        for read in data.chunks(16 * 1024) {
            s.advance_bytes(read);
        }
        start.elapsed()
    });
    let with_guard = fastest_of_two(|| {
        let mut s = session();
        let start = Instant::now();
        for read in data.chunks(16 * 1024) {
            s.advance_bytes(read);
        }
        start.elapsed()
    });
    // The baseline is the pre-change `advance_bytes`: sync tracking, OSC 7501 scan, parser, gate
    // and emulator, everything except the key reader and its keyed admission.
    let without_reader = fastest_of_two(|| {
        let mut terminal = Terminal::new(
            TerminalSize {
                rows: 24,
                cols: 80,
                pixel_width: 800,
                pixel_height: 480,
                dpi: 0,
            },
            Arc::new(NergalTerminalConfig::new()),
            "nergal",
            "test",
            Box::new(std::io::sink()),
        );
        let mut parser = Parser::new();
        let mut gate = KittyGate::default();
        let mut scanner = ProgramStatusScanner::default();
        let mut sync_tracker = session();
        let start = Instant::now();
        for read in data.chunks(16 * 1024) {
            sync_tracker.track_sync_mode(read);
            scanner.feed(read);
            let actions = gate.admit(parser.parse_as_vec(read), 80, 24);
            terminal.perform_actions(actions);
        }
        start.elapsed()
    });

    eprintln!(
        "64 MiB mixed output: {with_guard:?} with the key reader and the guard, {with_reader:?} with the key reader only, {without_reader:?} without"
    );
    assert!(
        with_guard.as_secs_f64() <= with_reader.as_secs_f64() * 1.10,
        "{with_guard:?} with the guard against {with_reader:?} with the key reader only"
    );
    assert!(
        with_reader.as_secs_f64() <= without_reader.as_secs_f64() * 1.25,
        "{with_reader:?} with the key reader against {without_reader:?} without"
    );
}
