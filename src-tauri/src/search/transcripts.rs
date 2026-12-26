//! Short, masked fragments of Claude Code conversations for `search.global`.
//!
//! Text leaves only through the allow list, then the mask, then the detector. No error message
//! of this module holds transcript text or a transcript path.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use anyhow::anyhow;
use regex::{Regex, RegexBuilder};
use serde::de::{IgnoredAny, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};

use crate::ctl::redact::bounded_label;

/// The ctl read drops everything at 60 seconds, so the search stops well before it.
const TIME_LIMIT: Duration = Duration::from_secs(45);
const FRAGMENT_CHARS: usize = 240;
const WITHHELD_REACH_CHARS: usize = 128;
const PER_CONVERSATION: usize = 3;
pub(crate) const DEFAULT_RESULTS: usize = 20;
pub(crate) const MAX_RESULTS: usize = 50;
const OWN_COMMAND: &str = "search.global";
const WINDOW_OFF: &str =
    "The history window is 0 (live sessions only), so only live conversations were searched.";

type Detector<'a> = &'a dyn Fn(&str) -> anyhow::Result<Vec<Range<usize>>>;

/// What Nergal knows about a conversation through one of its session rows.
pub(crate) struct LinkedSession {
    pub session_id: String,
    pub name: String,
    pub conversation: Option<String>,
    pub transcript: Option<PathBuf>,
    pub live: bool,
}

pub(crate) struct TranscriptRequest {
    pub root: PathBuf,
    pub text: String,
    pub case_sensitive: bool,
    pub titles_only: bool,
    pub max_results: usize,
    pub window_days: u64,
    /// `None` searches every project.
    pub projects: Option<Vec<PathBuf>>,
    pub sessions: Vec<LinkedSession>,
    /// Canonical roots that are never opened.
    pub denied: Vec<PathBuf>,
}

impl TranscriptRequest {
    pub(crate) fn new(root: PathBuf, text: &str) -> Self {
        Self {
            root,
            text: text.to_string(),
            case_sensitive: false,
            titles_only: false,
            max_results: DEFAULT_RESULTS,
            window_days: 7,
            projects: None,
            sessions: Vec::new(),
            denied: Vec::new(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    #[serde(rename = "type")]
    kind: Option<String>,
    uuid: Option<String>,
    timestamp: Option<String>,
    cwd: Option<String>,
    message: Option<Body>,
    is_meta: Option<bool>,
    is_sidechain: Option<bool>,
    is_compact_summary: Option<bool>,
    is_visible_in_transcript_only: Option<bool>,
    is_api_error_message: Option<bool>,
    origin: Option<Origin>,
    prompt_source: Option<String>,
    #[serde(default, deserialize_with = "present")]
    tool_use_result: bool,
}

fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    IgnoredAny::deserialize(deserializer).map(|_| true)
}

#[derive(Deserialize)]
struct Origin {
    kind: Option<String>,
}

#[derive(Deserialize)]
struct Body {
    content: Option<Content>,
}

enum Content {
    Text(String),
    Blocks(Vec<Block>),
}

/// Hand written because an untagged enum would buffer every tool result before it rejects it.
impl<'de> Deserialize<'de> for Content {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Either;
        impl<'de> Visitor<'de> for Either {
            type Value = Content;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a string or a list of blocks")
            }

            fn visit_str<E>(self, text: &str) -> Result<Content, E> {
                Ok(Content::Text(text.to_string()))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<Content, A::Error> {
                let mut blocks = Vec::new();
                while let Some(block) = list.next_element()? {
                    blocks.push(block);
                }
                Ok(Content::Blocks(blocks))
            }
        }
        deserializer.deserialize_any(Either)
    }
}

#[derive(Deserialize)]
struct Block {
    #[serde(rename = "type")]
    kind: Option<String>,
    text: Option<String>,
    name: Option<String>,
    input: Option<Input>,
}

#[derive(Deserialize)]
struct Input {
    command: Option<Value>,
}

fn section_name(tail: &str) -> Option<&'static str> {
    let tag = tail.strip_prefix('<')?;
    ["system-reminder", "pasted_content"]
        .into_iter()
        .find(|name| {
            tag.strip_prefix(name).is_some_and(|after| {
                after
                    .chars()
                    .next()
                    .is_none_or(|c| c == '>' || c.is_whitespace())
            })
        })
}

/// Cuts the sections that the harness injects, then drops a block that is itself a tag.
fn typed_text(block: &str) -> Option<String> {
    let mut kept = String::new();
    let mut rest = block;
    while let Some((at, name)) = rest
        .match_indices('<')
        .find_map(|(at, _)| Some((at, section_name(rest.get(at..)?)?)))
    {
        kept.push_str(rest.get(..at)?);
        let body = rest.get(at + name.len() + 1..)?;
        rest = body
            .split_once('>')
            .and_then(|(attributes, inside)| {
                let close = format!("</{name}{attributes}>");
                inside.split_once(close.as_str()).map(|(_, after)| after)
            })
            .unwrap_or("");
    }
    kept.push_str(rest);
    let tagged = kept
        .trim_start()
        .strip_prefix('<')
        .is_some_and(|tail| tail.starts_with(|c: char| c.is_ascii_alphabetic()));
    (!tagged && !kept.trim().is_empty()).then_some(kept)
}

fn joined<'a>(blocks: impl Iterator<Item = &'a str>) -> Option<String> {
    let text = blocks.filter_map(typed_text).collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(text)
}

fn text_blocks(blocks: &[Block]) -> impl Iterator<Item = &str> {
    blocks
        .iter()
        .filter(|b| b.kind.as_deref() == Some("text"))
        .filter_map(|b| b.text.as_deref())
}

/// The allow list: every message of a record that may be searched, with its role.
fn messages(record: &Record) -> Vec<(&'static str, String)> {
    let Some(content) = record.message.as_ref().and_then(|m| m.content.as_ref()) else {
        return Vec::new();
    };
    let marked = |flag: Option<bool>| flag == Some(true);
    if marked(record.is_meta) || marked(record.is_sidechain) {
        return Vec::new();
    }
    match record.kind.as_deref() {
        Some("user") => {
            let injected = record.tool_use_result
                || marked(record.is_compact_summary)
                || marked(record.is_visible_in_transcript_only)
                || record
                    .origin
                    .as_ref()
                    .and_then(|o| o.kind.as_deref())
                    .is_some_and(|kind| kind != "human")
                || record.prompt_source.as_deref() == Some("system");
            if injected {
                return Vec::new();
            }
            let text = match content {
                Content::Text(text) => joined(std::iter::once(text.as_str())),
                Content::Blocks(blocks) => joined(text_blocks(blocks)),
            };
            text.map(|t| ("user", t)).into_iter().collect()
        }
        Some("assistant") => {
            let Content::Blocks(blocks) = content else {
                return Vec::new();
            };
            if marked(record.is_api_error_message) {
                return Vec::new();
            }
            let commands = blocks
                .iter()
                .filter(|b| {
                    b.kind.as_deref() == Some("tool_use") && b.name.as_deref() == Some("Bash")
                })
                .filter_map(|b| b.input.as_ref()?.command.as_ref()?.as_str())
                .filter(|command| !command.contains(OWN_COMMAND))
                .map(|command| ("command", command.to_string()));
            joined(text_blocks(blocks))
                .map(|t| ("assistant", t))
                .into_iter()
                .chain(commands)
                .collect()
        }
        _ => Vec::new(),
    }
}

struct Matcher {
    whole: Regex,
    /// Each word of the query. Masking and the collapse of white space add no text but `***`,
    /// so a message without one of them cannot match and needs no mask.
    words: Vec<Regex>,
}

impl Matcher {
    fn new(needle: &str, case_sensitive: bool) -> anyhow::Result<Self> {
        let literal = |text: &str| {
            RegexBuilder::new(&regex::escape(text))
                .case_insensitive(!case_sensitive)
                .build()
                .map_err(|_| anyhow!("the query is too long to search"))
        };
        Ok(Self {
            whole: literal(needle)?,
            words: needle
                .split_whitespace()
                .filter(|word| !word.contains('*'))
                .map(literal)
                .collect::<anyhow::Result<_>>()?,
        })
    }

    fn may_match(&self, text: &str) -> bool {
        self.words.iter().all(|word| word.is_match(text))
    }
}

fn chars_of(text: &str, from: usize, to: usize) -> usize {
    text.get(from..to).map_or(0, |s| s.chars().count())
}

/// At most 240 characters of whole words around `core`, which holds whole words itself.
fn around(text: &str, core: Range<usize>) -> Range<usize> {
    let mut room = FRAGMENT_CHARS.saturating_sub(chars_of(text, core.start, core.end));
    let mut fragment = core;
    let widen_left = |fragment: &mut Range<usize>, room: &mut usize, budget: usize| {
        let mut spent = 0;
        while let Some(head) = text.get(..fragment.start.saturating_sub(1)) {
            if fragment.start == 0 {
                break;
            }
            let start = head.rfind(' ').map_or(0, |at| at + 1);
            let cost = chars_of(text, start, fragment.start);
            if spent + cost > budget.min(*room + spent) {
                break;
            }
            spent += cost;
            *room -= cost;
            fragment.start = start;
        }
    };
    let half = room / 2;
    widen_left(&mut fragment, &mut room, half);
    while let Some(tail) = text.get(fragment.end + 1..) {
        let end = tail
            .find(' ')
            .map_or(text.len(), |at| fragment.end + 1 + at);
        let cost = chars_of(text, fragment.end, end);
        if cost > room {
            break;
        }
        room -= cost;
        fragment.end = end;
    }
    let rest = room;
    widen_left(&mut fragment, &mut room, rest);
    fragment
}

fn masked_parts(text: &str) -> Vec<Range<usize>> {
    text.match_indices("***")
        .map(|(at, part)| at..at + part.len())
        .collect()
}

/// Whether any of the sorted, disjoint `ranges` shares a character with `span`.
fn touches(ranges: &[Range<usize>], span: &Range<usize>) -> bool {
    let next = ranges.partition_point(|r| r.end <= span.start);
    ranges.get(next).is_some_and(|r| r.start < span.end)
}

fn within_reach(text: &str, credential: &Range<usize>, fragment: &Range<usize>) -> bool {
    let (from, to) = if credential.end <= fragment.start {
        (credential.end, fragment.start)
    } else if credential.start >= fragment.end {
        (fragment.end, credential.start)
    } else {
        return true;
    };
    // Bytes first: a far credential must not cost a count of everything in between.
    to - from <= WITHHELD_REACH_CHARS * 4 && chars_of(text, from, to) <= WITHHELD_REACH_CHARS
}

/// The fragment of the first occurrence that gives a result: `Some(None)` is a result whose
/// text is withheld, `None` is no result.
fn result_of(text: &str, matcher: &Matcher, detector: Detector<'_>) -> Option<Option<String>> {
    let mut occurrences = matcher.whole.find_iter(text).peekable();
    occurrences.peek()?;
    let credentials = detector(text).ok().map(|mut found| {
        found.sort_by_key(|r| r.start);
        found
    });
    let masked = masked_parts(text);
    let spaces: Vec<usize> = text.match_indices(' ').map(|(at, _)| at).collect();
    for occurrence in occurrences {
        let span = occurrence.range();
        let before = spaces.partition_point(|&s| s < span.start);
        let start = before
            .checked_sub(1)
            .and_then(|i| spaces.get(i))
            .map_or(0, |s| s + 1);
        let after = spaces.partition_point(|&s| s < span.end);
        let end = spaces.get(after).copied().unwrap_or(text.len());
        // Bounded in bytes first, so that one huge word is not counted once per occurrence.
        if end - start > FRAGMENT_CHARS * 4 || chars_of(text, start, end) > FRAGMENT_CHARS {
            continue;
        }
        if touches(&masked, &span) || credentials.as_ref().is_some_and(|c| touches(c, &span)) {
            continue;
        }
        let fragment = around(text, start..end);
        let withheld = credentials.as_ref().is_none_or(|found| {
            found
                .iter()
                .any(|credential| within_reach(text, credential, &fragment))
        });
        if !withheld {
            return text.get(fragment).map(|f| Some(f.to_string()));
        }
        if span.start == start && span.end == end {
            return Some(None);
        }
    }
    None
}

struct Found {
    date: String,
    row: Value,
}

fn newest_first(found: &mut [Found]) {
    found.sort_by_cached_key(|f| Reverse(f.date.clone()));
}

/// The record's own stamp, kept only when it reads as a date: it is transcript text like any
/// other.
fn date_of(record: &Record) -> String {
    record
        .timestamp
        .as_deref()
        .filter(|t| {
            t.len() <= 40
                && t.chars()
                    .all(|c| c.is_ascii_digit() || "-:.+TZ".contains(c))
        })
        .unwrap_or_default()
        .to_string()
}

struct Conversation {
    path: PathBuf,
    id: String,
    changed: SystemTime,
}

/// The `<project>/<conversation>.jsonl` files of the canonical `root`. Deeper files (subagents,
/// saved tool results) and links are never listed.
fn conversations(root: &Path, denied: &[PathBuf]) -> Vec<Conversation> {
    let allowed = |path: &Path| !denied.iter().any(|d| path.starts_with(d));
    let entries = |dir: &Path| {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter_map(|entry| Some((entry.path(), entry.file_type().ok()?, entry)))
            .filter(|(path, ..)| allowed(path))
            .collect::<Vec<_>>()
    };
    if !allowed(root) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for (project, kind, _) in entries(root) {
        if !kind.is_dir() {
            continue;
        }
        for (path, kind, entry) in entries(&project) {
            if !kind.is_file() || path.extension().is_none_or(|e| e != "jsonl") {
                continue;
            }
            let (Some(id), Ok(changed)) = (
                path.file_stem()
                    .and_then(|s| s.to_str())
                    .map(str::to_string),
                entry.metadata().and_then(|m| m.modified()),
            ) else {
                continue;
            };
            found.push(Conversation { path, id, changed });
        }
    }
    found
}

fn canonical_or_written(path: &Path) -> PathBuf {
    dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

struct Scan<'a> {
    matcher: Matcher,
    detector: Detector<'a>,
    projects: Option<Vec<PathBuf>>,
    folders: HashMap<String, bool>,
    counted: HashSet<String>,
    total: usize,
}

impl Scan<'_> {
    fn in_project(&mut self, cwd: Option<&str>) -> bool {
        let Some(projects) = &self.projects else {
            return true;
        };
        let Some(cwd) = cwd else {
            return false;
        };
        if let Some(&known) = self.folders.get(cwd) {
            return known;
        }
        let folder = canonical_or_written(Path::new(cwd));
        let inside = projects.iter().any(|p| folder.starts_with(p));
        self.folders.insert(cwd.to_string(), inside);
        inside
    }

    fn line(
        &mut self,
        line: &[u8],
        conversation: &str,
        session: Option<&LinkedSession>,
        found: &mut Vec<Found>,
    ) -> anyhow::Result<()> {
        let Ok(record) = serde_json::from_slice::<Record>(line) else {
            return Ok(());
        };
        if record
            .uuid
            .as_ref()
            .is_some_and(|uuid| self.counted.contains(uuid))
        {
            return Ok(());
        }
        let messages = messages(&record);
        if messages.is_empty() || !self.in_project(record.cwd.as_deref()) {
            return Ok(());
        }
        let mut gave = false;
        for (role, text) in messages {
            if !self.matcher.may_match(&text) {
                continue;
            }
            let masked = super::transcript_mask::mask(&text)?;
            let Some(fragment) = result_of(&masked, &self.matcher, self.detector) else {
                continue;
            };
            let folder = record
                .cwd
                .as_deref()
                .and_then(|cwd| Path::new(cwd).file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let date = date_of(&record);
            gave = true;
            self.total += 1;
            found.push(Found {
                row: json!({
                    "session_id": session.map(|s| &s.session_id),
                    "name": session.map(|s| bounded_label(&s.name)),
                    "transcript_id": bounded_label(conversation),
                    "project": bounded_label(&super::transcript_mask::mask(&folder)?),
                    "date": date,
                    "role": role,
                    "withheld": fragment.is_none(),
                    "fragment": fragment,
                }),
                date,
            });
        }
        if let Some(uuid) = record.uuid.filter(|_| gave) {
            self.counted.insert(uuid);
        }
        Ok(())
    }
}

/// The session of a conversation, by its internal id first and then by its recorded file.
fn session_of<'a>(
    sessions: &'a [LinkedSession],
    by_id: &HashMap<&str, usize>,
    by_path: &HashMap<PathBuf, usize>,
    conversation: &Conversation,
) -> Option<&'a LinkedSession> {
    by_id
        .get(conversation.id.as_str())
        .or_else(|| by_path.get(&conversation.path))
        .and_then(|&i| sessions.get(i))
}

pub(crate) fn search(
    request: &TranscriptRequest,
    expired: &dyn Fn() -> bool,
    detector: Detector<'_>,
) -> anyhow::Result<Value> {
    let mut answer = json!({
        "results": [],
        "total": 0,
        "searched": 0,
        "eligible": 0,
        "truncated": false,
        "window_days": request.window_days,
    });
    if request.window_days == 0 {
        answer["note"] = json!(WINDOW_OFF);
    }
    let needle = request.text.trim();
    if request.titles_only || needle.is_empty() {
        return Ok(answer);
    }
    let Ok(root) = dunce::canonicalize(&request.root) else {
        return Ok(answer);
    };

    let mut by_id = HashMap::new();
    let mut by_path = HashMap::new();
    // Live rows last, so that they win over an ended row of the same conversation.
    let mut order: Vec<usize> = (0..request.sessions.len()).collect();
    order.sort_by_key(|&i| request.sessions.get(i).is_some_and(|s| s.live));
    for i in order {
        let Some(session) = request.sessions.get(i) else {
            continue;
        };
        if let Some(id) = session.conversation.as_deref() {
            by_id.insert(id, i);
        }
        if let Some(path) = &session.transcript {
            by_path.insert(canonical_or_written(path), i);
        }
    }
    let oldest = SystemTime::now().checked_sub(Duration::from_secs(
        request.window_days.saturating_mul(86_400),
    ));
    let mut eligible = conversations(&root, &request.denied);
    eligible.retain(|conversation| {
        if request.window_days == 0 {
            session_of(&request.sessions, &by_id, &by_path, conversation).is_some_and(|s| s.live)
        } else {
            oldest.is_none_or(|limit| conversation.changed >= limit)
        }
    });
    eligible.sort_by_key(|c| Reverse(c.changed));

    let mut scan = Scan {
        matcher: Matcher::new(needle, request.case_sensitive)?,
        detector,
        projects: request
            .projects
            .as_ref()
            .map(|folders| folders.iter().map(|f| canonical_or_written(f)).collect()),
        folders: HashMap::new(),
        counted: HashSet::new(),
        total: 0,
    };
    let mut results: Vec<Found> = Vec::new();
    let mut searched = 0;
    let mut truncated = false;
    let mut line = Vec::new();
    for conversation in &eligible {
        if expired() {
            truncated = true;
            break;
        }
        let Ok(file) = File::open(&conversation.path) else {
            searched += 1;
            continue;
        };
        let mut reader = BufReader::new(file);
        let session = session_of(&request.sessions, &by_id, &by_path, conversation);
        let mut found = Vec::new();
        loop {
            line.clear();
            if !matches!(reader.read_until(b'\n', &mut line), Ok(n) if n > 0) {
                break;
            }
            if expired() {
                truncated = true;
                break;
            }
            scan.line(&line, &conversation.id, session, &mut found)?;
            if found.len() > PER_CONVERSATION * 8 {
                newest_first(&mut found);
                found.truncate(PER_CONVERSATION);
            }
        }
        newest_first(&mut found);
        found.truncate(PER_CONVERSATION);
        results.append(&mut found);
        if truncated {
            break;
        }
        searched += 1;
    }
    newest_first(&mut results);
    results.truncate(request.max_results.min(MAX_RESULTS));

    answer["results"] = results.into_iter().map(|f| f.row).collect();
    answer["total"] = json!(scan.total);
    answer["searched"] = json!(searched);
    answer["eligible"] = json!(eligible.len());
    answer["truncated"] = json!(truncated);
    Ok(answer)
}

/// The whole answer of a call that began at `started`: the hits of the other scopes and the
/// transcript part, which gets the time that is left.
pub(crate) fn answer(
    hits: Value,
    request: &TranscriptRequest,
    started: Instant,
    detector: Detector<'_>,
) -> anyhow::Result<Value> {
    let transcripts = search(request, &|| started.elapsed() >= TIME_LIMIT, detector)?;
    Ok(json!({"hits": hits, "transcripts": transcripts}))
}

#[cfg(test)]
#[path = "transcripts_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "transcripts_measure_tests.rs"]
mod measure_tests;
