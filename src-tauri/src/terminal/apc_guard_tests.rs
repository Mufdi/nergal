use super::{APC_BODY_CAP, ApcGuard};
use std::borrow::Cow;
use vtparse::{CsiParam, VTActor, VTParser};

const CAP: usize = 64;
const CAN: u8 = 0x18;
const ORACLE_CAP: usize = 16;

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

fn guarded(cap: usize, bytes: &[u8]) -> Vec<u8> {
    ApcGuard::with_cap(cap).guard(bytes).into_owned()
}

fn apc_open(prefix: &[u8]) -> Vec<u8> {
    [b"\x1b".as_slice(), prefix, b"_"].concat()
}

#[test]
fn the_default_cap_is_96_mib() {
    assert_eq!(APC_BODY_CAP, 100_663_296);
}

#[test]
fn an_oversized_apc_is_cut_with_one_can_and_the_tail_is_dropped() {
    let input = [apc_open(b""), vec![b'A'; 100], b"\x1b\\".to_vec()].concat();

    let out = guarded(CAP, &input);

    let expected = [
        apc_open(b""),
        vec![b'A'; CAP],
        vec![CAN],
        b"\x1b\\".to_vec(),
    ]
    .concat();
    assert_eq!(out, expected);
}

#[test]
fn bytes_a0_to_ff_neither_count_toward_the_cap_nor_survive_the_cut() {
    let uncounted = [
        apc_open(b""),
        vec![0xa5; 500],
        vec![b'A'; CAP],
        b"\x1b\\".to_vec(),
    ]
    .concat();
    assert_eq!(guarded(CAP, &uncounted), uncounted);

    let cut = [
        apc_open(b""),
        vec![b'A'; CAP + 1],
        vec![0xa5; 10],
        b"BB".to_vec(),
        b"\x1b\\".to_vec(),
    ]
    .concat();
    let expected = [
        apc_open(b""),
        vec![b'A'; CAP],
        vec![CAN],
        b"\x1b\\".to_vec(),
    ]
    .concat();
    assert_eq!(guarded(CAP, &cut), expected);
}

#[test]
fn a_body_at_or_under_the_cap_passes_byte_for_byte_and_borrowed() {
    for body_len in [0, 1, CAP - 1, CAP] {
        let input = [apc_open(b""), vec![b'A'; body_len], b"\x1b\\ text".to_vec()].concat();
        let mut guard = ApcGuard::with_cap(CAP);

        let out = guard.guard(&input);

        assert!(
            matches!(out, Cow::Borrowed(_)),
            "body of {body_len} bytes was copied"
        );
        assert_eq!(&*out, input.as_slice(), "body of {body_len} bytes changed");
    }
}

#[test]
fn bytes_outside_an_apc_are_never_counted() {
    let inputs: [Vec<u8>; 3] = [
        vec![b'x'; CAP * 4],
        [b"\x1b]0;".to_vec(), vec![b'T'; CAP * 4], b"\x07".to_vec()].concat(),
        [b"\x1b[".to_vec(), vec![b'1'; CAP * 4], b"m".to_vec()].concat(),
    ];
    for input in inputs {
        assert_eq!(guarded(CAP, &input), input);
    }
}

#[test]
fn the_count_carries_across_reads_split_at_every_byte_position() {
    let input = [apc_open(b""), vec![b'A'; 150], b"\x1b\\after".to_vec()].concat();
    let whole = guarded(CAP, &input);
    assert_eq!(whole.iter().filter(|&&b| b == CAN).count(), 1);

    for split in 0..=input.len() {
        let mut guard = ApcGuard::with_cap(CAP);
        let mut out = guard.guard(&input[..split]).into_owned();
        out.extend_from_slice(&guard.guard(&input[split..]));
        assert_eq!(out, whole, "split at {split}");
    }
}

#[test]
fn a_cut_lands_on_the_eleventh_byte_when_ten_were_left_in_an_earlier_read() {
    let mut guard = ApcGuard::with_cap(CAP);
    let first = [apc_open(b""), vec![b'A'; CAP - 10]].concat();
    assert_eq!(&*guard.guard(&first), first.as_slice());

    let out = guard.guard(&[b'B'; 20]).into_owned();

    assert_eq!(out, [vec![b'B'; 10], vec![CAN]].concat());
}

#[test]
fn a_dropping_state_survives_a_read_that_ends_right_after_the_can() {
    let mut guard = ApcGuard::with_cap(CAP);
    let first = [apc_open(b""), vec![b'A'; CAP + 1]].concat();
    assert_eq!(guard.guard(&first).last(), Some(&CAN));

    assert_eq!(guard.guard(&[b'B'; 30]).into_owned(), Vec::<u8>::new());
    assert_eq!(guard.guard(b"\x1b\\ok").into_owned(), b"\x1b\\ok".to_vec());
}

#[test]
fn every_byte_that_ends_an_apc_is_forwarded_after_the_cut_and_text_after_it_passes() {
    for ender in [0x1b_u8, 0x18, 0x1a, 0x80, 0x9c, 0x9f] {
        let input = [
            apc_open(b""),
            vec![b'A'; CAP + 20],
            vec![ender],
            b"text".to_vec(),
        ]
        .concat();

        let out = guarded(CAP, &input);

        let expected = [
            apc_open(b""),
            vec![b'A'; CAP],
            vec![CAN, ender],
            b"text".to_vec(),
        ]
        .concat();
        assert_eq!(out, expected, "ender {ender:#04x}");
    }
}

#[test]
fn a_new_apc_after_the_cut_counts_from_zero() {
    let cut = [apc_open(b""), vec![b'A'; CAP + 30], b"\x1b\\".to_vec()].concat();
    let next = [apc_open(b""), vec![b'B'; CAP - 4], b"\x1b\\".to_vec()].concat();
    let input = [cut, next.clone()].concat();

    let out = guarded(CAP, &input);

    assert!(out.ends_with(&next), "the second APC was altered");
}

#[test]
fn bytes_the_escape_state_keeps_do_not_stop_an_apc_from_opening() {
    for prefix in [
        vec![0x00],
        vec![0x17],
        vec![0x19],
        vec![0x1c],
        vec![0xff],
        vec![0x7f],
        vec![0xa5],
        vec![0x1b],
        vec![0x00, 0xff, 0x7f],
    ] {
        let input = [apc_open(&prefix), vec![b'A'; CAP + 5], b"\x1b\\".to_vec()].concat();

        let out = guarded(CAP, &input);

        let expected = [
            apc_open(&prefix),
            vec![b'A'; CAP],
            vec![CAN],
            b"\x1b\\".to_vec(),
        ]
        .concat();
        assert_eq!(out, expected, "prefix {prefix:02x?}");
    }
}

#[test]
fn a_cut_leaves_the_parser_with_a_payload_of_exactly_the_cap() {
    for prefix in [vec![0xff_u8], vec![0x7f], vec![0xa5]] {
        let input = [apc_open(&prefix), vec![b'A'; 40], b"\x1b\\".to_vec()].concat();

        let out = guarded(ORACLE_CAP, &input);

        assert_eq!(
            dispatched_lens(&out),
            vec![ORACLE_CAP],
            "prefix {prefix:02x?}"
        );
        let expected = [
            apc_open(&prefix),
            vec![b'A'; ORACLE_CAP],
            vec![CAN],
            b"\x1b\\".to_vec(),
        ]
        .concat();
        assert_eq!(out, expected, "prefix {prefix:02x?}");
    }
}

struct Lcg(u64);

impl Lcg {
    fn next_byte(&mut self) -> u8 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as u8
    }
}

fn prefixes() -> Vec<Vec<u8>> {
    const INTERESTING: [u8; 12] = [
        0x00, 0x17, 0x18, 0x1a, 0x1b, 0x20, 0x5f, 0x7f, 0x80, 0x9c, 0xa0, 0xff,
    ];
    let mut out = vec![Vec::new()];
    let mut layer = vec![Vec::new()];
    for _ in 0..3 {
        layer = layer
            .iter()
            .flat_map(|stem: &Vec<u8>| {
                INTERESTING
                    .iter()
                    .map(move |&b| [stem.as_slice(), &[b]].concat())
            })
            .collect();
        out.extend(layer.iter().cloned());
    }
    let mut rng = Lcg(0x5eed);
    for n in 0..3000 {
        let len = n % 4;
        out.push((0..len).map(|_| rng.next_byte()).collect());
    }
    out
}

#[test]
fn the_guard_matches_a_vtparse_oracle_on_every_generated_prefix() {
    let bodies: [Vec<u8>; 3] = [
        vec![b'A'; 40],
        vec![b'A'; 10],
        [vec![b'A'; 8], vec![0xa5; 20], vec![b'B'; 8]].concat(),
    ];
    let tails: [&[u8]; 2] = [b"", b"tail text"];
    let mut checked = 0;
    for prefix in prefixes() {
        for body in &bodies {
            for tail in tails {
                let input = [b"\x1b".as_slice(), &prefix, b"_", body, tail, b"\x1b\\"].concat();

                let out = guarded(ORACLE_CAP, &input);

                let longest = dispatched_lens(&out).into_iter().max().unwrap_or(0);
                assert!(
                    longest <= ORACLE_CAP,
                    "a {longest}-byte payload reached the parser for input {input:02x?}"
                );
                let lead_free = input[..input.len() - 1]
                    .iter()
                    .all(|b| !(0xc2..=0xf4).contains(b));
                let raw_longest = dispatched_lens(&input).into_iter().max().unwrap_or(0);
                if lead_free && raw_longest <= ORACLE_CAP {
                    assert_eq!(out, input, "the guard altered a harmless input");
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 20_000, "only {checked} inputs generated");
}
