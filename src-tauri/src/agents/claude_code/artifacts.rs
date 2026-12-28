use crate::db::StoredPublish;
use serde_json::Value;
use std::collections::HashMap;
use std::io::BufRead;
use std::path::{Path, PathBuf};

const BUILT_IN_TOOL: &str = "Artifact";
const SERVER_PREFIX: &str = "mcp__claude-artifacts__";
const UNTITLED: &str = "Untitled artifact";
const MAX_SUBAGENT_DEPTH: usize = 4;

pub(crate) struct Artifact {
    pub id: String,
    pub title: String,
    pub version: String,
    pub published_at: String,
    pub url: Option<String>,
    pub page: Option<PathBuf>,
    /// Some publish of it comes from the current conversation.
    pub current: bool,
}

enum Call {
    BuiltIn,
    /// `None` keeps the earlier page; `Some(None)` drops it.
    Server(Option<Option<PathBuf>>),
}

pub(crate) struct Publish {
    pub id: String,
    pub title: Option<String>,
    pub version: Option<String>,
    pub at: String,
    pub url: Option<String>,
    pub page: Option<Option<PathBuf>>,
    /// Tells apart the publishes of one scan that share id and time.
    pub ordinal: u32,
    pub current: bool,
}

struct Merged {
    ids: Vec<String>,
    links: Vec<String>,
    artifact: Artifact,
}

#[derive(Default)]
pub(crate) struct Scanned {
    pub publishes: Vec<Publish>,
    /// A transcript of the chain that could not be read.
    pub failure: Option<String>,
    /// Some file, subagent ones included, was skipped.
    pub incomplete: bool,
}

pub(crate) fn scan_transcripts(transcripts: &[PathBuf]) -> Scanned {
    let mut scanned = Scanned::default();
    for transcript in transcripts {
        if let Err(e) = scan(transcript, &mut scanned.publishes) {
            scanned.failure = Some(format!("failed to read the transcript: {e}"));
            scanned.incomplete = true;
        }
        for file in subagent_files(transcript) {
            if let Err(e) = scan(&file, &mut scanned.publishes) {
                tracing::warn!("skipped an unreadable subagent transcript: {e}");
                scanned.incomplete = true;
            }
        }
    }
    let mut seen: HashMap<(String, String), u32> = HashMap::new();
    for publish in &mut scanned.publishes {
        let count = seen
            .entry((publish.id.clone(), publish.at.clone()))
            .or_default();
        publish.ordinal = *count;
        *count += 1;
    }
    scanned
}

pub(crate) fn subagent_files(transcript: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut dirs = vec![(transcript.with_extension("").join("subagents"), 0)];
    while let Some((dir, depth)) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                if depth < MAX_SUBAGENT_DEPTH {
                    dirs.push((path, depth + 1));
                }
            } else if path.extension().is_some_and(|ext| ext == "jsonl") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn scan(path: &Path, publishes: &mut Vec<Publish>) -> std::io::Result<()> {
    // Opening a FIFO would block forever.
    if !std::fs::metadata(path)?.is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    let mut reader = std::io::BufReader::new(std::fs::File::open(path)?);
    let mut pending: HashMap<String, Call> = HashMap::new();
    let mut line = Vec::new();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        let Ok(text) = std::str::from_utf8(&line) else {
            continue;
        };
        let relevant = text.contains(BUILT_IN_TOOL)
            || text.contains(SERVER_PREFIX)
            || text.contains("artifact_id")
            || pending.keys().any(|id| text.contains(id.as_str()));
        if !relevant {
            continue;
        }
        if let Ok(record) = serde_json::from_str::<Value>(text) {
            read_record(&record, &mut pending, publishes);
        }
    }
}

fn read_record(record: &Value, pending: &mut HashMap<String, Call>, publishes: &mut Vec<Publish>) {
    let Some(blocks) = record["message"]["content"].as_array() else {
        return;
    };
    for block in blocks {
        match block["type"].as_str() {
            Some("tool_use") => {
                if let (Some(id), Some(name)) = (block["id"].as_str(), block["name"].as_str())
                    && !id.is_empty()
                    && let Some(call) = publish_call(name, &block["input"])
                {
                    pending.insert(id.to_string(), call);
                }
            }
            Some("tool_result") => {
                let Some(call) = block["tool_use_id"]
                    .as_str()
                    .and_then(|id| pending.remove(id))
                else {
                    continue;
                };
                if block["is_error"].as_bool() == Some(true) {
                    continue;
                }
                let at = record["timestamp"].as_str().unwrap_or_default();
                publishes.extend(publish(call, &record["toolUseResult"], at));
            }
            _ => {}
        }
    }
}

fn publish_call(name: &str, input: &Value) -> Option<Call> {
    if name == BUILT_IN_TOOL {
        return Some(Call::BuiltIn);
    }
    match name.strip_prefix(SERVER_PREFIX)? {
        "publish_files" => Some(Call::Server(
            input["files"]
                .as_array()
                .and_then(|files| files.iter().find(|f| f["as"] == "index.html"))
                .map(|index| local_path(&index["path"])),
        )),
        "publish_version" | "edit_version" => Some(Call::Server(Some(None))),
        _ => None,
    }
}

fn publish(call: Call, result: &Value, at: &str) -> Option<Publish> {
    let (reply, id_key, page) = match call {
        Call::BuiltIn => (
            result.clone(),
            "artifact_id",
            built_in_sends_entry(result).then(|| local_path(&result["path"])),
        ),
        Call::Server(page) => {
            let text = result.as_array()?.iter().find_map(|b| b["text"].as_str())?;
            (serde_json::from_str(text).ok()?, "slug", page)
        }
    };
    let text_of = |key: &str| reply[key].as_str().filter(|s| !s.is_empty());
    Some(Publish {
        id: text_of(id_key)?.to_string(),
        title: text_of("title").map(str::to_owned),
        version: reply["seq"]
            .as_u64()
            .map(|seq| format!("v{seq}"))
            .or_else(|| text_of("version").map(|v| v.chars().take(8).collect())),
        at: at.to_string(),
        url: text_of("url").and_then(claude_link),
        page,
        ordinal: 0,
        current: false,
    })
}

/// An artifact made of several files is sent in parts, and `path` is the local file of one part.
fn built_in_sends_entry(result: &Value) -> bool {
    let Some(files) = result["files_written"].as_array() else {
        return true;
    };
    let entry_sent = files.iter().any(|file| file["path"] == "index.html");
    let is_entry = || {
        result["path"]
            .as_str()
            .is_some_and(|path| Path::new(path).ends_with("index.html"))
    };
    entry_sent && (files.len() == 1 || is_entry())
}

fn local_path(value: &Value) -> Option<PathBuf> {
    value.as_str().and_then(absolute_path)
}

fn absolute_path(path: &str) -> Option<PathBuf> {
    Some(PathBuf::from(path)).filter(|path| path.is_absolute())
}

impl Publish {
    pub(crate) fn to_stored(&self) -> StoredPublish {
        StoredPublish {
            artifact_id: self.id.clone(),
            published_at: self.at.clone(),
            title: self.title.clone(),
            version: self.version.clone(),
            url: self.url.clone(),
            page_named: self.page.is_some(),
            page_path: self
                .page
                .as_ref()
                .and_then(Option::as_ref)
                .and_then(|path| path.to_str())
                .map(str::to_owned),
            ordinal: self.ordinal,
        }
    }

    /// The stored values came from a transcript, so they pass the parsing checks again.
    pub(crate) fn from_stored(stored: &StoredPublish) -> Self {
        Publish {
            id: stored.artifact_id.clone(),
            title: stored.title.clone(),
            version: stored.version.clone(),
            at: stored.published_at.clone(),
            url: stored.url.as_deref().and_then(claude_link),
            page: stored
                .page_named
                .then(|| stored.page_path.as_deref().and_then(absolute_path)),
            ordinal: stored.ordinal,
            current: false,
        }
    }
}

fn claude_link(link: &str) -> Option<String> {
    let url = url::Url::parse(link).ok()?;
    let accepted = url.scheme() == "https"
        && url.host_str() == Some("claude.ai")
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none();
    accepted.then(|| url.to_string())
}

/// Newest first.
pub(crate) fn merge(mut publishes: Vec<Publish>) -> Vec<Artifact> {
    publishes.sort_by(|a, b| (&a.at, a.ordinal).cmp(&(&b.at, b.ordinal)));
    let mut merged: Vec<Merged> = Vec::new();
    for publish in publishes {
        let mut entry = Merged {
            ids: vec![publish.id.clone()],
            links: publish.url.iter().cloned().collect(),
            artifact: Artifact {
                id: publish.id,
                title: UNTITLED.to_string(),
                version: String::new(),
                published_at: String::new(),
                url: None,
                page: None,
                current: publish.current,
            },
        };
        // One publish can join two earlier entries: its id names one and its link the other.
        let (same, rest): (Vec<Merged>, Vec<Merged>) = merged.into_iter().partition(|m| {
            m.ids.contains(&entry.artifact.id) || publish.url.iter().any(|u| m.links.contains(u))
        });
        merged = rest;
        for earlier in same {
            entry.ids.extend(earlier.ids);
            entry.links.extend(earlier.links);
            let artifact = &mut entry.artifact;
            artifact.title = earlier.artifact.title;
            artifact.version = earlier.artifact.version;
            artifact.url = earlier.artifact.url.or(artifact.url.take());
            artifact.page = earlier.artifact.page.or(artifact.page.take());
            artifact.current |= earlier.artifact.current;
        }
        let artifact = &mut entry.artifact;
        artifact.title = publish.title.unwrap_or_else(|| artifact.title.clone());
        artifact.version = publish.version.unwrap_or_else(|| artifact.version.clone());
        artifact.published_at = publish.at;
        artifact.url = publish.url.or(artifact.url.take());
        if let Some(page) = publish.page {
            artifact.page = page;
        }
        merged.push(entry);
    }
    merged.into_iter().rev().map(|m| m.artifact).collect()
}
