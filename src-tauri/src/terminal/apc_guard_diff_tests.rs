use super::ApcGuard;
use vtparse::{CsiParam, VTActor, VTParser};

const CAP: usize = 8;
const CAN: u8 = 0x18;

#[derive(Default)]
struct Recorder {
    events: Vec<String>,
    apc_lens: Vec<usize>,
}

impl VTActor for Recorder {
    fn print(&mut self, b: char) {
        self.events.push(format!("print {b:?}"));
    }
    fn execute_c0_or_c1(&mut self, control: u8) {
        self.events.push(format!("exec {control:#x}"));
    }
    fn dcs_hook(&mut self, mode: u8, params: &[i64], intermediates: &[u8], ignored: bool) {
        self.events.push(format!(
            "hook {mode:#x} {params:?} {intermediates:?} {ignored}"
        ));
    }
    fn dcs_put(&mut self, byte: u8) {
        self.events.push(format!("put {byte:#x}"));
    }
    fn dcs_unhook(&mut self) {
        self.events.push("unhook".into());
    }
    fn esc_dispatch(&mut self, params: &[i64], intermediates: &[u8], ignored: bool, byte: u8) {
        self.events.push(format!(
            "esc {params:?} {intermediates:?} {ignored} {byte:#x}"
        ));
    }
    fn csi_dispatch(&mut self, params: &[CsiParam], truncated: bool, byte: u8) {
        self.events
            .push(format!("csi {params:?} {truncated} {byte:#x}"));
    }
    fn osc_dispatch(&mut self, params: &[&[u8]]) {
        self.events.push(format!("osc {params:?}"));
    }
    fn apc_dispatch(&mut self, data: Vec<u8>) {
        self.apc_lens.push(data.len());
    }
}

fn run(bytes: &[u8]) -> Recorder {
    let mut parser = VTParser::new();
    let mut actor = Recorder::default();
    parser.parse(bytes, &mut actor);
    actor
}

fn without_can(events: Vec<String>) -> Vec<String> {
    let can = format!("exec {CAN:#x}");
    events.into_iter().filter(|e| *e != can).collect()
}

struct XorShift(u64);

impl XorShift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn alphabet() -> Vec<u8> {
    let mut a = vec![
        0x1b, b'_', b'P', b']', b'X', b'^', b'[', b'\\', CAN, 0x1a, 0x07, 0x7f,
    ];
    a.extend(0x80..=0x9f);
    a.extend((0xa0..=0xff).filter(|b| !(0xc2..=0xf4).contains(b)));
    a.extend(b"abcAB01 ;?!\"");
    a
}

#[test]
fn the_guard_matches_a_vtparse_oracle_on_seeded_random_streams_split_at_random() {
    let alphabet = alphabet();
    let mut rng = XorShift(0x9e37_79b9_7f4a_7c15);
    let mut altered = 0;
    for _ in 0..20_000 {
        let mut input = Vec::new();
        while input.len() < 48 && rng.below(10) != 0 {
            if rng.below(3) == 0 {
                input.push(0x1b);
                input.push(b"_P]X^["[rng.below(6)]);
                let run = rng.below(14);
                input.extend((0..run).map(|_| b"abcAB01 ;?!\""[rng.below(12)]));
            } else {
                input.push(alphabet[rng.below(alphabet.len())]);
            }
        }
        input.extend_from_slice(b"\x1b\\");

        let mut guard = ApcGuard::with_cap(CAP);
        let mut out = Vec::new();
        let mut rest = input.as_slice();
        while !rest.is_empty() {
            let take = (rng.below(rest.len()) + 1).min(rest.len());
            out.extend_from_slice(&guard.guard(&rest[..take]));
            rest = &rest[take..];
        }

        let raw = run(&input);
        let cut = run(&out);

        assert!(
            cut.apc_lens.iter().all(|&l| l <= CAP),
            "a payload over the cap reached the parser for input {input:02x?}"
        );
        if raw.apc_lens.iter().all(|&l| l <= CAP) {
            assert_eq!(out, input, "the guard altered a harmless input");
        } else {
            altered += 1;
        }
        assert_eq!(
            without_can(cut.events),
            without_can(raw.events),
            "non-APC events differ for input {input:02x?}"
        );
    }
    assert!(altered > 50, "only {altered} streams exercised the cut");
}
