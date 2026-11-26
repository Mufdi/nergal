use super::{KittyKeyReader, KittyKeys, KittyRecord, pair};
use std::collections::VecDeque;
use termwiz::escape::Action;
use termwiz::escape::parser::Parser;

const PROBE: &[u8] = b"\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\";
const CC_FIRST_CHUNK: &[u8] = b"\x1b_Ga=T,U=1,q=2,f=32,s=20,v=40,i=42,c=2,r=2,m=1;AAAA\x1b\\";
const CC_MIDDLE_CHUNK: &[u8] = b"\x1b_Gm=1,q=2;AAAA\x1b\\";
const CC_LAST_CHUNK: &[u8] = b"\x1b_Gm=0,q=2;AAAA\x1b\\";
const CC_DELETE: &[u8] = b"\x1b_Ga=d,d=I,i=42,q=2\x1b\\";

fn flags(keys: KittyKeys) -> (bool, bool) {
    (keys.unicode_placeholder, keys.reply_allowed)
}

fn kitty_flags(pairs: &[(Action, KittyKeys)]) -> Vec<(bool, bool)> {
    pairs
        .iter()
        .filter(|(action, _)| matches!(action, Action::KittyImage(_)))
        .map(|(_, keys)| flags(*keys))
        .collect()
}

fn run_reads(reads: &[&[u8]]) -> Vec<(bool, bool)> {
    let mut parser = Parser::new();
    let mut reader = KittyKeyReader::new();
    let mut out = Vec::new();
    for read in reads {
        let actions = parser.parse_as_vec(read);
        let records = reader.feed(read);
        out.extend(kitty_flags(&pair(actions, records)));
    }
    out
}

fn records(bytes: &[u8]) -> VecDeque<KittyRecord> {
    KittyKeyReader::new().feed(bytes)
}

fn actions(bytes: &[u8]) -> Vec<Action> {
    Parser::new().parse_as_vec(bytes)
}

fn corpus() -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"plain text \x1b[31mred\x1b[0m \x1b]0;a title\x07");
    bytes.extend_from_slice(b"\x1bPq\"1;1;4;6#0;2;100;0;0!4~\x1b\\");
    bytes.extend_from_slice(b"\x1b_Xhello\x1b\\");
    bytes.extend_from_slice(b"\x1b_Ga=t,q=9\x1b\\");
    bytes.extend_from_slice(PROBE);
    bytes.extend_from_slice(CC_FIRST_CHUNK);
    bytes.extend_from_slice(CC_MIDDLE_CHUNK);
    bytes.extend_from_slice(CC_LAST_CHUNK);
    bytes.extend_from_slice(CC_DELETE);
    bytes
}

// Per kitty action in `corpus()`: probe (no q), the U=1 head, two continuations, the delete.
const CORPUS_FLAGS: [(bool, bool); 5] = [
    (false, true),
    (true, false),
    (false, false),
    (false, false),
    (false, false),
];

#[test]
fn claude_codes_first_chunk_reads_u_and_quiet() {
    assert_eq!(run_reads(&[CC_FIRST_CHUNK]), vec![(true, false)]);
}

#[test]
fn reply_is_allowed_only_for_q_absent_or_zero() {
    let cases: [(&str, (bool, bool)); 4] = [
        ("a=q,i=31,s=1,v=1,t=d,f=24", (false, true)),
        ("a=q,i=31,s=1,v=1,t=d,f=24,q=0", (false, true)),
        ("a=q,i=31,s=1,v=1,t=d,f=24,q=1", (false, false)),
        ("a=q,i=31,s=1,v=1,t=d,f=24,q=2", (false, false)),
    ];
    for (keys, expected) in cases {
        let bytes = format!("\x1b_G{keys};AAAA\x1b\\").into_bytes();
        assert_eq!(run_reads(&[&bytes]), vec![expected], "{keys}");
    }
}

#[test]
fn default_keys_forbid_replies_and_have_no_u() {
    assert_eq!(flags(KittyKeys::default()), (false, false));
}

#[test]
fn a_repeated_key_keeps_its_last_value() {
    let cases: [(&str, bool); 2] = [("U=0,U=1", true), ("U=1,U=0", false)];
    for (keys, expected) in cases {
        let bytes =
            format!("\x1b_Ga=T,{keys},q=2,f=32,s=1,v=1,i=42,c=1,r=1;AAAAAA==\x1b\\").into_bytes();
        assert_eq!(run_reads(&[&bytes]), vec![(expected, false)], "{keys}");
    }
}

#[test]
fn the_corpus_pairs_every_kitty_action_in_one_read() {
    let bytes = corpus();
    assert_eq!(run_reads(&[&bytes]), CORPUS_FLAGS.to_vec());
}

#[test]
fn records_stay_aligned_when_the_corpus_is_split_at_any_byte() {
    let bytes = corpus();
    for at in 1..bytes.len() {
        let (head, tail) = bytes.split_at(at);
        assert_eq!(
            run_reads(&[head, tail]),
            CORPUS_FLAGS.to_vec(),
            "split at {at}"
        );
    }
}

#[test]
fn records_stay_aligned_when_the_corpus_arrives_one_byte_at_a_time() {
    let bytes = corpus();
    let reads: Vec<&[u8]> = bytes.chunks(1).collect();
    assert_eq!(run_reads(&reads), CORPUS_FLAGS.to_vec());
}

#[test]
fn a_record_for_a_different_image_gives_default_keys_to_it_and_every_later_action() {
    let probe_without_q = b"\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\";
    let other_probe = b"\x1b_Gi=32,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\";
    let mut read = probe_without_q.to_vec();
    read.extend_from_slice(CC_FIRST_CHUNK);
    let mut skewed = records(other_probe);
    skewed.extend(records(CC_FIRST_CHUNK));

    let paired = pair(actions(&read), skewed);

    assert_eq!(kitty_flags(&paired), vec![(false, false), (false, false)]);
}

#[test]
fn an_action_with_no_record_left_gets_default_keys() {
    let mut read = PROBE.to_vec();
    read.extend_from_slice(CC_FIRST_CHUNK);

    let paired = pair(actions(&read), records(PROBE));

    assert_eq!(kitty_flags(&paired), vec![(false, true), (false, false)]);
}

#[test]
fn extra_records_are_dropped_without_touching_the_paired_actions() {
    let mut recs = records(PROBE);
    recs.extend(records(CC_FIRST_CHUNK));

    let paired = pair(actions(PROBE), recs);

    assert_eq!(kitty_flags(&paired), vec![(false, true)]);
}

#[test]
fn tmux_control_mode_never_allows_a_reply() {
    let mut bytes = b"\x1bP1000p".to_vec();
    bytes.extend_from_slice(b"%garbage line\n%begin 1 2\n");
    bytes.extend_from_slice(b"\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24,q=2;AAAA\x1b\\");

    let replies: Vec<(bool, bool)> = run_reads(&[&bytes])
        .into_iter()
        .filter(|(_, reply_allowed)| *reply_allowed)
        .collect();

    assert_eq!(replies, Vec::new());
}
