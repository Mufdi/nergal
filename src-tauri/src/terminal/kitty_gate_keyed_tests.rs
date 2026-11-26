use super::{GateGeometry, GateItem, GateLimits, KittyGate};
use crate::terminal::kitty_apc::{KittyKeyReader, KittyKeys, pair};
use crate::terminal::kitty_virtual::{VirtualImages, VirtualOp, VirtualPixels};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::collections::HashMap;
use termwiz::escape::apc::{
    KittyImage, KittyImageCompression, KittyImageData, KittyImageDelete, KittyImageFormat,
    KittyImagePlacement, KittyImageTransmit, KittyImageVerbosity,
};
use termwiz::escape::parser::Parser;
use termwiz::escape::{Action, Esc, EscCode};

const COLS: usize = 80;
const ROWS: usize = 24;
const MAX_SIDE: u32 = 4096;
const MIN_CHARGE: u64 = 4096;
const MIB: u64 = 1024 * 1024;

const PIXEL_B64: &str = "AAAAAA==";
const RGBA_2X2_B64: &str = "/wAA/wD/AP8AAP///////w==";
const CC_PROBE: &str = "i=31,s=1,v=1,a=q,t=d,f=24";
const OK_31: &[u8] = b"\x1b_Gi=31;OK\x1b\\";

fn geometry() -> GateGeometry {
    GateGeometry {
        cols: COLS,
        rows: ROWS,
        cell_width: 10,
        cell_height: 20,
    }
}

fn limits() -> GateLimits {
    GateLimits::default()
}

fn small_budget() -> GateLimits {
    GateLimits {
        max_virtual_bytes: MIB,
        max_virtual_images: 4,
        ..limits()
    }
}

fn gate(limits: GateLimits) -> KittyGate {
    KittyGate::with_switches(limits, false, true)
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

fn apc(keys: &str, payload: &str) -> Vec<u8> {
    if payload.is_empty() {
        format!("\x1b_G{keys}\x1b\\").into_bytes()
    } else {
        format!("\x1b_G{keys};{payload}\x1b\\").into_bytes()
    }
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(width, height)
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

// The gate checks no CRC, so an ancillary chunk of zeros before IEND pads the file to `total`.
fn padded_png(total: usize) -> Vec<u8> {
    let base = png(1, 1);
    let (head, iend) = base.split_at(base.len() - 12);
    let pad = total - base.len() - 12;
    let mut out = head.to_vec();
    out.extend_from_slice(&(pad as u32).to_be_bytes());
    out.extend_from_slice(b"prVt");
    out.extend(std::iter::repeat_n(0u8, pad));
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(iend);
    out
}

fn patched(mut bytes: Vec<u8>, at: usize, with: &[u8]) -> Vec<u8> {
    bytes[at..at + with.len()].copy_from_slice(with);
    bytes
}

fn pieces(encoded: &str, size: usize) -> Vec<&str> {
    encoded
        .as_bytes()
        .chunks(size)
        .map(|piece| std::str::from_utf8(piece).unwrap())
        .collect()
}

fn chunked(head_keys: &str, encoded: &str, size: usize) -> Vec<Vec<u8>> {
    let parts = pieces(encoded, size);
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

fn pairs(bytes: &[u8]) -> Vec<(Action, KittyKeys)> {
    let records = KittyKeyReader::new().feed(bytes);
    pair(Parser::new().parse_as_vec(bytes), records)
}

struct Rig {
    gate: KittyGate,
    parser: Parser,
    reader: KittyKeyReader,
}

impl Rig {
    fn new(limits: GateLimits) -> Self {
        Self::with_gate(gate(limits))
    }

    fn with_gate(gate: KittyGate) -> Self {
        Self {
            gate,
            parser: Parser::new(),
            reader: KittyKeyReader::new(),
        }
    }

    fn feed(&mut self, bytes: &[u8]) -> Vec<GateItem> {
        let records = self.reader.feed(bytes);
        let actions = self.parser.parse_as_vec(bytes);
        self.gate.admit_keyed(pair(actions, records), geometry())
    }
}

fn emulator_count(items: &[GateItem]) -> usize {
    items
        .iter()
        .filter(|item| matches!(item, GateItem::Emulator(_)))
        .count()
}

fn kitty_emulator(items: &[GateItem]) -> Vec<&KittyImage> {
    items
        .iter()
        .filter_map(|item| match item {
            GateItem::Emulator(Action::KittyImage(image)) => Some(&**image),
            _ => None,
        })
        .collect()
}

fn emulator_deletes(items: &[GateItem]) -> usize {
    kitty_emulator(items)
        .iter()
        .filter(|image| matches!(image, KittyImage::Delete { .. }))
        .count()
}

fn virtual_ops(items: &[GateItem]) -> Vec<&VirtualOp> {
    items
        .iter()
        .filter_map(|item| match item {
            GateItem::Virtual(op) => Some(op),
            _ => None,
        })
        .collect()
}

fn into_virtual_ops(items: Vec<GateItem>) -> Vec<VirtualOp> {
    items
        .into_iter()
        .filter_map(|item| match item {
            GateItem::Virtual(op) => Some(op),
            _ => None,
        })
        .collect()
}

fn replies(items: &[GateItem]) -> Vec<Vec<u8>> {
    items
        .iter()
        .filter_map(|item| match item {
            GateItem::Reply(bytes) => Some(bytes.clone()),
            _ => None,
        })
        .collect()
}

fn raw_bytes(op: &VirtualOp) -> &[u8] {
    match op {
        VirtualOp::Store {
            pixels: VirtualPixels::Raw { bytes, .. },
            ..
        } => bytes,
        other => panic!("expected a raw Store, got {other:?}"),
    }
}

fn png_bytes(op: &VirtualOp) -> &[u8] {
    match op {
        VirtualOp::Store {
            pixels: VirtualPixels::Png(bytes),
            ..
        } => bytes,
        other => panic!("expected a PNG Store, got {other:?}"),
    }
}

fn is_store(op: &VirtualOp, id: u32) -> bool {
    matches!(op, VirtualOp::Store { image_id, .. } if *image_id == id)
}

fn direct_pixel(id: u32) -> Vec<u8> {
    apc(&format!("a=t,f=32,s=1,v=1,i={id}"), PIXEL_B64)
}

fn direct_place(id: u32) -> Vec<u8> {
    apc(&format!("a=T,f=32,s=1,v=1,i={id},c=1,r=1"), PIXEL_B64)
}

fn virtual_pixel(id: u32) -> Vec<u8> {
    apc(
        &format!("a=T,U=1,q=2,f=32,s=1,v=1,i={id},c=1,r=1"),
        PIXEL_B64,
    )
}

fn keys_for_virtual() -> KittyKeys {
    KittyKeys {
        unicode_placeholder: true,
        reply_allowed: false,
    }
}

fn no_placement() -> KittyImagePlacement {
    KittyImagePlacement {
        x: None,
        y: None,
        w: None,
        h: None,
        x_offset: None,
        y_offset: None,
        columns: None,
        rows: None,
        do_not_move_cursor: false,
        placement_id: None,
        z_index: None,
    }
}

// Built without the byte parser so budget tests do not spend their time in base64 and the VT parser.
fn virtual_action(
    id: u32,
    format: KittyImageFormat,
    size: Option<(u32, u32)>,
    encoded: &str,
    more_data_follows: bool,
) -> (Action, KittyKeys) {
    let transmit = KittyImageTransmit {
        format: Some(format),
        data: KittyImageData::Direct(encoded.to_owned()),
        width: size.map(|(w, _)| w),
        height: size.map(|(_, h)| h),
        image_id: Some(id),
        image_number: None,
        compression: KittyImageCompression::None,
        more_data_follows,
    };
    let image = KittyImage::TransmitDataAndDisplay {
        transmit,
        placement: KittyImagePlacement {
            columns: Some(1),
            rows: Some(1),
            ..no_placement()
        },
        verbosity: KittyImageVerbosity::Quiet,
    };
    (Action::KittyImage(Box::new(image)), keys_for_virtual())
}

fn virtual_rgba(id: u32, side: u32, encoded: &str) -> (Action, KittyKeys) {
    virtual_action(
        id,
        KittyImageFormat::Rgba,
        Some((side, side)),
        encoded,
        false,
    )
}

fn stray_terminators(items: &[GateItem]) -> usize {
    items
        .iter()
        .filter(|item| {
            matches!(
                item,
                GateItem::Emulator(Action::Esc(Esc::Code(EscCode::StringTerminator)))
            )
        })
        .count()
}

#[test]
fn a_single_chunk_virtual_transmission_yields_one_store_and_nothing_for_the_emulator() {
    let mut rig = Rig::new(limits());
    let pixels = pattern(3200);

    let items = rig.feed(&apc(
        "a=T,U=1,q=2,f=32,s=20,v=40,i=42,c=2,r=2",
        &b64(&pixels),
    ));

    let ops = virtual_ops(&items);
    assert_eq!(ops.len(), 1, "{items:?}");
    assert!(
        matches!(
            ops[0],
            VirtualOp::Store {
                image_id: 42,
                width: 20,
                height: 40,
                columns: 2,
                rows: 2,
                ..
            }
        ),
        "{:?}",
        ops[0]
    );
    assert_eq!(raw_bytes(ops[0]), pixels.as_slice());
    assert_eq!(
        emulator_count(&items),
        0,
        "not even the terminator may reach the emulator: {items:?}"
    );
}

#[test]
fn claude_codes_chunked_virtual_transmission_yields_one_store_on_the_final_chunk() {
    let mut rig = Rig::new(limits());
    let pixels = pattern(3200);
    let sequences = chunked(
        "a=T,U=1,q=2,f=32,s=20,v=40,i=42,c=2,r=2",
        &b64(&pixels),
        1600,
    );
    assert_eq!(sequences.len(), 3, "the case needs a middle continuation");

    let mut all = Vec::new();
    for (n, bytes) in sequences.iter().enumerate() {
        let items = rig.feed(bytes);
        if n < 2 {
            assert!(items.is_empty(), "chunk {n} must be held: {items:?}");
        }
        all.extend(items);
    }

    let ops = virtual_ops(&all);
    assert_eq!(ops.len(), 1, "{all:?}");
    assert!(
        matches!(
            ops[0],
            VirtualOp::Store {
                image_id: 42,
                width: 20,
                height: 40,
                columns: 2,
                rows: 2,
                ..
            }
        ),
        "{:?}",
        ops[0]
    );
    assert_eq!(raw_bytes(ops[0]), pixels.as_slice());
    assert_eq!(emulator_count(&all), 0, "{all:?}");
}

#[test]
fn a_virtual_transmission_without_columns_and_rows_follows_the_image_size_in_cells() {
    let mut rig = Rig::new(limits());

    let items = rig.feed(&apc(
        "a=T,U=1,q=2,C=1,f=32,s=25,v=30,i=5",
        &zeros_b64(25 * 30 * 4),
    ));

    let ops = virtual_ops(&items);
    assert_eq!(ops.len(), 1, "{items:?}");
    assert!(
        matches!(
            ops[0],
            VirtualOp::Store {
                image_id: 5,
                columns: 3,
                rows: 2,
                ..
            }
        ),
        "{:?}",
        ops[0]
    );
}

#[test]
fn an_invalid_virtual_placement_is_dropped_without_reaching_the_emulator() {
    let cases = [
        (
            "c above the 297 diacritics",
            "a=T,U=1,q=2,f=32,s=1,v=1,i=1,c=298,r=1",
        ),
        ("x origin", "a=T,U=1,q=2,f=32,s=1,v=1,i=1,c=1,r=1,x=1"),
        (
            "w source rectangle",
            "a=T,U=1,q=2,f=32,s=1,v=1,i=1,c=1,r=1,w=1",
        ),
        ("c without r", "a=T,U=1,q=2,f=32,s=1,v=1,i=1,c=1"),
        ("missing image id", "a=T,U=1,q=2,f=32,s=1,v=1,c=1,r=1"),
    ];

    for (name, keys) in cases {
        let bytes = apc(keys, PIXEL_B64);
        assert!(
            pairs(&bytes)
                .iter()
                .any(|(action, keys)| matches!(action, Action::KittyImage(_))
                    && keys.unicode_placeholder),
            "{name}: the case must pair as a virtual action, or it proves nothing"
        );
        let items = Rig::new(limits()).feed(&bytes);
        assert!(items.is_empty(), "{name}: {items:?}");
    }
}

#[test]
fn a_virtual_placement_updates_a_held_image_and_ignores_an_unknown_one() {
    let mut rig = Rig::new(limits());
    rig.feed(&apc(
        "a=T,U=1,q=2,f=32,s=20,v=40,i=42,c=2,r=2",
        &zeros_b64(3200),
    ));

    let held = rig.feed(&apc("a=p,U=1,i=42,c=4,r=3", ""));
    let unknown = rig.feed(&apc("a=p,U=1,i=99,c=1,r=1", ""));

    assert!(
        matches!(
            virtual_ops(&held).as_slice(),
            [VirtualOp::Place {
                image_id: 42,
                columns: 4,
                rows: 3
            }]
        ),
        "{held:?}"
    );
    assert_eq!(emulator_count(&held), 0, "{held:?}");
    assert!(unknown.is_empty(), "{unknown:?}");
}

#[test]
fn u_on_a_transmission_without_a_placement_is_an_emulator_transmission() {
    let mut rig = Rig::new(limits());

    let items = rig.feed(&apc("a=t,U=1,f=32,s=2,v=2,i=1", RGBA_2X2_B64));

    assert!(virtual_ops(&items).is_empty(), "{items:?}");
    let kitty = kitty_emulator(&items);
    assert_eq!(kitty.len(), 1, "{items:?}");
    assert!(
        matches!(kitty[0], KittyImage::TransmitData { .. }),
        "{:?}",
        kitty[0]
    );
}

#[test]
fn deletes_of_all_and_by_id_become_virtual_clear_and_remove() {
    let cases: [(&str, &str); 4] = [
        ("d=a lowercase", "a=d,d=a,q=2"),
        ("d=A", "a=d,d=A,q=2"),
        ("d=i", "a=d,d=i,i=42"),
        ("d=I", "a=d,d=I,i=42,q=2"),
    ];

    for (name, keys) in cases {
        let mut rig = Rig::new(limits());
        rig.feed(&virtual_pixel(42));

        let items = rig.feed(&apc(keys, ""));

        let ops = virtual_ops(&items);
        if keys.contains("i=42") {
            assert!(
                matches!(ops.as_slice(), [VirtualOp::Remove(42)]),
                "{name}: {ops:?}"
            );
        } else {
            assert!(
                matches!(ops.as_slice(), [VirtualOp::Clear]),
                "{name}: {ops:?}"
            );
        }
    }
}

#[test]
fn a_delete_by_id_reaches_the_emulator_only_after_one_transmission_reached_it() {
    for kind in ["i", "I"] {
        let mut rig = Rig::new(limits());
        let delete = apc(&format!("a=d,d={kind},i=1,q=2"), "");

        let before = rig.feed(&delete);
        let transmitted = rig.feed(&direct_pixel(1));
        let after = rig.feed(&delete);

        assert_eq!(emulator_count(&before), 0, "d={kind} before: {before:?}");
        assert_eq!(
            kitty_emulator(&transmitted).len(),
            1,
            "d={kind}: {transmitted:?}"
        );
        assert_eq!(emulator_deletes(&after), 1, "d={kind} after: {after:?}");
    }
}

#[test]
fn a_delete_of_all_reaches_the_emulator_only_after_a_transmission_or_placement_since_the_last_one()
{
    for kind in ["a", "A"] {
        let mut rig = Rig::new(limits());
        let delete = apc(&format!("a=d,d={kind},q=2"), "");

        let fresh = rig.feed(&delete);
        rig.feed(&direct_place(1));
        let first = rig.feed(&delete);
        let repeated = rig.feed(&delete);
        rig.feed(&virtual_pixel(2));
        let after_virtual_only = rig.feed(&delete);
        rig.feed(&direct_place(3));
        let after_direct = rig.feed(&delete);

        assert_eq!(emulator_count(&fresh), 0, "d={kind} fresh: {fresh:?}");
        assert_eq!(emulator_deletes(&first), 1, "d={kind} first: {first:?}");
        assert_eq!(
            emulator_count(&repeated),
            0,
            "d={kind} repeated: {repeated:?}"
        );
        assert_eq!(
            emulator_count(&after_virtual_only),
            0,
            "d={kind} after a virtual transmission: {after_virtual_only:?}"
        );
        assert_eq!(
            emulator_deletes(&after_direct),
            1,
            "d={kind} after a direct transmission: {after_direct:?}"
        );
    }
}

#[test]
fn five_thousand_deletes_of_all_on_a_fresh_gate_reach_the_emulator_never_and_set_no_notice() {
    let mut rig = Rig::new(limits());
    let delete = apc("a=d,d=A,q=2", "");

    let reached: usize = (0..5000).map(|_| emulator_count(&rig.feed(&delete))).sum();

    assert_eq!(reached, 0);
    assert!(!rig.gate.take_capped_notice());
}

#[test]
fn five_thousand_deletes_of_all_between_virtual_transmissions_reach_the_emulator_once() {
    let mut rig = Rig::new(limits());
    let delete = apc("a=d,d=A,q=2", "");
    let transmit = apc("a=T,U=1,q=2,f=32,s=1,v=1,i=2,c=1,r=1", PIXEL_B64);
    rig.feed(&direct_place(1));

    let reached: usize = (0..5000)
        .map(|_| {
            rig.feed(&transmit);
            emulator_deletes(&rig.feed(&delete))
        })
        .sum();

    assert_eq!(reached, 1);
    assert!(!rig.gate.take_capped_notice());
}

#[test]
fn a_cap_between_the_first_and_final_chunk_keeps_a_virtual_transfer_and_drops_an_emulator_one() {
    let mut virtual_rig = Rig::new(limits());
    let sequences = chunked(
        "a=T,U=1,q=2,f=32,s=20,v=40,i=42,c=2,r=2",
        &zeros_b64(3200),
        2400,
    );
    let mut emulator_rig = Rig::new(limits());
    let direct = chunked("a=T,f=32,s=20,v=40,i=9,c=2,r=2", &zeros_b64(3200), 2400);

    virtual_rig.feed(&sequences[0]);
    virtual_rig.gate.mark_capped();
    let kept = virtual_rig.feed(&sequences[1]);
    emulator_rig.feed(&direct[0]);
    emulator_rig.gate.mark_capped();
    let dropped = emulator_rig.feed(&direct[1]);

    assert_eq!(virtual_ops(&kept).len(), 1, "{kept:?}");
    assert!(is_store(virtual_ops(&kept)[0], 42), "{kept:?}");
    assert!(dropped.is_empty(), "{dropped:?}");
}

#[test]
fn a_capped_gate_still_yields_virtual_items_and_a_disabled_gate_yields_none() {
    let mut capped = Rig::new(limits());
    capped.gate.mark_capped();
    let mut disabled = Rig::with_gate(KittyGate::with_switches(limits(), true, true));
    let probe = apc(CC_PROBE, "AAAA");

    let stored = capped.feed(&virtual_pixel(1));
    let none_virtual = disabled.feed(&virtual_pixel(1));
    let none_reply = disabled.feed(&probe);

    assert!(is_store(virtual_ops(&stored)[0], 1), "{stored:?}");
    assert!(none_virtual.is_empty(), "{none_virtual:?}");
    assert!(none_reply.is_empty(), "{none_reply:?}");
}

#[test]
fn five_thousand_replacements_of_a_297_by_297_virtual_image_leave_the_lifetime_totals_untouched() {
    let mut rig = Rig::new(limits());
    let transmit = apc("a=T,U=1,q=2,f=32,s=1,v=1,i=3,c=297,r=297", PIXEL_B64);

    let stored: usize = (0..5000)
        .map(|_| virtual_ops(&rig.feed(&transmit)).len())
        .sum();
    let direct = rig.feed(&direct_place(1));

    assert_eq!(stored, 5000);
    assert!(!rig.gate.take_capped_notice());
    let kitty = kitty_emulator(&direct);
    assert_eq!(kitty.len(), 1, "{direct:?}");
    assert!(
        matches!(kitty[0], KittyImage::TransmitDataAndDisplay { .. }),
        "{:?}",
        kitty[0]
    );
}

#[test]
fn the_terminator_after_a_virtual_or_reply_only_action_is_swallowed_across_a_read_boundary() {
    let mut rig = Rig::new(limits());
    let virtual_bytes = virtual_pixel(1);
    let probe = apc(CC_PROBE, "AAAA");

    let mut seen = Vec::new();
    for bytes in [virtual_bytes, probe] {
        let (head, tail) = bytes.split_at(bytes.len() - 1);
        seen.extend(rig.feed(head));
        seen.extend(rig.feed(tail));
    }

    assert_eq!(stray_terminators(&seen), 0, "{seen:?}");
    assert_eq!(emulator_count(&seen), 0, "{seen:?}");
}

#[test]
fn a_png_virtual_transmission_in_two_chunks_yields_a_png_store_with_the_ihdr_size() {
    let mut rig = Rig::new(limits());
    let file = png(20, 40);
    let sequences = chunked(
        "a=T,U=1,q=2,f=100,i=42,c=2,r=2",
        &b64(&file),
        b64(&file).len().div_ceil(2).next_multiple_of(4),
    );
    assert_eq!(sequences.len(), 2);

    let mut all = Vec::new();
    for bytes in &sequences {
        all.extend(rig.feed(bytes));
    }

    let ops = virtual_ops(&all);
    assert_eq!(ops.len(), 1, "{all:?}");
    assert!(
        matches!(
            ops[0],
            VirtualOp::Store {
                image_id: 42,
                width: 20,
                height: 40,
                columns: 2,
                rows: 2,
                ..
            }
        ),
        "{:?}",
        ops[0]
    );
    assert_eq!(png_bytes(ops[0]), file.as_slice());
    assert_eq!(emulator_count(&all), 0, "{all:?}");
}

#[test]
fn a_png_without_columns_and_rows_follows_the_ihdr_not_s_and_v() {
    let mut rig = Rig::new(limits());

    let items = rig.feed(&apc("a=T,U=1,q=2,f=100,s=1,v=1,i=5", &b64(&png(25, 30))));

    let ops = virtual_ops(&items);
    assert_eq!(ops.len(), 1, "{items:?}");
    assert!(
        matches!(
            ops[0],
            VirtualOp::Store {
                image_id: 5,
                width: 25,
                height: 30,
                columns: 3,
                rows: 2,
                ..
            }
        ),
        "{:?}",
        ops[0]
    );
}

#[test]
fn invalid_png_data_yields_nothing_and_never_panics() {
    let valid = png(20, 40);
    let mut idat = b"\x89PNG\r\n\x1a\n".to_vec();
    idat.extend_from_slice(&[0, 0, 0, 13]);
    idat.extend_from_slice(b"IDAT");
    idat.extend_from_slice(&[0; 17]);
    let cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "first signature byte changed",
            patched(valid.clone(), 0, &[0x88]),
        ),
        ("first chunk is not IHDR", idat),
        (
            "IHDR width 4097",
            patched(valid.clone(), 16, &(MAX_SIDE + 1).to_be_bytes()),
        ),
        (
            "IHDR height 0",
            patched(valid.clone(), 20, &0u32.to_be_bytes()),
        ),
        ("the signature alone", valid[..8].to_vec()),
        ("the signature and 10 bytes of IHDR", valid[..18].to_vec()),
        ("the first 23 bytes", valid[..23].to_vec()),
    ];

    for (name, bytes) in cases {
        let mut rig = Rig::new(limits());
        let items = rig.feed(&apc("a=T,U=1,q=2,f=100,i=42,c=1,r=1", &b64(&bytes)));
        assert!(items.is_empty(), "{name}: {items:?}");
    }
}

#[test]
fn a_png_transfer_past_64_mib_yields_nothing_and_never_panics() {
    let mut gate = gate(limits());
    let png_head = png(20, 40)[..33].to_vec();
    let first = virtual_action(42, KittyImageFormat::Png, None, &b64(&png_head), true);
    let three_mib = zeros_b64(3 * MIB as usize);
    let continuation = |more: bool, data: &str| {
        let transmit = KittyImageTransmit {
            format: None,
            data: KittyImageData::Direct(data.to_owned()),
            width: None,
            height: None,
            image_id: None,
            image_number: None,
            compression: KittyImageCompression::None,
            more_data_follows: more,
        };
        (
            Action::KittyImage(Box::new(KittyImage::TransmitData {
                transmit,
                verbosity: KittyImageVerbosity::Quiet,
            })),
            KittyKeys::default(),
        )
    };

    let mut items = gate.admit_keyed(vec![first], geometry());
    for _ in 0..23 {
        items.extend(gate.admit_keyed(vec![continuation(true, &three_mib)], geometry()));
    }
    items.extend(gate.admit_keyed(vec![continuation(false, "AAAA")], geometry()));

    assert!(items.is_empty(), "{items:?}");
}

#[test]
fn a_direct_png_placement_without_u_yields_nothing() {
    let mut rig = Rig::new(limits());

    let items = rig.feed(&apc("a=T,f=100,c=1,r=1", &b64(&png(2, 2))));

    assert!(items.is_empty(), "{items:?}");
}

#[test]
fn a_padded_png_is_charged_its_stored_length() {
    let mut rig = Rig::new(small_budget());
    let file = padded_png(512 * 1024);
    assert_eq!(file.len(), 512 * 1024);
    let transmit = |id: u32| apc(&format!("a=T,U=1,q=2,f=100,i={id},c=1,r=1"), &b64(&file));

    let first = rig.feed(&transmit(1));
    let live_after_first = rig.gate.virtual_live_bytes();
    let second = rig.feed(&transmit(2));
    let third = rig.feed(&transmit(3));

    assert!(is_store(virtual_ops(&first)[0], 1), "{first:?}");
    assert_eq!(live_after_first, 512 * 1024);
    assert!(is_store(virtual_ops(&second)[0], 2), "{second:?}");
    assert_eq!(rig.gate.virtual_live_bytes(), MIB);
    assert!(third.is_empty(), "{third:?}");
}

#[test]
fn the_live_byte_budget_keeps_four_256_kib_images_drops_the_fifth_and_recovers_after_a_delete() {
    let mut rig = Rig::new(small_budget());
    let payload = zeros_b64(256 * 256 * 4);
    let transmit = |id: u32| {
        apc(
            &format!("a=T,U=1,c=1,r=1,f=32,s=256,v=256,i={id}"),
            &payload,
        )
    };

    let kept: Vec<usize> = (1..=5)
        .map(|id| virtual_ops(&rig.feed(&transmit(id))).len())
        .collect();
    let live = rig.gate.virtual_live_bytes();
    let notice = rig.gate.take_capped_notice();
    rig.feed(&apc("a=d,d=I,i=1", ""));
    let again = rig.feed(&transmit(5));

    assert_eq!(kept, vec![1, 1, 1, 1, 0]);
    assert_eq!(live, MIB);
    assert!(!notice);
    assert!(is_store(virtual_ops(&again)[0], 5), "{again:?}");
}

#[test]
fn a_hundred_replacements_of_one_256_kib_id_are_all_kept_and_hold_256_kib() {
    let mut gate = gate(small_budget());
    let payload = zeros_b64(256 * 256 * 4);

    let kept: usize = (0..100)
        .map(|_| {
            let items = gate.admit_keyed(vec![virtual_rgba(9, 256, &payload)], geometry());
            virtual_ops(&items).len()
        })
        .sum();

    assert_eq!(kept, 100);
    assert_eq!(gate.virtual_live_bytes(), 256 * 1024);
}

#[test]
fn five_distinct_1x1_images_keep_four_under_a_four_image_limit() {
    let mut rig = Rig::new(small_budget());

    let kept: Vec<usize> = (1..=5)
        .map(|id| virtual_ops(&rig.feed(&virtual_pixel(id))).len())
        .collect();

    assert_eq!(kept, vec![1, 1, 1, 1, 0]);
    assert!(!rig.gate.take_capped_notice());
}

#[test]
fn an_over_budget_replacement_keeps_the_old_entry_and_its_charge() {
    let mut gate = gate(small_budget());
    let small = zeros_b64(256 * 256 * 4);
    let big = zeros_b64(512 * 512 * 4);
    for id in 1..=3 {
        gate.admit_keyed(vec![virtual_rgba(id, 256, &small)], geometry());
    }

    let replaced = gate.admit_keyed(vec![virtual_rgba(1, 512, &big)], geometry());
    let placed = gate.admit_keyed(pairs(&apc("a=p,U=1,i=1,c=4,r=3", "")), geometry());

    assert!(replaced.is_empty(), "{replaced:?}");
    assert_eq!(gate.virtual_live_bytes(), 3 * 256 * 1024);
    assert!(
        matches!(
            virtual_ops(&placed).as_slice(),
            [VirtualOp::Place { image_id: 1, .. }]
        ),
        "{placed:?}"
    );
}

#[test]
#[ignore = "release profile: cargo test --release -- --ignored"]
fn the_default_budget_holds_256_mib_and_1024_images() {
    let mut rig = Rig::new(limits());
    let big = zeros_b64(4096 * 4096 * 4);

    let big_kept: Vec<usize> = (1..=5)
        .map(|id| {
            let items = rig
                .gate
                .admit_keyed(vec![virtual_rgba(id, 4096, &big)], geometry());
            virtual_ops(&items).len()
        })
        .collect();
    let live_after_big = rig.gate.virtual_live_bytes();
    rig.feed(&apc("a=d,d=A", ""));
    let small_kept: usize = (1..=1025)
        .map(|id| virtual_ops(&rig.feed(&virtual_pixel(id))).len())
        .sum();

    assert_eq!(big_kept, vec![1, 1, 1, 1, 0]);
    assert_eq!(live_after_big, 256 * MIB);
    assert_eq!(small_kept, 1024);
    assert!(!rig.gate.take_capped_notice());
}

#[test]
fn claude_codes_probe_yields_exactly_the_reply_and_no_emulator_item_even_when_capped() {
    for capped in [false, true] {
        let mut rig = Rig::new(limits());
        if capped {
            rig.gate.mark_capped();
        }

        let items = rig.feed(&apc(CC_PROBE, "AAAA"));

        assert_eq!(replies(&items), vec![OK_31.to_vec()], "capped {capped}");
        assert_eq!(items.len(), 1, "capped {capped}: {items:?}");
    }
}

#[test]
fn queries_that_could_leak_or_misreport_get_no_reply() {
    let path = b64(b"/etc/hostname");
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("file", apc("i=31,s=1,v=1,a=q,t=f,f=32", &path)),
        ("temp file", apc("i=31,s=1,v=1,a=q,t=t,f=32", &path)),
        ("shared memory", apc("i=31,s=1,v=1,a=q,t=s,f=32", &path)),
        ("q=1", apc(&format!("{CC_PROBE},q=1"), "AAAA")),
        ("q=2", apc(&format!("{CC_PROBE},q=2"), "AAAA")),
        ("no image id", apc("s=1,v=1,a=q,t=d,f=24", "AAAA")),
        ("png", apc("i=31,s=1,v=1,a=q,t=d,f=100", "AAAA")),
        ("wrong length", apc("i=31,s=2,v=2,a=q,t=d,f=24", "AAAA")),
        ("chunked", apc(&format!("{CC_PROBE},m=1"), "AAAA")),
    ];

    for (name, bytes) in cases {
        let items = Rig::new(limits()).feed(&bytes);
        assert!(items.is_empty(), "{name}: {items:?}");
    }
}

#[test]
fn a_probe_paired_with_default_keys_gets_no_reply() {
    let mut gate = gate(limits());
    let actions = Parser::new().parse_as_vec(&apc(CC_PROBE, "AAAA"));
    let unpaired: Vec<(Action, KittyKeys)> = actions
        .into_iter()
        .map(|action| (action, KittyKeys::default()))
        .collect();

    let items = gate.admit_keyed(unpaired, geometry());

    assert!(replies(&items).is_empty(), "{items:?}");
    assert_eq!(kitty_emulator(&items).len(), 0, "{items:?}");
}

#[test]
fn answers_turned_off_silence_the_probe_but_direct_and_virtual_images_still_pass() {
    let mut rig = Rig::new(limits());
    rig.gate = KittyGate::with_switches(limits(), false, false);

    let probe = rig.feed(&apc(CC_PROBE, "AAAA"));
    let direct = rig.feed(&apc("a=T,f=32,s=2,v=2,i=1,c=1,r=1", RGBA_2X2_B64));
    let virtual_items = rig.feed(&virtual_pixel(2));

    assert!(probe.is_empty(), "{probe:?}");
    let kitty = kitty_emulator(&direct);
    assert_eq!(kitty.len(), 1, "{direct:?}");
    assert!(
        matches!(kitty[0], KittyImage::TransmitDataAndDisplay { .. }),
        "{:?}",
        kitty[0]
    );
    assert!(
        is_store(virtual_ops(&virtual_items)[0], 2),
        "{virtual_items:?}"
    );
}

#[test]
fn set_answer_queries_switches_the_reply_on_a_running_gate() {
    let mut rig = Rig::new(limits());
    let probe = apc(CC_PROBE, "AAAA");

    let on = rig.feed(&probe);
    rig.gate.set_answer_queries(false);
    let off = rig.feed(&probe);
    rig.gate.set_answer_queries(true);
    let on_again = rig.feed(&probe);

    assert_eq!(replies(&on), vec![OK_31.to_vec()]);
    assert!(off.is_empty(), "{off:?}");
    assert_eq!(replies(&on_again), vec![OK_31.to_vec()]);
}

fn violation(img: &KittyImage) -> Option<String> {
    match img {
        KittyImage::TransmitData {
            transmit,
            verbosity,
        } => transmit_violation(transmit).or_else(|| quiet_violation(*verbosity)),
        KittyImage::TransmitDataAndDisplay {
            transmit,
            placement,
            verbosity,
        } => transmit_violation(transmit)
            .or_else(|| placement_violation(placement))
            .or_else(|| quiet_violation(*verbosity)),
        KittyImage::Display {
            image_id,
            image_number,
            placement,
            verbosity,
        } => {
            if image_id.is_none_or(|id| id < 1) || image_number.is_some() {
                return Some(format!("display of {image_id:?} / {image_number:?}"));
            }
            placement_violation(placement).or_else(|| quiet_violation(*verbosity))
        }
        KittyImage::Delete { what, verbosity } => match what {
            KittyImageDelete::ByImageId {
                placement_id: Some(p),
                ..
            } => Some(format!("delete carries placement id {p}")),
            KittyImageDelete::All { .. } | KittyImageDelete::ByImageId { .. } => {
                quiet_violation(*verbosity)
            }
            other => Some(format!("delete variant {other:?}")),
        },
        other => Some(format!("kind {other:?}")),
    }
}

fn quiet_violation(verbosity: KittyImageVerbosity) -> Option<String> {
    (verbosity != KittyImageVerbosity::Quiet).then(|| format!("verbosity {verbosity:?}"))
}

fn transmit_violation(t: &KittyImageTransmit) -> Option<String> {
    let KittyImageData::DirectBin(bytes) = &t.data else {
        return Some(format!("medium {:?}", t.data));
    };
    if t.compression != KittyImageCompression::None || t.image_number.is_some() {
        return Some("compressed or numbered".into());
    }
    if t.more_data_follows {
        return Some("more data follows".into());
    }
    let bytes_per_pixel = match t.format {
        None | Some(KittyImageFormat::Rgba) => 4,
        Some(KittyImageFormat::Rgb) => 3,
        Some(KittyImageFormat::Png) => return Some("png".into()),
    };
    let (Some(w), Some(h)) = (t.width, t.height) else {
        return Some("missing size".into());
    };
    if !(1..=MAX_SIDE).contains(&w) || !(1..=MAX_SIDE).contains(&h) {
        return Some(format!("size {w}x{h}"));
    }
    (bytes.len() as u64 != u64::from(w) * u64::from(h) * bytes_per_pixel)
        .then(|| format!("{} bytes for {w}x{h}", bytes.len()))
}

fn placement_violation(p: &KittyImagePlacement) -> Option<String> {
    if p.placement_id.is_some() {
        return Some("placement carries a placement id".into());
    }
    let in_range =
        |value: Option<u32>, max: usize| value.is_some_and(|v| (1..=max as u32).contains(&v));
    if !in_range(p.columns, COLS) || !in_range(p.rows, ROWS) {
        return Some(format!("footprint {:?}x{:?}", p.columns, p.rows));
    }
    if p.x.unwrap_or(0) != 0 || p.y.unwrap_or(0) != 0 {
        return Some(format!("origin {:?},{:?}", p.x, p.y));
    }
    (p.w == Some(0) || p.h == Some(0)).then(|| "empty source rectangle".into())
}

#[derive(Default)]
struct Totals {
    bytes: u64,
    cells: u64,
    transmissions: u32,
    placements: u32,
    deletes: u32,
}

impl Totals {
    fn add(&mut self, img: &KittyImage) {
        let mut add_transmit = |t: &KittyImageTransmit| {
            let pixels = u64::from(t.width.unwrap_or(0)) * u64::from(t.height.unwrap_or(0));
            self.bytes += (pixels * 4).max(MIN_CHARGE);
            self.transmissions += 1;
        };
        match img {
            KittyImage::TransmitData { transmit, .. } => add_transmit(transmit),
            KittyImage::TransmitDataAndDisplay {
                transmit,
                placement,
                ..
            } => {
                add_transmit(transmit);
                self.add_placement(placement);
            }
            KittyImage::Display { placement, .. } => self.add_placement(placement),
            KittyImage::Delete { .. } => self.deletes += 1,
            _ => {}
        }
    }

    fn add_placement(&mut self, p: &KittyImagePlacement) {
        self.cells += u64::from(p.columns.unwrap_or(0)) * u64::from(p.rows.unwrap_or(0));
        self.placements += 1;
    }

    fn within(&self, caps: &GateLimits) -> bool {
        self.bytes <= caps.max_bytes
            && self.cells <= caps.max_cells
            && self.transmissions <= caps.max_transmissions
            && self.placements <= caps.max_placements
            && self.deletes <= caps.max_deletes
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

const SIZE_VALUES: &[&str] = &["0", "1", "2", "3", "4096", "4097", "abc", ""];
const KEY_POOL: &[(&str, &[&str])] = &[
    ("s", SIZE_VALUES),
    ("v", SIZE_VALUES),
    ("f", &["24", "32", "100", "7"]),
    ("i", &["0", "1", "2", "99"]),
    ("I", &["0", "1", "5"]),
    ("c", &["0", "1", "2", "80", "81", "297", "298"]),
    ("r", &["0", "1", "2", "24", "25", "297"]),
    ("x", &["0", "1"]),
    ("y", &["0", "1"]),
    ("w", &["0", "1"]),
    ("h", &["0", "1"]),
    ("p", &["0", "1", "7"]),
    ("C", &["0", "1"]),
    ("m", &["0", "1", "2"]),
    ("U", &["0", "1", "2"]),
    ("q", &["0", "1", "2", "3"]),
    ("t", &["d", "f", "t", "s"]),
    ("d", &["a", "A", "i", "I", "n", "c"]),
];
const NOISE: &[u8] = &[
    0x07, 0x1b, 0x9c, 0x18, 0x1a, 0x7f, 0x00, b'_', b'G', b'\\', b';',
];

fn random_payload(rng: &mut Rng, exact_len: usize) -> Vec<u8> {
    match rng.below(5) {
        0 | 1 => zeros_b64(exact_len).into_bytes(),
        2 => zeros_b64(rng.below(40)).into_bytes(),
        3 => b64(b"/etc/hostname").into_bytes(),
        _ => (0..rng.below(24)).map(|_| rng.next() as u8).collect(),
    }
}

fn wrap_apc(rng: &mut Rng, keys: &str, payload: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0x1b];
    if rng.chance(8) {
        bytes.push(*rng.pick(NOISE));
    }
    bytes.extend_from_slice(b"_G");
    bytes.extend_from_slice(keys.as_bytes());
    bytes.push(b';');
    bytes.extend_from_slice(payload);
    if rng.chance(12) {
        let at = 2 + rng.below(bytes.len() - 2);
        bytes.insert(at, *rng.pick(NOISE));
    }
    match rng.below(10) {
        0 => bytes.push(0x9c),
        1 => bytes.push(0x07),
        2 => {}
        _ => bytes.extend_from_slice(b"\x1b\\"),
    }
    bytes
}

fn random_sequence(rng: &mut Rng) -> Vec<Vec<u8>> {
    let side = *rng.pick(&[1u32, 2, 3]);
    let height = *rng.pick(&[1u32, 2, 3]);
    let bytes_per_pixel = if rng.chance(30) { 3 } else { 4 };
    let format = if bytes_per_pixel == 3 { "f=24" } else { "f=32" };
    let action = *rng.pick(&["t", "T", "T", "p", "d", "q", "q", "f", ""]);
    let mut keys = vec![
        format!("a={action}"),
        format.to_string(),
        format!("s={side}"),
        format!("v={height}"),
        format!("i={}", rng.pick(&[1, 2, 3])),
        format!("c={}", rng.pick(&[1, 2, 4])),
        format!("r={}", rng.pick(&[1, 2, 3])),
    ];
    if action == "d" {
        keys.push(format!("d={}", rng.pick(&["a", "A", "i", "I", "n", "c"])));
    }
    if rng.chance(55) {
        keys.push("U=1".into());
    }
    if rng.chance(40) {
        keys.push(format!("q={}", rng.pick(&[0, 1, 2])));
    }
    if rng.chance(30) {
        for _ in 0..rng.below(3) {
            let (key, values) = rng.pick(KEY_POOL);
            keys.push(format!("{key}={}", rng.pick(values)));
        }
    }
    if rng.chance(15) {
        keys.push(keys[rng.below(keys.len())].clone());
    }

    let exact_len = (side * height * bytes_per_pixel) as usize;
    let chunked = rng.chance(20);
    if chunked {
        keys.push("m=1".into());
    }
    let payload = random_payload(rng, exact_len);
    let mut sequence = vec![wrap_apc(rng, &keys.join(","), &payload)];
    if chunked {
        for last in [false, true] {
            let piece = random_payload(rng, 4);
            let m = if last { "m=0" } else { "m=1" };
            let extra = if rng.chance(40) { ",q=2" } else { "" };
            sequence.push(wrap_apc(rng, &format!("{m}{extra}"), &piece));
        }
    }
    sequence
}

fn is_bare_continuation(image: &KittyImage) -> bool {
    matches!(
        image,
        KittyImage::TransmitData { transmit, .. }
            if transmit.format.is_none()
                && transmit.width.is_none()
                && transmit.image_id.is_none()
                && matches!(transmit.data, KittyImageData::Direct(_))
    )
}

#[test]
fn fuzzed_virtual_and_query_traffic_stays_under_the_caps_and_never_leaks_into_the_emulator() {
    let caps = || GateLimits {
        max_bytes: 10_000,
        max_cells: 10,
        max_transmissions: 3,
        max_placements: 4,
        max_deletes: 2,
        max_virtual_bytes: 20_000,
        max_virtual_images: 3,
        ..limits()
    };
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let (mut transmissions, mut placements, mut capped_epochs) = (0u32, 0u32, 0u32);
    let (mut stores, mut reply_count) = (0u32, 0u32);

    for epoch in 0..150 {
        let mut gate = gate(caps());
        let mut parser = Parser::new();
        let mut reader = KittyKeyReader::new();
        let mut store = VirtualImages::default();
        let mut totals = Totals::default();
        let mut virtual_open = false;
        for round in 0..40 {
            for bytes in random_sequence(&mut rng) {
                let records = reader.feed(&bytes);
                let paired = pair(parser.parse_as_vec(&bytes), records);
                for (action, keys) in paired {
                    let kitty = match &action {
                        Action::KittyImage(image) => Some((**image).clone()),
                        _ => None,
                    };
                    let virtual_form = kitty.as_ref().is_some_and(|image| {
                        keys.unicode_placeholder
                            && matches!(
                                image,
                                KittyImage::TransmitDataAndDisplay { .. }
                                    | KittyImage::Display { .. }
                            )
                    });
                    let continues_virtual =
                        virtual_open && kitty.as_ref().is_some_and(is_bare_continuation);
                    virtual_open = match &kitty {
                        Some(KittyImage::TransmitDataAndDisplay { transmit, .. })
                            if virtual_form =>
                        {
                            transmit.more_data_follows
                        }
                        Some(KittyImage::TransmitData { transmit, .. }) if continues_virtual => {
                            transmit.more_data_follows
                        }
                        _ => false,
                    };
                    let attributed = virtual_form || continues_virtual;

                    let reply_allowed = keys.reply_allowed;
                    for item in gate.admit_keyed(vec![(action, keys)], geometry()) {
                        match item {
                            GateItem::Emulator(Action::KittyImage(img)) => {
                                assert_eq!(
                                    violation(&img),
                                    None,
                                    "epoch {epoch} round {round}: {img:?}"
                                );
                                assert!(
                                    !attributed,
                                    "epoch {epoch} round {round}: a U=1 action reached the emulator as {img:?}"
                                );
                                totals.add(&img);
                                transmissions += u32::from(matches!(
                                    *img,
                                    KittyImage::TransmitData { .. }
                                        | KittyImage::TransmitDataAndDisplay { .. }
                                ));
                                placements += u32::from(matches!(
                                    *img,
                                    KittyImage::Display { .. }
                                        | KittyImage::TransmitDataAndDisplay { .. }
                                ));
                            }
                            GateItem::Emulator(_) => {}
                            GateItem::Virtual(op) => {
                                stores += u32::from(matches!(op, VirtualOp::Store { .. }));
                                store.apply(op);
                                assert!(
                                    store.len() <= 3,
                                    "epoch {epoch} round {round}: {} live images",
                                    store.len()
                                );
                            }
                            GateItem::Reply(bytes) => {
                                reply_count += 1;
                                assert!(
                                    matches!(kitty, Some(KittyImage::Query { .. }))
                                        && reply_allowed,
                                    "epoch {epoch} round {round}: a reply for {kitty:?} without permission"
                                );
                                assert!(
                                    bytes.starts_with(b"\x1b_Gi=") && bytes.ends_with(b";OK\x1b\\"),
                                    "epoch {epoch} round {round}: {bytes:?}"
                                );
                            }
                        }
                    }
                    assert!(
                        gate.virtual_live_bytes() <= 20_000,
                        "epoch {epoch} round {round}: {} live bytes",
                        gate.virtual_live_bytes()
                    );
                }
            }
            assert!(
                totals.within(&caps()),
                "epoch {epoch} round {round}: forwarded totals passed a cap"
            );
        }
        if gate.take_capped_notice() {
            capped_epochs += 1;
        }
    }

    assert!(
        transmissions > 50
            && placements > 50
            && capped_epochs > 50
            && stores > 50
            && reply_count > 0,
        "the generator must reach every path: {transmissions} transmissions, {placements} placements, {capped_epochs} capped epochs, {stores} stores, {reply_count} replies"
    );
}

struct Payload {
    format: KittyImageFormat,
    size: Option<(u32, u32)>,
    encoded: String,
    charge: u64,
}

fn payloads() -> Vec<Payload> {
    let rgba = |side: u32| Payload {
        format: KittyImageFormat::Rgba,
        size: Some((side, side)),
        encoded: zeros_b64((side * side * 4) as usize),
        charge: (u64::from(side) * u64::from(side) * 4).max(MIN_CHARGE),
    };
    let small_png = png(20, 40);
    let big_png = padded_png(300_000);
    vec![
        rgba(1),
        rgba(100),
        rgba(256),
        Payload {
            format: KittyImageFormat::Rgb,
            size: Some((64, 64)),
            encoded: zeros_b64(64 * 64 * 3),
            charge: 64 * 64 * 4,
        },
        Payload {
            format: KittyImageFormat::Png,
            size: None,
            encoded: b64(&small_png),
            charge: MIN_CHARGE,
        },
        Payload {
            format: KittyImageFormat::Png,
            size: None,
            encoded: b64(&big_png),
            charge: big_png.len() as u64,
        },
    ]
}

#[test]
fn the_ledger_and_the_store_agree_after_every_step_of_random_virtual_traffic() {
    const MAX_BYTES: u64 = 700_000;
    const MAX_IMAGES: usize = 5;
    let payloads = payloads();
    let mut dropped_for_budget = 0u32;

    for seed in 1..=12u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut gate = gate(GateLimits {
            max_virtual_bytes: MAX_BYTES,
            max_virtual_images: MAX_IMAGES as u32,
            ..limits()
        });
        let mut store = VirtualImages::default();
        let mut held: HashMap<u32, u64> = HashMap::new();

        for step in 0..80 {
            let id = rng.below(8) as u32 + 1;
            let items = match rng.below(20) {
                0..=9 => {
                    let payload = rng.pick(&payloads);
                    let live: u64 = held.values().sum();
                    let after = live - held.get(&id).copied().unwrap_or(0) + payload.charge;
                    let count = held.len() + usize::from(!held.contains_key(&id));
                    let fits = after <= MAX_BYTES && count <= MAX_IMAGES;
                    let items = gate.admit_keyed(
                        vec![virtual_action(
                            id,
                            payload.format.clone(),
                            payload.size,
                            &payload.encoded,
                            false,
                        )],
                        geometry(),
                    );
                    let stored = virtual_ops(&items).iter().any(|op| is_store(op, id));
                    assert_eq!(
                        stored,
                        fits,
                        "seed {seed} step {step}: id {id} charge {} live {live} held {}",
                        payload.charge,
                        held.len()
                    );
                    if fits {
                        held.insert(id, payload.charge);
                    } else {
                        dropped_for_budget += 1;
                    }
                    items
                }
                10..=13 => {
                    let bytes = apc(&format!("a=p,U=1,i={id},c=4,r=3"), "");
                    let items = gate.admit_keyed(pairs(&bytes), geometry());
                    assert_eq!(
                        virtual_ops(&items).len(),
                        usize::from(held.contains_key(&id)),
                        "seed {seed} step {step}: place of {id}"
                    );
                    items
                }
                14..=17 => {
                    let kind = if rng.chance(50) { "i" } else { "I" };
                    let bytes = apc(&format!("a=d,d={kind},i={id},q=2"), "");
                    let items = gate.admit_keyed(pairs(&bytes), geometry());
                    assert_eq!(
                        virtual_ops(&items).len(),
                        usize::from(held.remove(&id).is_some()),
                        "seed {seed} step {step}: delete of {id}"
                    );
                    items
                }
                _ => {
                    held.clear();
                    gate.admit_keyed(pairs(&apc("a=d,d=A,q=2", "")), geometry())
                }
            };
            for op in into_virtual_ops(items) {
                store.apply(op);
            }

            let live: u64 = held.values().sum();
            assert_eq!(
                gate.virtual_live_bytes(),
                live,
                "seed {seed} step {step}: live bytes"
            );
            assert!(live <= MAX_BYTES && held.len() <= MAX_IMAGES);
            assert_eq!(store.len(), held.len(), "seed {seed} step {step}: count");
            for candidate in 1..=8 {
                assert_eq!(
                    store.get(candidate).is_some(),
                    held.contains_key(&candidate),
                    "seed {seed} step {step}: id {candidate}"
                );
            }
        }
    }

    assert!(
        dropped_for_budget > 20,
        "the traffic must press on the budget: {dropped_for_budget} drops"
    );
}
