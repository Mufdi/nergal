use crate::agents::AgentId;
use crate::agents::claude_code::artifacts::{self, Artifact, Publish};
use crate::agents::claude_code::conversation;
use crate::db::{ConversationMemory, Database, SessionMemory, SharedDb, StoredPublish};
use serde::Serialize;
use std::collections::{BTreeSet, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::State;

const MAX_PAGE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_PREDECESSORS: usize = 10;
const NOT_FOUND: &str = "artifact not found";
const NO_PAGE: &str = "this artifact has no readable page";

/// The last listing. A long conversation takes seconds to scan, and a preview follows its list.
static LISTED: Mutex<Option<Listed>> = Mutex::new(None);

struct Listed {
    projects_dirs: Vec<PathBuf>,
    session_id: String,
    conversation: String,
    artifacts: Vec<Artifact>,
}

#[derive(Debug, Serialize)]
pub struct ArtifactEntry {
    pub id: String,
    pub title: String,
    pub version: String,
    pub published_at: String,
    pub url: Option<String>,
    pub has_page: bool,
    pub earlier: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct ArtifactList {
    pub conversation: Option<String>,
    pub entries: Vec<ArtifactEntry>,
    #[serde(skip)]
    learned: Learned,
}

#[derive(Debug, Default)]
struct Learned {
    publishes: Vec<StoredPublish>,
    conversations: Vec<ConversationMemory>,
}

pub(crate) struct ConversationSource {
    session_id: String,
    conversation: String,
    transcript_path: Option<PathBuf>,
    memory: SessionMemory,
}

pub(crate) fn conversation_source(db: &Database, session_id: &str) -> Option<ConversationSource> {
    let session = db.find_session(session_id).ok().flatten()?;
    if session.agent_id != AgentId::claude_code().as_str() {
        return None;
    }
    let conversation = session
        .agent_internal_session_id
        .filter(|id| conversation::is_valid_conversation_id(id))?;
    Some(ConversationSource {
        session_id: session_id.to_string(),
        conversation,
        transcript_path: marker_transcript(db, session_id),
        memory: remembered(db, session_id),
    })
}

fn marker_transcript(db: &Database, session_id: &str) -> Option<PathBuf> {
    db.get_session_transcript(session_id)
        .ok()
        .flatten()
        .map(|marker| PathBuf::from(marker.transcript_path))
}

// Ids form file names, so the stored ones are validated like the live one.
fn remembered(db: &Database, session_id: &str) -> SessionMemory {
    let mut memory = db.session_memory(session_id).unwrap_or_else(|e| {
        tracing::warn!(session_id = %session_id, "reading the artifact memory failed: {e:#}");
        SessionMemory::default()
    });
    memory
        .conversations
        .retain(|c| conversation::is_valid_conversation_id(&c.conversation_id));
    for c in &mut memory.conversations {
        c.chain
            .retain(|id| conversation::is_valid_conversation_id(id));
    }
    memory
}

fn chain_ids(id: &str, projects_dirs: &[PathBuf]) -> Vec<String> {
    if conversation::find_transcript(id, projects_dirs).is_none() {
        return Vec::new();
    }
    let mut ids = conversation::continuation_ids(id, projects_dirs);
    let mut current = id.to_string();
    for _ in 0..MAX_PREDECESSORS {
        let Some(previous) = conversation::find_transcript(&current, projects_dirs)
            .and_then(|path| conversation::find_predecessor(&current, &path))
            .filter(|previous| !ids.contains(previous))
        else {
            break;
        };
        ids.push(previous.clone());
        current = previous;
    }
    ids
}

fn transcripts_of(ids: &[String], projects_dirs: &[PathBuf]) -> Vec<PathBuf> {
    ids.iter()
        .filter_map(|id| conversation::find_transcript(id, projects_dirs))
        .collect()
}

/// Changes when any file a scan of these conversations would read changes. Stats files only.
fn stamp(ids: &[String], projects_dirs: &[PathBuf]) -> String {
    let mut lines = BTreeSet::new();
    for transcript in transcripts_of(ids, projects_dirs) {
        let mut files = artifacts::subagent_files(&transcript);
        files.push(transcript);
        for file in files {
            let Ok(meta) = std::fs::metadata(&file) else {
                continue;
            };
            let modified = meta
                .modified()
                .ok()
                .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |at| at.as_nanos());
            lines.insert(format!("{}\t{}\t{modified}", file.display(), meta.len()));
        }
    }
    lines.into_iter().collect::<Vec<_>>().join("\n")
}

/// The chain to remember: what was recorded, what is on disk now and the targets still to come.
fn recorded_chain(
    recorded: Option<&ConversationMemory>,
    found: &[String],
    projects_dirs: &[PathBuf],
) -> Vec<String> {
    let mut chain: BTreeSet<String> = found.iter().cloned().collect();
    chain.extend(conversation::missing_continuations(found, projects_dirs));
    chain.extend(recorded.iter().flat_map(|c| c.chain.iter().cloned()));
    chain.into_iter().collect()
}

fn record_of<'a>(memory: &'a SessionMemory, id: &str) -> Option<&'a ConversationMemory> {
    memory
        .conversations
        .iter()
        .find(|c| c.conversation_id == id)
}

/// Reads a conversation the session is not in, unless its files are as last read.
fn scan_earlier(
    memory: &SessionMemory,
    id: &str,
    projects_dirs: &[PathBuf],
) -> Option<(Vec<Publish>, ConversationMemory)> {
    let recorded = record_of(memory, id);
    if let Some(c) = recorded
        && !c.stamp.is_empty()
        && c.stamp == stamp(&c.chain, projects_dirs)
    {
        return None;
    }
    let discover = || {
        let mut ids = chain_ids(id, projects_dirs);
        for member in recorded.iter().flat_map(|c| &c.chain) {
            if conversation::find_transcript(member, projects_dirs).is_none() {
                continue;
            }
            for next in conversation::continuation_ids(member, projects_dirs) {
                if !ids.contains(&next) {
                    ids.push(next);
                }
            }
        }
        ids
    };
    let ids = discover();
    let chain = recorded_chain(recorded, &ids, projects_dirs);
    let before = stamp(&chain, projects_dirs);
    // A continuation that appeared before the stamp would be stamped and never read.
    let moved = discover() != ids;
    let scanned = artifacts::scan_transcripts(&transcripts_of(&ids, projects_dirs));
    if let Some(failure) = &scanned.failure {
        tracing::warn!(conversation = %id, "earlier conversation not fully read: {failure}");
    }
    let record = ConversationMemory {
        conversation_id: id.to_string(),
        chain,
        stamp: if scanned.incomplete || moved {
            String::new()
        } else {
            before
        },
    };
    Some((scanned.publishes, record))
}

fn gather(
    source: &ConversationSource,
    projects_dirs: &[PathBuf],
) -> Result<(Vec<Artifact>, Learned), String> {
    let memory = &source.memory;
    let ids = chain_ids(&source.conversation, projects_dirs);
    let mut learned = Learned::default();
    let mut fresh = Vec::new();
    if !ids.is_empty() {
        let recorded = record_of(memory, &source.conversation);
        let before = stamp(&ids, projects_dirs);
        let chain = recorded_chain(recorded, &ids, projects_dirs);
        let scanned = artifacts::scan_transcripts(&transcripts_of(&ids, projects_dirs));
        if let Some(failure) = scanned.failure {
            return Err(failure);
        }
        fresh = scanned.publishes;
        for publish in &mut fresh {
            publish.current = true;
        }
        learned.conversations.push(ConversationMemory {
            conversation_id: source.conversation.clone(),
            chain,
            stamp: if scanned.incomplete {
                String::new()
            } else {
                before
            },
        });
    }
    for remembered in &memory.conversations {
        if ids.contains(&remembered.conversation_id) {
            continue;
        }
        if let Some((publishes, record)) =
            scan_earlier(memory, &remembered.conversation_id, projects_dirs)
        {
            fresh.extend(publishes);
            learned.conversations.push(record);
        }
    }
    learned.publishes = fresh.iter().map(Publish::to_stored).collect();

    let read_now: HashSet<(&str, &str, u32)> = fresh
        .iter()
        .map(|p| (p.id.as_str(), p.at.as_str(), p.ordinal))
        .collect();
    let mut publishes: Vec<Publish> = memory
        .publishes
        .iter()
        .filter(|p| {
            !read_now.contains(&(p.artifact_id.as_str(), p.published_at.as_str(), p.ordinal))
        })
        .map(Publish::from_stored)
        .collect();
    publishes.extend(fresh);
    let mut merged = artifacts::merge(publishes);
    merged.sort_by_key(|a| !a.current);
    Ok((merged, learned))
}

// The metadata check runs before any open: opening a FIFO would block.
fn offered_page(page: Option<&Path>) -> Option<&Path> {
    page.filter(|path| {
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"))
            && std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= MAX_PAGE_BYTES)
    })
}

pub(crate) fn list_core(
    source: Option<&ConversationSource>,
    projects_dirs: &[PathBuf],
) -> Result<ArtifactList, String> {
    let Some(source) = source else {
        return Ok(ArtifactList::default());
    };
    let (artifacts, learned) = gather(source, projects_dirs)?;
    let entries = artifacts
        .iter()
        .map(|a| ArtifactEntry {
            has_page: offered_page(a.page.as_deref()).is_some(),
            id: a.id.clone(),
            title: a.title.clone(),
            version: a.version.clone(),
            published_at: a.published_at.clone(),
            url: a.url.clone(),
            earlier: !a.current,
        })
        .collect();
    let conversation = source.conversation.clone();
    if let Ok(mut listed) = LISTED.lock() {
        *listed = Some(Listed {
            projects_dirs: projects_dirs.to_vec(),
            session_id: source.session_id.clone(),
            conversation: conversation.clone(),
            artifacts,
        });
    }
    Ok(ArtifactList {
        conversation: Some(conversation),
        entries,
        learned,
    })
}

fn listed_page(
    projects_dirs: &[PathBuf],
    source: &ConversationSource,
    artifact_id: &str,
) -> Option<PathBuf> {
    let listed = LISTED.lock().ok()?;
    let listed = listed.as_ref().filter(|l| {
        l.session_id == source.session_id
            && l.conversation == source.conversation
            && l.projects_dirs == projects_dirs
    })?;
    listed
        .artifacts
        .iter()
        .find(|a| a.id == artifact_id)?
        .page
        .clone()
}

pub(crate) fn read_core(
    source: Option<&ConversationSource>,
    projects_dirs: &[PathBuf],
    artifact_id: &str,
) -> Result<String, String> {
    let source = source.ok_or(NOT_FOUND)?;
    let page = match listed_page(projects_dirs, source, artifact_id) {
        Some(page) => Some(page),
        None => {
            gather(source, projects_dirs)?
                .0
                .into_iter()
                .find(|a| a.id == artifact_id)
                .ok_or(NOT_FOUND)?
                .page
        }
    };
    let path = offered_page(page.as_deref()).ok_or(NO_PAGE)?;
    let mut bytes = Vec::new();
    // The file can grow after the size check, so the read is bounded too.
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_PAGE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| NO_PAGE)?;
    if bytes.len() as u64 > MAX_PAGE_BYTES {
        return Err(NO_PAGE.into());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn locked_source(db: &SharedDb, session_id: &str) -> Result<Option<ConversationSource>, String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    Ok(conversation_source(&db, session_id))
}

fn store(db: &SharedDb, session_id: &str, learned: &Learned) {
    if learned.publishes.is_empty() && learned.conversations.is_empty() {
        return;
    }
    let stored = db
        .lock()
        .map_err(|e| anyhow::anyhow!("{e}"))
        .and_then(|db| db.store_scan(session_id, &learned.publishes, &learned.conversations));
    if let Err(e) = stored {
        tracing::warn!(session_id = %session_id, "remembering artifacts failed: {e:#}");
    }
}

/// The database lock is never held while a transcript is read.
pub(crate) fn list_session(
    db: &SharedDb,
    session_id: &str,
    base_dirs: &[PathBuf],
) -> Result<ArtifactList, String> {
    let source = locked_source(db, session_id)?;
    let mut dirs = base_dirs.to_vec();
    conversation::add_transcript_dir(
        &mut dirs,
        source.as_ref().and_then(|s| s.transcript_path.as_deref()),
    );
    let list = list_core(source.as_ref(), &dirs)?;
    store(db, session_id, &list.learned);
    Ok(list)
}

/// Remembers what a conversation published, when the session leaves it or it ends.
pub(crate) fn index_conversation(
    db: &SharedDb,
    session_id: &str,
    conversation: &str,
    base_dirs: &[PathBuf],
) {
    if !conversation::is_valid_conversation_id(conversation) {
        return;
    }
    let (memory, transcript_path) = match db.lock() {
        Ok(db) => (
            remembered(&db, session_id),
            marker_transcript(&db, session_id),
        ),
        Err(e) => {
            tracing::warn!(session_id = %session_id, "database unavailable: {e}");
            return;
        }
    };
    let mut dirs = base_dirs.to_vec();
    conversation::add_transcript_dir(&mut dirs, transcript_path.as_deref());
    if let Some((publishes, record)) = scan_earlier(&memory, conversation, &dirs) {
        let learned = Learned {
            publishes: publishes.iter().map(Publish::to_stored).collect(),
            conversations: vec![record],
        };
        store(db, session_id, &learned);
    }
}

fn source_dirs(source: Option<&ConversationSource>) -> Vec<PathBuf> {
    conversation::projects_dirs(source.and_then(|s| s.transcript_path.as_deref()))
}

#[tauri::command]
pub async fn list_published_artifacts(
    db: State<'_, SharedDb>,
    session_id: String,
) -> Result<ArtifactList, String> {
    let db = db.inner().clone();
    tokio::task::spawn_blocking(move || {
        list_session(&db, &session_id, &conversation::projects_dirs(None))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn read_published_artifact(
    db: State<'_, SharedDb>,
    session_id: String,
    artifact_id: String,
) -> Result<String, String> {
    let source = locked_source(&db, &session_id)?;
    tokio::task::spawn_blocking(move || {
        read_core(source.as_ref(), &source_dirs(source.as_ref()), &artifact_id)
    })
    .await
    .map_err(|e| e.to_string())?
}
