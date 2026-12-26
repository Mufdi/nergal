use crate::agents::AgentId;
use crate::agents::claude_code::artifacts::{self, Artifact};
use crate::agents::claude_code::conversation;
use crate::db::{Database, SharedDb};
use serde::Serialize;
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
}

#[derive(Debug, Default, Serialize)]
pub struct ArtifactList {
    pub conversation: Option<String>,
    pub entries: Vec<ArtifactEntry>,
}

pub(crate) struct ConversationSource {
    conversation: String,
    transcript_path: Option<PathBuf>,
}

pub(crate) fn conversation_source(db: &Database, session_id: &str) -> Option<ConversationSource> {
    let session = db.find_session(session_id).ok().flatten()?;
    if session.agent_id != AgentId::claude_code().as_str() {
        return None;
    }
    let conversation = session
        .agent_internal_session_id
        .filter(|id| conversation::is_valid_conversation_id(id))?;
    let transcript_path = db
        .get_session_transcript(session_id)
        .ok()
        .flatten()
        .map(|marker| PathBuf::from(marker.transcript_path));
    Some(ConversationSource {
        conversation,
        transcript_path,
    })
}

fn chain_transcripts(id: &str, projects_dirs: &[PathBuf]) -> Vec<PathBuf> {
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
    ids.iter()
        .filter_map(|id| conversation::find_transcript(id, projects_dirs))
        .collect()
}

fn published(
    source: &ConversationSource,
    projects_dirs: &[PathBuf],
) -> Result<Vec<Artifact>, String> {
    artifacts::collect(&chain_transcripts(&source.conversation, projects_dirs))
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
    let artifacts = published(source, projects_dirs)?;
    let entries = artifacts
        .iter()
        .map(|a| ArtifactEntry {
            has_page: offered_page(a.page.as_deref()).is_some(),
            id: a.id.clone(),
            title: a.title.clone(),
            version: a.version.clone(),
            published_at: a.published_at.clone(),
            url: a.url.clone(),
        })
        .collect();
    let conversation = source.conversation.clone();
    if let Ok(mut listed) = LISTED.lock() {
        *listed = Some(Listed {
            projects_dirs: projects_dirs.to_vec(),
            conversation: conversation.clone(),
            artifacts,
        });
    }
    Ok(ArtifactList {
        conversation: Some(conversation),
        entries,
    })
}

fn listed_page(
    projects_dirs: &[PathBuf],
    conversation: &str,
    artifact_id: &str,
) -> Option<PathBuf> {
    let listed = LISTED.lock().ok()?;
    let listed = listed
        .as_ref()
        .filter(|l| l.conversation == conversation && l.projects_dirs == projects_dirs)?;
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
    let page = match listed_page(projects_dirs, &source.conversation, artifact_id) {
        Some(page) => Some(page),
        None => {
            published(source, projects_dirs)?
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

fn source_dirs(source: Option<&ConversationSource>) -> Vec<PathBuf> {
    conversation::projects_dirs(source.and_then(|s| s.transcript_path.as_deref()))
}

#[tauri::command]
pub async fn list_published_artifacts(
    db: State<'_, SharedDb>,
    session_id: String,
) -> Result<ArtifactList, String> {
    let source = locked_source(&db, &session_id)?;
    tokio::task::spawn_blocking(move || list_core(source.as_ref(), &source_dirs(source.as_ref())))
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
