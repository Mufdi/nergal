use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::{Value, json};

use super::util::*;
use crate::commands::{files, tasks_costs};
use crate::ctl::CtlError;
use crate::ctl::confine::ConfinementDirs;
use crate::db::Database;
use crate::mcp::{CallerInfo, DaemonContext};
use crate::search::transcripts::{self, LinkedSession, TranscriptRequest};

/// Whether each database was free when the engine started: the engine runs on another thread,
/// so a test cannot time that moment from outside. `Weak` keeps the address of a dropped
/// database from being reused by a parallel test.
#[cfg(test)]
pub(in crate::ctl::commands) static DB_FREE_AT_ENGINE_START: std::sync::Mutex<
    Vec<(std::sync::Weak<std::sync::Mutex<Database>>, bool)>,
> = std::sync::Mutex::new(Vec::new());

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Option<Out> {
    Some(match name {
        "search.global" => global(ctx, caller, args).await,
        "session.transcript" => transcript(ctx, args).await,
        _ => return None,
    })
}

struct TranscriptArgs {
    text: String,
    case_sensitive: bool,
    titles_only: bool,
    max_results: usize,
    days_back: Option<u64>,
    /// The session whose project bounds the search; `None` searches every project.
    project_of: Option<String>,
}

fn needs_all_projects() -> CtlError {
    invalid(
        "this caller has no Nergal session, so it has no project; pass `all_projects: true` to search every project",
    )
}

fn transcript_args(
    caller: &CallerInfo,
    args: &Value,
    query: &crate::search::SearchQuery,
) -> Result<Option<TranscriptArgs>, CtlError> {
    if !query
        .scopes
        .contains(&crate::search::SearchScope::SessionTranscripts)
    {
        for name in ["days_back", "all_projects"] {
            if args.get(name).is_some() {
                return Err(invalid(format!(
                    "`{name}` needs the `sessionTranscripts` scope"
                )));
            }
        }
        return Ok(None);
    }
    let all_projects = args.get("all_projects").and_then(Value::as_bool) == Some(true);
    let project_of = if all_projects {
        None
    } else {
        Some(caller.session.clone().ok_or_else(needs_all_projects)?)
    };
    Ok(Some(TranscriptArgs {
        text: query.text.clone(),
        case_sensitive: query.case_sensitive,
        titles_only: query.titles_only,
        max_results: arg_u64(args, "max_results").map_or(transcripts::DEFAULT_RESULTS, |n| {
            n.min(transcripts::MAX_RESULTS as u64) as usize
        }),
        days_back: arg_u64(args, "days_back"),
        project_of,
    }))
}

/// `~/.claude` is protected, yet Claude Code keeps its conversations inside it. Only a folder
/// inside `~/.claude/projects` lifts that one root.
fn transcript_denials(
    mut denied: Vec<PathBuf>,
    dirs: &ConfinementDirs,
    root: &Path,
) -> Vec<PathBuf> {
    let canonical = |path: &Path| dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let claude = canonical(&dirs.home.join(".claude"));
    let projects = canonical(&dirs.home.join(".claude/projects"));
    // A `projects` link that leads to `~/.claude` or above must not open all of it.
    if canonical(root).starts_with(&projects) && !claude.starts_with(&projects) {
        denied.retain(|denied| *denied != claude);
    }
    denied
}

struct Known {
    sessions: Vec<LinkedSession>,
    /// The folders of the caller's workspace, when the search stays in its project.
    projects: Option<Vec<PathBuf>>,
    visible: Vec<PathBuf>,
    archived: Vec<PathBuf>,
}

fn folders_of(workspace: &crate::models::Workspace) -> impl Iterator<Item = PathBuf> {
    workspace
        .sessions
        .iter()
        .filter_map(|s| s.worktree_path.clone())
        .chain([workspace.repo_path.clone()])
}

fn known(
    db: &Database,
    live: &HashSet<String>,
    project_of: Option<&str>,
) -> Result<Known, CtlError> {
    let failed = |_| CtlError::new("failed", "the session records could not be read");
    let workspaces = db.get_workspaces().map_err(failed)?;
    let markers = db.get_all_session_transcripts().map_err(failed)?;
    let archived = db.get_archived_workspaces().map_err(failed)?;
    let projects = match project_of {
        None => None,
        Some(caller) => {
            let own = workspaces
                .iter()
                .find(|ws| ws.sessions.iter().any(|s| s.id == caller))
                .ok_or_else(needs_all_projects)?;
            Some(folders_of(own).collect())
        }
    };
    let visible = workspaces.iter().flat_map(folders_of).collect();
    let sessions = workspaces
        .into_iter()
        .flat_map(|ws| ws.sessions)
        .map(|s| LinkedSession {
            transcript: markers
                .get(&s.id)
                .map(|m| PathBuf::from(&m.transcript_path)),
            live: live.contains(&s.id),
            conversation: s.agent_internal_session_id,
            session_id: s.id,
            name: s.name,
        })
        .collect();
    Ok(Known {
        sessions,
        projects,
        visible,
        archived: archived.iter().flat_map(folders_of).collect(),
    })
}

/// Takes the transcripts folder out of the engine, which would answer with whole raw lines.
fn close_to_the_engine(context: &mut crate::search::SearchContext) -> Option<PathBuf> {
    let folder = context.transcripts_dir.take()?;
    if let Ok(canonical) = dunce::canonicalize(&folder) {
        // A folder set above a searched root would empty the other scopes.
        let holds_a_root = context
            .workspace_paths
            .values()
            .chain(&context.vault_root)
            .chain(&context.openspec_dir)
            .any(|root| dunce::canonicalize(root).is_ok_and(|root| root.starts_with(&canonical)));
        if !holds_a_root {
            context.denied_roots.push(canonical);
        }
    }
    Some(folder)
}

async fn global(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let started = Instant::now();
    let mut query = json!({"text": need(args, "text")?});
    query["scopes"] = args
        .get("scopes")
        .cloned()
        .unwrap_or_else(|| json!([{"kind": "all"}]));
    for (from, to) in [
        ("case_sensitive", "caseSensitive"),
        ("titles_only", "titlesOnly"),
        ("max_results", "maxResults"),
    ] {
        if let Some(value) = args.get(from) {
            query[to] = value.clone();
        }
    }
    let query: crate::search::SearchQuery = serde_json::from_value(query)
        .map_err(|e| invalid(format!("the search scopes are not valid: {e}")))?;
    let asked = transcript_args(caller, args, &query)?;
    let active = arg_str(args, "active_workspace_id").map(str::to_string);
    let subdir = arg_str(args, "vault_subdir").map(str::to_string);
    if let Some(subdir) = subdir.as_deref() {
        files::validate_vault_subdir(subdir).map_err(invalid)?;
    }
    let dirs = ctx.ctl.confinement.clone();
    let roots = crate::ctl::confine::protected_roots_from(&dirs);
    let (db, transcripts_dir) = (db(ctx), ctx.ctl.transcripts_dir.clone());
    let window = ctx.ctl.config.load_read_only().summary.history_window_days;
    let live = ctx.agents.live_session_ids();
    read_ctl(ctx, None, move || {
        let failed = |message| CtlError::new("failed", message);
        let mut context = files::build_search_context(
            &db,
            active.as_deref(),
            subdir.as_deref(),
            transcripts_dir,
            Some(&roots),
        )
        .map_err(failed)?;
        // Taken first: the engine gets the transcripts folder as one more denied root.
        let denied = context.denied_roots.clone();
        let folder = close_to_the_engine(&mut context);
        #[cfg(test)]
        DB_FREE_AT_ENGINE_START
            .lock()
            .unwrap()
            .push((std::sync::Arc::downgrade(&db), db.try_lock().is_ok()));
        let hits = crate::search::SearchEngine::search(&query, &context)
            .map_err(|e| failed(e.to_string()))?;
        let hits = json!(hits);
        let (Some(asked), Some(folder)) = (asked, folder) else {
            return Ok(json!({"hits": hits}));
        };
        let known = {
            let guard = db
                .lock()
                .map_err(|_| failed("db lock poisoned".to_string()))?;
            known(&guard, &live, asked.project_of.as_deref())?
        };
        let mut request = TranscriptRequest::new(folder.clone(), &asked.text);
        request.case_sensitive = asked.case_sensitive;
        request.titles_only = asked.titles_only;
        request.max_results = asked.max_results;
        request.window_days = crate::mcp::directory::effective_window(window, asked.days_back);
        request.projects = known.projects;
        request.visible = known.visible;
        request.archived = known.archived;
        request.sessions = known.sessions;
        request.denied = transcript_denials(denied, &dirs, &folder);
        transcripts::answer(hits, &request, started, &crate::search::inspect_transcript)
            .map_err(|e| failed(e.to_string()))
    })
    .await
}

async fn transcript(ctx: &DaemonContext, args: &Value) -> Out {
    let id = need(args, "session_id")?;
    if !tasks_costs::valid_transcript_id(id) {
        return Err(invalid("`session_id` is not a valid session id"));
    }
    let session = session_row_pooled(ctx, id).await?;
    if session.agent_id != "claude-code" {
        return Err(CtlError::new(
            "not_applicable",
            "only Claude Code sessions have a readable transcript",
        ));
    }
    let internal = session
        .agent_internal_session_id
        .clone()
        .ok_or_else(|| CtlError::new("no_transcript", "this session has no transcript yet"))?;
    if !tasks_costs::valid_transcript_id(&internal) {
        return Err(invalid(
            "the stored transcript id is not a valid session id",
        ));
    }
    let tail = arg_u64(args, "tail").map_or(50, |n| n as usize);
    let (dir, internal) = (ctx.ctl.claude_projects_dir.clone(), internal.clone());
    let entries = read(ctx, None, move || {
        tasks_costs::transcript_core(&dir, &internal, Some(tail))
    })
    .await?;
    let entries: Vec<Value> = entries
        .into_iter()
        .map(|entry| {
            let content: String = entry.content.chars().take(8000).collect();
            json!({"role": entry.role, "content": content})
        })
        .collect();
    Ok(json!({"session_id": id, "entries": entries}))
}
