use super::TerminalSession;
use crate::terminal::kitty_gate::GateLimits;
use crate::terminal::types::ImageRun;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wezterm_term::Terminal;

const FIRST_GATE_ID: u32 = u32::MAX - 1;

#[derive(Clone, Default)]
struct CapturedWriter(Arc<Mutex<Vec<u8>>>);

impl CapturedWriter {
    // wezterm hands the writer to a background thread, so bytes arrive late.
    fn drain(&self) -> Vec<u8> {
        let deadline = Instant::now() + Duration::from_millis(500);
        loop {
            let bytes = self.0.lock().unwrap().clone();
            if !bytes.is_empty() || Instant::now() >= deadline {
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

fn session_with_writer() -> (TerminalSession, CapturedWriter) {
    let writer = CapturedWriter::default();
    let s =
        TerminalSession::new_with_pixels(80, 24, Some(800), Some(480), Box::new(writer.clone()));
    (s, writer)
}

fn with_limits(limits: GateLimits) -> (TerminalSession, CapturedWriter) {
    let (mut s, writer) = session_with_writer();
    s.set_kitty_limits(limits);
    (s, writer)
}

fn apc(keys: &str, payload: &str) -> Vec<u8> {
    if payload.is_empty() {
        format!("\x1b_G{keys}\x1b\\").into_bytes()
    } else {
        format!("\x1b_G{keys};{payload}\x1b\\").into_bytes()
    }
}

fn runs(s: &mut TerminalSession) -> Vec<Vec<ImageRun>> {
    s.grid_snapshot().images
}

fn hashes(s: &mut TerminalSession, row: usize) -> Vec<String> {
    runs(s)[row].iter().map(|run| run.hash.clone()).collect()
}

fn image_cells_on_screen(term: &Terminal) -> usize {
    let screen = term.screen();
    screen
        .lines_in_phys_range(0..screen.scrollback_rows())
        .iter()
        .map(|line| {
            line.visible_cells()
                .map(|cell| cell.attrs().images().map_or(0, |images| images.len()))
                .sum::<usize>()
        })
        .sum()
}

fn max_images_in_one_cell(term: &Terminal) -> usize {
    let screen = term.screen();
    screen
        .lines_in_phys_range(0..screen.scrollback_rows())
        .iter()
        .flat_map(|line| {
            line.visible_cells()
                .map(|cell| cell.attrs().images().map_or(0, |images| images.len()))
                .collect::<Vec<_>>()
        })
        .max()
        .unwrap_or(0)
}

// `?47h` keeps the other screen's content, unlike `?1049h`, so it can be inspected.
fn held_image_cells(s: &mut TerminalSession) -> usize {
    let active = image_cells_on_screen(s.terminal());
    s.advance_bytes(b"\x1b[?47h");
    let other = image_cells_on_screen(s.terminal());
    s.advance_bytes(b"\x1b[?47l");
    active + other
}

fn frame_b64(n: u32) -> String {
    STANDARD.encode(n.to_le_bytes().repeat(4))
}

fn frame(keys: &str, n: u32) -> Vec<u8> {
    apc(&format!("a=T,f=32,s=2,v=2,{keys}"), &frame_b64(n))
}

fn chafa_frame(n: u32) -> Vec<u8> {
    let mut bytes = frame("c=2,r=2", n);
    bytes.extend_from_slice(b"\r\n\x1b[2A");
    bytes
}

fn pixel_image(id: u32) -> Vec<u8> {
    apc(
        &format!("a=T,f=32,s=1,v=1,i={id},c=2,r=2,C=1"),
        &STANDARD.encode(id.to_le_bytes()),
    )
}

fn at(row: u32, col: u32, bytes: Vec<u8>) -> Vec<u8> {
    let mut out = format!("\x1b[{row};{col}H").into_bytes();
    out.extend(bytes);
    out
}

fn drawn_hash(image: &[u8]) -> String {
    let (mut s, _) = session_with_writer();
    s.advance_bytes(&at(1, 1, image.to_vec()));
    runs(&mut s)[0][0].hash.clone()
}

fn feed_per_read(s: &mut TerminalSession, frames: impl Iterator<Item = Vec<u8>>) {
    for bytes in frames {
        s.advance_bytes(&bytes);
    }
}

fn placement_cap(max_placements: u32) -> GateLimits {
    GateLimits {
        max_placements,
        ..GateLimits::default()
    }
}

// The device-attributes reply is queued after anything the gate forwarded, so
// seeing it as the only output proves no kitty reply was written before it.
fn assert_nothing_written(s: &mut TerminalSession, writer: &CapturedWriter) {
    s.advance_bytes(b"\x1b[c");
    let written = writer.drain();
    assert!(
        written.starts_with(b"\x1b[?"),
        "the device-attributes reply must be the only output: {written:?}"
    );
    assert!(!written.windows(3).any(|w| w == b"_G"));
}

#[test]
fn a_chafa_kitty_animation_plays_in_place() {
    let (mut s, writer) = session_with_writer();

    feed_per_read(&mut s, (1..=2000).map(chafa_frame));

    let last = drawn_hash(&frame("c=2,r=2,C=1", 2000));
    assert_eq!(hashes(&mut s, 0), std::slice::from_ref(&last));
    assert_eq!(hashes(&mut s, 1), [last]);
    assert!(!s.take_kitty_capped_notice(), "the animation tripped a cap");
    // One 2x2-cell frame is all the emulator may hold after 2000 frames.
    assert_eq!(held_image_cells(&mut s), 4);
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn a_chunked_chafa_frame_replaces_in_place() {
    let (mut s, writer) = with_limits(placement_cap(5));
    let chunked = |n: u32| {
        let payload = STANDARD.encode(vec![n as u8; 16 * 8 * 4]);
        let (head, tail) = payload.split_at(400);
        let mut bytes = apc("a=T,f=32,s=16,v=8,c=2,r=1,m=1", "");
        bytes.extend(apc("m=1", head));
        bytes.extend(apc("m=1", tail));
        bytes.extend(apc("m=0", ""));
        bytes.extend_from_slice(b"\r\n\x1b[1A");
        bytes
    };

    feed_per_read(&mut s, (1..=40).map(chunked));

    let last = {
        let (mut reference, _) = session_with_writer();
        let payload = STANDARD.encode(vec![40u8; 16 * 8 * 4]);
        reference.advance_bytes(&apc("a=T,f=32,s=16,v=8,c=2,r=1", &payload));
        runs(&mut reference)[0][0].hash.clone()
    };
    assert_eq!(hashes(&mut s, 0), [last]);
    assert!(!s.take_kitty_capped_notice(), "the animation tripped a cap");
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn a_frame_on_the_bottom_row_still_replaces_the_next_frame() {
    let (mut s, writer) = with_limits(placement_cap(5));
    s.advance_bytes(b"\x1b[24;1H");

    feed_per_read(&mut s, (1..=40).map(chafa_frame));

    assert_eq!(max_images_in_one_cell(s.terminal()), 1);
    assert!(!s.take_kitty_capped_notice(), "the animation tripped a cap");
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn replacing_in_place_refunds_the_byte_total() {
    let (mut s, writer) = with_limits(GateLimits {
        max_bytes: 3 * 4096,
        ..GateLimits::default()
    });
    let big = |n: u32| {
        at(
            1,
            1,
            apc(
                "a=T,f=32,s=32,v=32,c=4,r=2",
                &STANDARD.encode(vec![n as u8; 32 * 32 * 4]),
            ),
        )
    };

    feed_per_read(&mut s, (1..=10).map(big));

    let last = drawn_hash(&apc(
        "a=T,f=32,s=32,v=32,c=4,r=2",
        &STANDARD.encode(vec![10u8; 32 * 32 * 4]),
    ));
    assert_eq!(hashes(&mut s, 0), [last]);
    assert!(!s.take_kitty_capped_notice(), "the byte cap was hit");
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn a_failed_match_does_not_block_later_replacements() {
    let (mut s, writer) = session_with_writer();
    feed_per_read(&mut s, (1..=3).map(chafa_frame));

    s.advance_bytes(b"\x1b[1;1Hx\x1b[1;1H");
    feed_per_read(&mut s, (4..=2003).map(chafa_frame));

    assert!(max_images_in_one_cell(s.terminal()) <= 2);
    let last = drawn_hash(&frame("c=2,r=2,C=1", 2003));
    assert!(hashes(&mut s, 1).contains(&last), "the last frame is gone");
    assert!(!s.take_kitty_capped_notice(), "the animation tripped a cap");
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn a_delete_all_forgets_remembered_images_without_a_refund() {
    let (mut s, writer) = with_limits(placement_cap(3));
    let held = |n: u32| frame("c=2,r=2,C=1", n);

    s.advance_bytes(&at(1, 1, held(1)));
    s.advance_bytes(&apc("a=d,d=a", ""));
    s.advance_bytes(&at(1, 1, held(2)));
    s.advance_bytes(&at(1, 1, held(3)));
    s.advance_bytes(&at(5, 1, held(4)));
    s.advance_bytes(&at(9, 1, held(5)));

    assert_eq!(max_images_in_one_cell(s.terminal()), 1);
    assert_eq!(hashes(&mut s, 4), [drawn_hash(&held(4))]);
    assert!(runs(&mut s)[8].is_empty(), "the fifth image was drawn");
    assert!(s.take_kitty_capped_notice());
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn a_delete_of_a_gate_id_forgets_it_without_a_refund() {
    let (mut s, writer) = with_limits(placement_cap(3));
    let held = |n: u32| frame("c=2,r=2,C=1", n);

    s.advance_bytes(&at(1, 1, held(1)));
    s.advance_bytes(&apc(&format!("a=d,d=i,i={FIRST_GATE_ID}"), ""));
    s.advance_bytes(&at(1, 1, held(2)));
    s.advance_bytes(&at(1, 1, held(3)));
    s.advance_bytes(&at(5, 1, held(4)));
    s.advance_bytes(&at(9, 1, held(5)));

    assert_eq!(max_images_in_one_cell(s.terminal()), 1);
    assert_eq!(hashes(&mut s, 4), [drawn_hash(&held(4))]);
    assert!(runs(&mut s)[8].is_empty(), "the fifth image was drawn");
    assert!(s.take_kitty_capped_notice());
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn an_id_less_image_at_another_anchor_is_a_new_image() {
    let (mut s, writer) = session_with_writer();

    s.advance_bytes(&at(1, 1, frame("c=2,r=2,C=1", 1)));
    s.advance_bytes(&at(1, 5, frame("c=2,r=2,C=1", 2)));

    let cols: Vec<usize> = runs(&mut s)[0].iter().map(|run| run.col).collect();
    assert_eq!(cols, [0, 4]);
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn an_id_less_image_of_another_size_stacks() {
    let (mut s, writer) = session_with_writer();

    s.advance_bytes(&at(1, 1, frame("c=2,r=2,C=1", 1)));
    s.advance_bytes(&at(1, 1, frame("c=1,r=1,C=1", 2)));

    assert_eq!(max_images_in_one_cell(s.terminal()), 2);
    assert_eq!(runs(&mut s)[0].len(), 2);
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn overwritten_cells_stop_the_replacement() {
    let (mut s, writer) = with_limits(placement_cap(2));

    s.advance_bytes(&at(1, 1, frame("c=2,r=2,C=1", 1)));
    s.advance_bytes(b"\x1b[2;2Hx");
    s.advance_bytes(&at(1, 1, frame("c=2,r=2,C=1", 2)));
    s.advance_bytes(&at(9, 1, frame("c=2,r=2,C=1", 3)));

    assert_eq!(max_images_in_one_cell(s.terminal()), 2);
    assert!(runs(&mut s)[8].is_empty(), "the third placement was drawn");
    assert!(s.take_kitty_capped_notice());
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn another_screen_stops_the_replacement() {
    let (mut s, writer) = session_with_writer();
    let primary = frame("c=2,r=2,C=1", 1);
    let alternate = frame("c=2,r=2,C=1", 2);

    s.advance_bytes(&at(1, 1, primary.clone()));
    s.advance_bytes(b"\x1b[?1049h");
    s.advance_bytes(&at(1, 1, alternate.clone()));
    assert_eq!(hashes(&mut s, 0), [drawn_hash(&alternate)]);

    s.advance_bytes(b"\x1b[?1049l");
    assert_eq!(hashes(&mut s, 0), [drawn_hash(&primary)]);
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn a_placement_naming_a_remembered_id_ends_its_replacement() {
    let (mut s, writer) = with_limits(placement_cap(4));

    s.advance_bytes(&at(1, 1, frame("c=2,r=2,C=1", 1)));
    s.advance_bytes(b"\x1b[1;1H\x1b[L\x1b[1;1H");
    s.advance_bytes(&apc(&format!("a=p,i={FIRST_GATE_ID},c=2,r=2,C=1"), ""));
    s.advance_bytes(&at(1, 1, frame("c=2,r=2,C=1", 2)));
    s.advance_bytes(&at(9, 1, frame("c=2,r=2,C=1", 3)));
    s.advance_bytes(&at(13, 1, frame("c=2,r=2,C=1", 4)));

    assert!(runs(&mut s)[12].is_empty(), "the last image was drawn");
    assert!(s.take_kitty_capped_notice());
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn an_image_with_an_id_is_never_refunded() {
    let (mut s, writer) = with_limits(placement_cap(3));
    let named = |n: u32| at(1, 1, apc("a=T,f=32,s=2,v=2,i=7,c=2,r=2,C=1", &frame_b64(n)));

    feed_per_read(&mut s, (1..=5).map(named));

    let third = drawn_hash(&frame("c=2,r=2,C=1", 3));
    assert_eq!(hashes(&mut s, 0), [third]);
    assert!(s.take_kitty_capped_notice());
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn naming_the_first_gate_id_makes_the_gate_forget_that_image() {
    let (mut s, writer) = session_with_writer();
    let explicit = apc(
        &format!("a=T,f=32,s=2,v=2,i={FIRST_GATE_ID},c=2,r=2,C=1"),
        &frame_b64(2),
    );

    s.advance_bytes(&at(1, 1, frame("c=2,r=2,C=1", 1)));
    s.advance_bytes(&at(1, 1, explicit.clone()));
    s.advance_bytes(&at(1, 1, frame("c=2,r=2,C=1", 3)));

    let row = hashes(&mut s, 0);
    assert_eq!(row.len(), 2, "the explicit image must not be replaced");
    assert!(row.contains(&drawn_hash(&explicit)));
    assert!(row.contains(&drawn_hash(&frame("c=2,r=2,C=1", 3))));
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn an_image_number_is_dropped_and_the_animation_keeps_running() {
    let (mut s, writer) = session_with_writer();
    s.advance_bytes(&at(1, 1, frame("c=2,r=2,C=1", 1)));

    s.advance_bytes(&at(1, 1, frame("I=5,c=2,r=2,C=1", 2)));

    assert_eq!(hashes(&mut s, 0), [drawn_hash(&frame("c=2,r=2,C=1", 1))]);

    s.advance_bytes(&at(1, 1, frame("c=2,r=2,C=1", 3)));
    assert!(hashes(&mut s, 0).contains(&drawn_hash(&frame("c=2,r=2,C=1", 3))));
    assert!(!s.take_kitty_capped_notice());
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn a_matched_replacement_over_a_full_stack_passes_without_a_notice() {
    let (mut s, writer) = session_with_writer();

    s.advance_bytes(&at(1, 1, frame("c=2,r=2,C=1", 1)));
    for id in 1..=7 {
        s.advance_bytes(&pixel_image(id));
    }
    assert_eq!(max_images_in_one_cell(s.terminal()), 8);

    s.advance_bytes(&at(1, 1, frame("c=2,r=2,C=1", 2)));

    let row = hashes(&mut s, 0);
    assert!(row.contains(&drawn_hash(&frame("c=2,r=2,C=1", 2))));
    assert!(!row.contains(&drawn_hash(&frame("c=2,r=2,C=1", 1))));
    assert!(
        !s.take_kitty_capped_notice(),
        "the full stack tripped a cap"
    );
    assert_nothing_written(&mut s, &writer);
}

fn image_ids_on_row(term: &Terminal, row: usize) -> Vec<u32> {
    let screen = term.screen();
    let first = screen.scrollback_rows() - screen.physical_rows;
    screen
        .lines_in_phys_range(first + row..first + row + 1)
        .iter()
        .flat_map(|line| {
            line.visible_cells()
                .flat_map(|cell| {
                    cell.attrs()
                        .images()
                        .unwrap_or_default()
                        .iter()
                        .filter_map(|image| image.image_id())
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn an_id_the_program_used_first_is_never_handed_out() {
    let (mut s, writer) = session_with_writer();
    let pixel = |n: u32| STANDARD.encode(n.to_le_bytes());
    let push_down = b"\x1b[1;1H\x1b[L".to_vec();

    s.advance_bytes(&at(
        10,
        1,
        apc(
            &format!("a=T,f=32,s=1,v=1,i={FIRST_GATE_ID},c=1,r=1"),
            &pixel(1),
        ),
    ));
    s.advance_bytes(&push_down);
    s.advance_bytes(&at(12, 1, frame("c=1,r=1,C=1", 2)));
    s.advance_bytes(&push_down);

    let moved = image_ids_on_row(s.terminal(), 12);
    assert!(!moved.is_empty(), "the first id-less image was not drawn");
    assert!(
        !moved.contains(&FIRST_GATE_ID),
        "the gate reused the program's id: {moved:?}"
    );

    s.advance_bytes(&at(12, 1, apc("a=T,f=32,s=1,v=1,c=1,r=1,C=1", &pixel(3))));

    let moved = image_ids_on_row(s.terminal(), 12);
    let second = image_ids_on_row(s.terminal(), 11);
    assert!(!moved.is_empty(), "the moved image is gone");
    assert!(!second.is_empty(), "the second image was not drawn");
    assert!(
        moved.iter().all(|id| !second.contains(id)),
        "the second image replaced the first: {moved:?} vs {second:?}"
    );
    assert_nothing_written(&mut s, &writer);
}

#[test]
fn a_frame_that_fits_only_after_the_refund_is_dropped() {
    let (mut s, writer) = with_limits(placement_cap(1));

    s.advance_bytes(&at(1, 1, frame("c=2,r=2,C=1", 1)));
    assert!(!s.take_kitty_capped_notice());
    s.advance_bytes(&at(1, 1, frame("c=2,r=2,C=1", 2)));

    assert_eq!(hashes(&mut s, 0), [drawn_hash(&frame("c=2,r=2,C=1", 1))]);
    assert!(s.take_kitty_capped_notice());
    assert_nothing_written(&mut s, &writer);
}
