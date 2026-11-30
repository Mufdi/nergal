// Red tests for FRI-633 (incremental transcript cost scan). Assumed API, all in `cost.rs`:
//   scan_transcript(&Path) -> TranscriptScan        path-keyed cache, reads only appended bytes
//   ScanState { offset, identity, summary, last_effort }   (Default)
//   scan_from<R: Read + Seek>(&mut R, &mut ScanState)      seeks to state.offset, commits per block,
//                                                          keeps the last committed state on a read error
//   needs_parse(&[u8]) -> bool                      line contains `usage` or `effort`
//   file_identity(&Metadata) -> Option<u64>         inode on unix, None elsewhere
//   cached_offset(&Path) -> Option<u64>, cache_len() -> usize   #[cfg(test)] accessors
//   SCAN_BLOCK_BYTES = 1 MiB, MAX_CACHED_TRANSCRIPTS = 64
// `full_scan_reference` lives here, not in cost.rs, so the Builder cannot edit the oracle.
use super::*;
use std::io::{Cursor, SeekFrom, Write};
use std::path::PathBuf;

fn full_scan_reference(path: &Path) -> TranscriptScan {
    let mut summary = CostSummary::default();
    let mut last_effort = None;
    let Ok(file) = File::open(path) else {
        return TranscriptScan {
            cost: summary,
            last_effort,
        };
    };
    for line in BufReader::new(file).lines() {
        let Ok(line) = line else { continue };
        let Ok(entry) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        if let Some(effort) = assistant_effort(&entry) {
            last_effort = Some(effort);
        }
        let Some(usage) = entry.get("message").and_then(|m| m.get("usage")) else {
            continue;
        };
        summary.input_tokens += usage
            .get("input_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        summary.output_tokens += usage
            .get("output_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        summary.cache_read_tokens += usage
            .get("cache_read_input_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        summary.cache_write_tokens += usage
            .get("cache_creation_input_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
    }
    TranscriptScan {
        cost: summary.with_cost(),
        last_effort,
    }
}

fn assert_scan_eq(got: &TranscriptScan, want: &TranscriptScan) {
    assert_eq!(got.cost.input_tokens, want.cost.input_tokens, "input");
    assert_eq!(got.cost.output_tokens, want.cost.output_tokens, "output");
    assert_eq!(
        got.cost.cache_read_tokens, want.cost.cache_read_tokens,
        "cache read"
    );
    assert_eq!(
        got.cost.cache_write_tokens, want.cost.cache_write_tokens,
        "cache write"
    );
    assert!((got.cost.total_usd - want.cost.total_usd).abs() < 1e-12);
    assert_eq!(got.last_effort, want.last_effort, "effort");
}

fn assert_matches_reference(path: &Path) -> TranscriptScan {
    let got = scan_transcript(path);
    assert_scan_eq(&got, &full_scan_reference(path));
    got
}

fn usage_line(input: u64) -> String {
    format!(
        r#"{{"type":"assistant","message":{{"usage":{{"input_tokens":{input},"output_tokens":1}}}}}}"#
    )
}

fn effort_usage_line(input: u64, effort: &str) -> String {
    format!(
        r#"{{"type":"assistant","effort":"{effort}","message":{{"usage":{{"input_tokens":{input},"output_tokens":1}}}}}}"#
    )
}

fn padded_usage_line(input: u64, pad: usize) -> String {
    format!(
        r#"{{"type":"assistant","message":{{"usage":{{"input_tokens":{input},"output_tokens":1}},"pad":"{}"}}}}"#,
        "x".repeat(pad)
    )
}

fn fixed_len_usage_line(input: u64, len_without_newline: usize) -> String {
    let base = padded_usage_line(input, 0).len();
    padded_usage_line(input, len_without_newline - base)
}

fn temp_path() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("transcript.jsonl");
    (dir, path)
}

fn write_lines(path: &Path, lines: &[String]) {
    let mut body = lines.join("\n");
    body.push('\n');
    std::fs::write(path, body).unwrap();
}

fn append(path: &Path, bytes: &[u8]) {
    let mut f = std::fs::OpenOptions::new().append(true).open(path).unwrap();
    f.write_all(bytes).unwrap();
}

fn file_len(path: &Path) -> u64 {
    std::fs::metadata(path).unwrap().len()
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn random_line(rng: &mut Rng) -> String {
    let tokens = rng.below(500);
    match rng.below(7) {
        0 => usage_line(tokens),
        1 => effort_usage_line(tokens, ["low", "high", "xhigh"][rng.below(3) as usize]),
        2 => r#"{"type":"assistant","effort":"medium"}"#.to_string(),
        3 => r#"{"type":"user","effort":"xhigh","message":{"role":"user"}}"#.to_string(),
        4 => format!(
            r#"{{"type":"api-request","body":"{}"}}"#,
            "b".repeat(rng.below(3000) as usize)
        ),
        5 => format!("garbage-{tokens}"),
        _ => padded_usage_line(tokens, rng.below(4000) as usize),
    }
}

fn random_content(seed: u64, min_bytes: usize) -> Vec<u8> {
    let mut rng = Rng(seed);
    let mut out = Vec::new();
    while out.len() < min_bytes {
        out.extend_from_slice(random_line(&mut rng).as_bytes());
        out.push(b'\n');
    }
    out
}

fn expected_offset(prefix: &[u8]) -> u64 {
    let Some(last_nl) = prefix.iter().rposition(|b| *b == b'\n') else {
        return consumed_tail(prefix, 0);
    };
    consumed_tail(&prefix[last_nl + 1..], last_nl as u64 + 1)
}

fn consumed_tail(rest: &[u8], base: u64) -> u64 {
    let text = String::from_utf8_lossy(rest);
    let carries = text.contains("usage") || text.contains("effort");
    let is_object = serde_json::from_slice::<serde_json::Value>(rest)
        .map(|v| v.is_object())
        .unwrap_or(false);
    if carries && is_object {
        base + rest.len() as u64
    } else {
        base
    }
}

#[test]
fn incremental_scan_equals_full_scan_and_reads_only_the_tail() {
    let (_dir, path) = temp_path();
    write_lines(&path, &[usage_line(100), usage_line(100), usage_line(100)]);
    let first = scan_transcript(&path);
    assert_eq!(first.cost.input_tokens, 300);
    assert_eq!(cached_offset(&path), Some(file_len(&path)));

    append(
        &path,
        format!("{}\n{}\n", usage_line(100), usage_line(100)).as_bytes(),
    );
    let second = assert_matches_reference(&path);
    assert_eq!(second.cost.input_tokens, 500);
    assert_eq!(cached_offset(&path), Some(file_len(&path)));
}

#[test]
fn second_scan_ignores_bytes_before_the_offset() {
    let (_dir, path) = temp_path();
    write_lines(&path, &[usage_line(100), usage_line(100)]);
    assert_eq!(scan_transcript(&path).cost.input_tokens, 200);

    let rewritten = usage_line(900);
    assert_eq!(rewritten.len(), usage_line(100).len());
    let mut f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    f.seek(SeekFrom::Start(0)).unwrap();
    f.write_all(rewritten.as_bytes()).unwrap();
    drop(f);
    append(&path, format!("{}\n", usage_line(100)).as_bytes());

    let got = scan_transcript(&path);
    assert_eq!(got.cost.input_tokens, 300);
    assert_eq!(full_scan_reference(&path).cost.input_tokens, 1100);
    assert_eq!(cached_offset(&path), Some(file_len(&path)));
}

#[test]
fn effort_survives_an_append_without_effort() {
    let (_dir, path) = temp_path();
    write_lines(&path, &[effort_usage_line(10, "high")]);
    assert_eq!(scan_transcript(&path).last_effort.as_deref(), Some("high"));

    append(&path, format!("{}\n", usage_line(5)).as_bytes());
    let got = assert_matches_reference(&path);
    assert_eq!(got.last_effort.as_deref(), Some("high"));
    assert_eq!(got.cost.input_tokens, 15);
    assert_eq!(cached_offset(&path), Some(file_len(&path)));
}

#[test]
fn shrunk_file_resets_to_zero() {
    let (_dir, path) = temp_path();
    let hundred: Vec<String> = (0..100).map(|_| fixed_len_usage_line(1, 99)).collect();
    write_lines(&path, &hundred);
    assert_eq!(file_len(&path), 10_000);
    assert_eq!(scan_transcript(&path).cost.input_tokens, 100);

    let forty: Vec<String> = (0..40).map(|_| fixed_len_usage_line(3, 99)).collect();
    write_lines(&path, &forty);
    assert_eq!(file_len(&path), 4_000);
    let got = assert_matches_reference(&path);
    assert_eq!(got.cost.input_tokens, 120);
    assert_eq!(cached_offset(&path), Some(4_000));
}

#[cfg(unix)]
#[test]
fn replaced_file_with_a_new_inode_resets_to_zero() {
    use std::os::unix::fs::MetadataExt;

    let (dir, path) = temp_path();
    let forty: Vec<String> = (0..40).map(|_| fixed_len_usage_line(1, 99)).collect();
    write_lines(&path, &forty);
    let old_inode = std::fs::metadata(&path).unwrap().ino();
    assert_eq!(scan_transcript(&path).cost.input_tokens, 40);
    assert_eq!(cached_offset(&path), Some(4_000));

    let replacement = dir.path().join("replacement.jsonl");
    let sixty: Vec<String> = (0..60).map(|_| fixed_len_usage_line(2, 99)).collect();
    write_lines(&replacement, &sixty);
    std::fs::rename(&replacement, &path).unwrap();
    assert_ne!(std::fs::metadata(&path).unwrap().ino(), old_inode);
    assert_eq!(file_len(&path), 6_000);

    let got = assert_matches_reference(&path);
    assert_eq!(got.cost.input_tokens, 120);
    assert_eq!(cached_offset(&path), Some(6_000));
}

#[cfg(not(unix))]
#[test]
fn shorter_replacement_resets_by_length_alone() {
    let (dir, path) = temp_path();
    let sixty: Vec<String> = (0..60).map(|_| fixed_len_usage_line(1, 99)).collect();
    write_lines(&path, &sixty);
    assert_eq!(scan_transcript(&path).cost.input_tokens, 60);

    let replacement = dir.path().join("replacement.jsonl");
    let forty: Vec<String> = (0..40).map(|_| fixed_len_usage_line(2, 99)).collect();
    write_lines(&replacement, &forty);
    std::fs::rename(&replacement, &path).unwrap();

    let got = assert_matches_reference(&path);
    assert_eq!(got.cost.input_tokens, 80);
    assert_eq!(cached_offset(&path), Some(4_000));
}

#[test]
fn file_identity_is_the_inode_on_unix_and_absent_elsewhere() {
    let (_dir, path) = temp_path();
    std::fs::write(&path, b"x").unwrap();
    let meta = std::fs::metadata(&path).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(file_identity(&meta), Some(meta.ino()));
    }
    #[cfg(not(unix))]
    assert_eq!(file_identity(&meta), None);
}

#[test]
fn final_record_without_a_newline_counts() {
    let (_dir, path) = temp_path();
    let body = format!("{}\n{}", usage_line(100), usage_line(7));
    std::fs::write(&path, &body).unwrap();
    let got = assert_matches_reference(&path);
    assert_eq!(got.cost.input_tokens, 107);
    assert_eq!(cached_offset(&path), Some(body.len() as u64));
}

#[test]
fn truncated_trailing_line_is_not_consumed_and_counts_once_when_completed() {
    let (_dir, path) = temp_path();
    write_lines(&path, &[usage_line(100)]);
    let complete_len = file_len(&path);
    assert_eq!(scan_transcript(&path).cost.input_tokens, 100);

    let second = usage_line(40);
    let (head, tail) = second.split_at(second.len() / 2);
    append(&path, head.as_bytes());
    let partial = assert_matches_reference(&path);
    assert_eq!(partial.cost.input_tokens, 100);
    assert_eq!(cached_offset(&path), Some(complete_len));

    append(&path, format!("{tail}\n").as_bytes());
    let done = assert_matches_reference(&path);
    assert_eq!(done.cost.input_tokens, 140);
    assert_eq!(cached_offset(&path), Some(file_len(&path)));
}

#[test]
fn complete_unterminated_record_is_not_counted_twice_after_its_newline() {
    let (_dir, path) = temp_path();
    std::fs::write(&path, usage_line(100)).unwrap();
    assert_eq!(scan_transcript(&path).cost.input_tokens, 100);
    assert_eq!(cached_offset(&path), Some(file_len(&path)));

    append(&path, b"\n");
    let got = assert_matches_reference(&path);
    assert_eq!(got.cost.input_tokens, 100);
    assert_eq!(cached_offset(&path), Some(file_len(&path)));
}

#[test]
fn unterminated_object_without_usage_or_effort_is_not_consumed() {
    let (_dir, path) = temp_path();
    write_lines(&path, &[usage_line(100)]);
    let complete_len = file_len(&path);
    append(&path, br#"{"type":"user","message":{"role":"user"}}"#);

    let got = assert_matches_reference(&path);
    assert_eq!(got.cost.input_tokens, 100);
    assert_eq!(cached_offset(&path), Some(complete_len));
}

#[test]
fn single_usage_line_over_one_block_matches_reference() {
    let (_dir, path) = temp_path();
    let big = padded_usage_line(7, SCAN_BLOCK_BYTES + SCAN_BLOCK_BYTES / 2);
    write_lines(&path, &[usage_line(1), big, usage_line(2)]);
    let got = assert_matches_reference(&path);
    assert_eq!(got.cost.input_tokens, 10);
    assert_eq!(cached_offset(&path), Some(file_len(&path)));
}

#[test]
fn invalid_utf8_line_is_skipped() {
    let (_dir, path) = temp_path();
    let mut body = format!("{}\n", usage_line(100)).into_bytes();
    body.extend_from_slice(b"\xff\xfe usage \xc3\x28\n");
    body.extend_from_slice(format!("{}\n", usage_line(50)).as_bytes());
    std::fs::write(&path, &body).unwrap();

    let got = assert_matches_reference(&path);
    assert_eq!(got.cost.input_tokens, 150);
    assert_eq!(cached_offset(&path), Some(body.len() as u64));
}

#[test]
fn line_rules_apply_together() {
    let (_dir, path) = temp_path();
    let mut body = format!("{}\n", usage_line(100)).into_bytes();
    body.extend_from_slice(b"\xff\xfe usage\n");
    body.extend_from_slice(usage_line(25).as_bytes());
    std::fs::write(&path, &body).unwrap();

    let got = assert_matches_reference(&path);
    assert_eq!(got.cost.input_tokens, 125);
    assert_eq!(cached_offset(&path), Some(body.len() as u64));
}

struct FailAfter {
    inner: Cursor<Vec<u8>>,
    allowed: usize,
}

impl Read for FailAfter {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.allowed == 0 {
            return Err(std::io::Error::other("injected read failure"));
        }
        let cap = buf.len().min(self.allowed);
        let n = self.inner.read(&mut buf[..cap])?;
        self.allowed -= n;
        Ok(n)
    }
}

impl Seek for FailAfter {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(pos)
    }
}

#[test]
fn read_error_after_block_one_keeps_the_last_committed_state_and_resumes() {
    const LINE: usize = 1_000;
    let lines: Vec<String> = (0..1_100)
        .map(|_| fixed_len_usage_line(1, LINE - 1))
        .collect();
    let mut data = lines.join("\n").into_bytes();
    data.push(b'\n');
    let straddling = SCAN_BLOCK_BYTES / LINE;
    assert!((straddling + 1) * LINE > SCAN_BLOCK_BYTES);
    let committed = (straddling * LINE) as u64;

    let mut state = ScanState::default();
    let mut reader = FailAfter {
        inner: Cursor::new(data.clone()),
        allowed: SCAN_BLOCK_BYTES,
    };
    scan_from(&mut reader, &mut state);
    assert_eq!(state.offset, committed);
    assert_eq!(state.summary.input_tokens, straddling as u64);

    scan_from(&mut Cursor::new(data.clone()), &mut state);
    assert_eq!(state.offset, data.len() as u64);
    assert_eq!(state.summary.input_tokens, 1_100);

    let (_dir, path) = temp_path();
    std::fs::write(&path, &data).unwrap();
    let want = full_scan_reference(&path);
    assert_eq!(state.summary.input_tokens, want.cost.input_tokens);
    assert_eq!(state.summary.output_tokens, want.cost.output_tokens);
}

#[test]
fn read_error_on_the_first_read_leaves_the_state_untouched() {
    let data = format!("{}\n", usage_line(9)).into_bytes();
    let mut state = ScanState::default();
    let mut reader = FailAfter {
        inner: Cursor::new(data.clone()),
        allowed: 0,
    };
    scan_from(&mut reader, &mut state);
    assert_eq!(state.offset, 0);
    assert_eq!(state.summary.input_tokens, 0);

    scan_from(&mut Cursor::new(data.clone()), &mut state);
    assert_eq!(state.offset, data.len() as u64);
    assert_eq!(state.summary.input_tokens, 9);
}

#[test]
fn needs_parse_accepts_usage_and_effort_and_rejects_api_requests() {
    assert!(needs_parse(usage_line(1).as_bytes()));
    assert!(needs_parse(br#"{"type":"assistant","effort":"high"}"#));
    assert!(!needs_parse(
        br#"{"type":"api-request","body":{"model":"x","messages":[]}}"#
    ));
    assert!(!needs_parse(b""));
}

#[test]
fn multi_block_file_matches_reference_through_both_entry_points() {
    let (_dir, path) = temp_path();
    let data = random_content(0x5EED_0001, 3 * SCAN_BLOCK_BYTES + 12_345);
    std::fs::write(&path, &data).unwrap();

    let got = assert_matches_reference(&path);
    assert_eq!(cached_offset(&path), Some(data.len() as u64));

    let mut state = ScanState::default();
    scan_from(&mut Cursor::new(data.clone()), &mut state);
    assert_eq!(state.offset, data.len() as u64);
    assert_eq!(state.summary.input_tokens, got.cost.input_tokens);
    assert_eq!(state.summary.output_tokens, got.cost.output_tokens);
    assert_eq!(state.last_effort, got.last_effort);
}

#[test]
fn random_growth_matches_reference_and_offset_at_every_step() {
    let (_dir, path) = temp_path();
    std::fs::write(&path, b"").unwrap();
    let content = random_content(0xC0FF_EE11, 150_000);
    let mut rng = Rng(0xABCD_1234);
    let mut written = 0usize;
    while written < content.len() {
        let step = (1 + rng.below(4_000) as usize).min(content.len() - written);
        append(&path, &content[written..written + step]);
        written += step;

        assert_matches_reference(&path);
        assert_eq!(
            cached_offset(&path),
            Some(expected_offset(&content[..written])),
            "after {written} bytes"
        );
    }
}

#[test]
fn cache_evicts_the_oldest_touched_beyond_the_cap() {
    let cache = ScanCache::new(MAX_CACHED_TRANSCRIPTS);
    let dir = tempfile::tempdir().unwrap();
    let paths: Vec<PathBuf> = (0..MAX_CACHED_TRANSCRIPTS + 6)
        .map(|i| {
            let p = dir.path().join(format!("t{i}.jsonl"));
            write_lines(&p, &[usage_line(i as u64 + 1)]);
            p
        })
        .collect();
    for p in &paths {
        cache.scan(p);
    }

    assert_eq!(cache.len(), MAX_CACHED_TRANSCRIPTS);
    let last = paths.last().unwrap();
    assert_eq!(cache.cached_offset(last), Some(file_len(last)));
    assert_eq!(cache.cached_offset(&paths[0]), None);

    let got = cache.scan(&paths[0]);
    assert_scan_eq(&got, &full_scan_reference(&paths[0]));
    assert_eq!(got.cost.input_tokens, 1);
    assert_eq!(cache.cached_offset(&paths[0]), Some(file_len(&paths[0])));
}

#[test]
fn missing_file_after_a_scan_yields_an_empty_scan_and_drops_the_entry() {
    let (_dir, path) = temp_path();
    write_lines(&path, &[effort_usage_line(10, "high")]);
    assert_eq!(scan_transcript(&path).cost.input_tokens, 10);
    assert_eq!(cached_offset(&path), Some(file_len(&path)));

    std::fs::remove_file(&path).unwrap();
    let got = scan_transcript(&path);
    assert_eq!(got.cost.input_tokens, 0);
    assert_eq!(got.cost.total_usd, 0.0);
    assert_eq!(got.last_effort, None);
    assert_eq!(cached_offset(&path), None);
}
