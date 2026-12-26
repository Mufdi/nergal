//! Session on the head branch of a pull request.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::State;

use super::branches::{branch_repo_lock, finish_branch_session};
use super::shared::blocking;
use super::workspaces_sessions::{
    build_new_session, capabilities_for_agent_id, extend_plan_watcher_for_session,
};
use crate::agents::AgentId;
use crate::agents::state::AgentRuntimeState;
use crate::ctl::commands::refs::validate_ref;
use crate::db::SharedDb;
use crate::models::Session;
use crate::worktree::local_branches::{
    add_worktree_in_folder, branch_mid_operation_counting, dead_registrations, is_valid_commit_id,
    nergal_slug, path_is_gone, remove_registration, worktree_counts, worktree_entries,
};
use crate::worktree::{
    BranchState, EnvView, GhBin, NoPrompt, branch_checked_out, branch_state, delete_branch_if_at,
    keep_mark_key, remote_branch, remove_worktree, resolved,
};

const PR_READ_LIMIT: Duration = Duration::from_secs(30);
const FETCH_LIMIT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Serialize)]
pub struct PrBranchSession {
    pub session: Session,
    pub created: bool,
}

/// Files of the branch that git or the agent can run once a session opens on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LaunchFiles {
    pub branch: String,
    pub commit: String,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum PrBranchOpen {
    Opened(Box<PrBranchSession>),
    NeedsConfirmation(LaunchFiles),
}

pub(crate) struct OpenPrBranch<'a> {
    pub workspace_id: &'a str,
    pub pr_number: u32,
    pub active_session_id: Option<&'a str>,
    /// The commit whose launch files the user accepted.
    pub accepted_commit: Option<&'a str>,
    pub fetch_limit: Duration,
    pub ts: u64,
    pub agent_capabilities: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PrHead {
    head_ref_name: String,
    head_ref_oid: String,
    is_cross_repository: bool,
    state: String,
}

type BranchLocks = Mutex<HashMap<(PathBuf, String), Arc<Mutex<()>>>>;

// Held across the whole request, so two fetches of one ref never collide.
static BRANCH_LOCKS: LazyLock<BranchLocks> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn request_lock(repo: &Path, branch: &str) -> Arc<Mutex<()>> {
    let key = (resolved(repo), branch.to_string());
    let mut locks = BRANCH_LOCKS.lock().unwrap_or_else(|e| e.into_inner());
    locks.entry(key).or_default().clone()
}

fn read_pr(gh: &GhBin, repo: &Path, number: u32) -> Result<PrHead, String> {
    let fail = |reason: String| format!("Could not read PR #{number} from GitHub: {reason}");
    let number_arg = number.to_string();
    let out = gh
        .run(
            &[
                "pr",
                "view",
                &number_arg,
                "--json",
                "headRefName,headRefOid,isCrossRepository,state",
            ],
            repo,
        )
        .map_err(|e| fail(e.to_string()))?;
    if out.timed_out {
        return Err(fail(format!(
            "timed out after {} seconds",
            PR_READ_LIMIT.as_secs()
        )));
    }
    if !out.success {
        let first = out.stderr.lines().find(|line| !line.trim().is_empty());
        return Err(fail(first.unwrap_or("gh failed").trim().to_string()));
    }
    serde_json::from_str(&out.stdout).map_err(|e| fail(format!("unreadable answer: {e}")))
}

fn gone_message(name: &str, branch: &str) -> String {
    format!(
        "Session {name} was opened on {branch}, but its worktree folder is gone. Delete the session, then try again."
    )
}

/// `Some` is the session that already runs on the branch; `None` means the branch is free.
fn resolve_branch(
    db: &SharedDb,
    repo: &Path,
    workspace_id: &str,
    branch: &str,
    active: Option<&str>,
) -> Result<Option<Session>, String> {
    if branch_mid_operation_counting(repo, branch) {
        return Err(format!(
            "Branch {branch} is in the middle of a rebase or bisect. Finish it, then try again."
        ));
    }
    // git lists the main checkout first.
    let checkouts: Vec<PathBuf> = worktree_entries(repo)
        .map_err(|e| e.to_string())?
        .into_iter()
        .enumerate()
        .filter(|(index, entry)| {
            entry.branch.as_deref() == Some(branch)
                && (*index == 0 || worktree_counts(&entry.path, entry.locked))
        })
        .map(|(_, entry)| entry.path)
        .collect();

    let mut sessions: Vec<Session> = {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard
            .get_workspaces()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|w| w.id == workspace_id)
            .map(|w| w.sessions)
            .unwrap_or_default()
    };
    sessions.sort_by_key(|s| {
        (
            Some(s.id.as_str()) != active,
            std::cmp::Reverse(s.updated_at),
        )
    });
    let gone = |s: &Session| s.worktree_path.as_deref().is_some_and(path_is_gone);
    let here: Vec<PathBuf> = checkouts.iter().map(|p| resolved(p)).collect();
    if let Some(session) = sessions
        .iter()
        .find(|s| !gone(s) && here.contains(&resolved(s.worktree_path.as_deref().unwrap_or(repo))))
    {
        return Ok(Some(session.clone()));
    }
    let recorded = |s: &&Session| s.worktree_branch.as_deref() == Some(branch);
    if let Some(session) = sessions.iter().filter(recorded).find(|s| gone(s)) {
        return Err(gone_message(&session.name, branch));
    }
    if let Some(path) = checkouts.first() {
        return Err(format!(
            "Branch {branch} is checked out in {} and no session uses it.",
            path.display()
        ));
    }
    if let Some(session) = sessions.iter().find(recorded) {
        return Err(format!(
            "Session {} was opened on {branch}, but its worktree is now on another branch.",
            session.name
        ));
    }
    Ok(None)
}

enum LocalStep {
    Create,
    Keep,
    FastForward { from: String },
}

fn plan_local(repo: &Path, branch: &str, tip: &str) -> Result<LocalStep, String> {
    let step = match branch_state(repo, branch) {
        BranchState::Missing => LocalStep::Create,
        BranchState::Unknown => {
            return Err(format!("Could not check the state of branch {branch}"));
        }
        BranchState::Exists { sha } if sha == tip => LocalStep::Keep,
        BranchState::Exists { sha } => {
            if remote_branch::is_ancestor(repo, &sha, tip).map_err(|e| e.to_string())? {
                LocalStep::FastForward { from: sha }
            } else if remote_branch::is_ancestor(repo, tip, &sha).map_err(|e| e.to_string())? {
                LocalStep::Keep
            } else {
                return Err(format!(
                    "Local branch {branch} and origin/{branch} have diverged. Reconcile them, then try again."
                ));
            }
        }
    };
    Ok(step)
}

fn check_folder(repo: &Path, target: &Path, branch: &str) -> Result<(), String> {
    match std::fs::symlink_metadata(target) {
        Ok(_) => return Err(format!("{} already exists", target.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("Could not check {}: {e}", target.display())),
    }
    let dead = dead_registrations(repo, branch).map_err(|e| e.to_string())?;
    let wanted = resolved(target);
    let taken = worktree_entries(repo)
        .map_err(|e| e.to_string())?
        .iter()
        .any(|entry| resolved(&entry.path) == wanted)
        && !dead.iter().any(|d| resolved(&d.path) == wanted);
    if taken {
        return Err(format!(
            "{} is already registered as a worktree of another branch",
            target.display()
        ));
    }
    Ok(())
}

/// What this request wrote, so a later failure takes back only that.
#[derive(Default)]
struct Undo {
    /// Config keys with the value they had before.
    keys: Vec<(String, Option<String>)>,
    created_at: Option<String>,
    moved: Option<(String, String)>,
    worktree: Option<PathBuf>,
}

impl Undo {
    fn set_key(&mut self, repo: &Path, key: String, value: &str) -> Result<(), String> {
        let before = remote_branch::config_value(repo, &key).map_err(|e| e.to_string())?;
        remote_branch::set_config(repo, &key, value).map_err(|e| e.to_string())?;
        self.keys.push((key, before));
        Ok(())
    }

    /// Newest write first. Returns what could not be undone.
    fn run(self, repo: &Path, branch: &str) -> Vec<String> {
        let mut left = Vec::new();
        if let Some(path) = &self.worktree
            && !path_is_gone(path)
            && let Err(e) = remove_worktree(repo, path)
        {
            tracing::warn!(error = %e, worktree = %path.display(), "could not remove the worktree");
            left.push(format!("worktree {}", path.display()));
        }
        let mut branch_remains = false;
        if let Some(tip) = &self.created_at
            && (branch_checked_out(repo, branch) || !delete_branch_if_at(repo, branch, tip))
        {
            left.push(format!("branch {branch}"));
            branch_remains = true;
        }
        if let Some((from, to)) = &self.moved
            && (branch_checked_out(repo, branch)
                || remote_branch::move_branch(repo, branch, from, to).is_err())
        {
            left.push(format!("branch {branch} moved from {from}"));
        }
        // A created branch that stays keeps its settings, the keep mark among them.
        if branch_remains {
            return left;
        }
        for (key, before) in self.keys.into_iter().rev() {
            let restored = match &before {
                Some(value) => remote_branch::set_config(repo, &key, value),
                None => remote_branch::unset_config(repo, &key),
            };
            if restored.is_err() {
                left.push(format!("setting {key}"));
            }
        }
        left
    }
}

struct Checked<'a> {
    repo: &'a Path,
    branch: &'a str,
    folder: &'a str,
    tip: &'a str,
}

fn write_worktree(
    checked: &Checked<'_>,
    step: LocalStep,
    undo: &mut Undo,
) -> Result<PathBuf, String> {
    let Checked {
        repo,
        branch,
        folder,
        tip,
    } = *checked;
    // The mark comes first: no write may leave a branch that cleanup would delete.
    if nergal_slug(branch).is_none() {
        let key = keep_mark_key(branch);
        if remote_branch::config_value(repo, &key)
            .map_err(|e| e.to_string())?
            .is_none()
        {
            undo.set_key(repo, key, "true")?;
        }
    }
    let created = matches!(step, LocalStep::Create);
    match step {
        LocalStep::Create => {
            remote_branch::create_branch(repo, branch, tip).map_err(|e| e.to_string())?;
            undo.created_at = Some(tip.to_string());
        }
        LocalStep::FastForward { from } => {
            remote_branch::move_branch(repo, branch, tip, &from).map_err(|e| e.to_string())?;
            undo.moved = Some((from, tip.to_string()));
        }
        LocalStep::Keep => {}
    }
    let remote_key = format!("branch.{branch}.remote");
    let merge_key = format!("branch.{branch}.merge");
    let read = |key: &str| remote_branch::config_value(repo, key).map_err(|e| e.to_string());
    if created || read(&remote_key)?.is_none() || read(&merge_key)?.is_none() {
        undo.set_key(repo, remote_key, "origin")?;
        undo.set_key(repo, merge_key, &format!("refs/heads/{branch}"))?;
    }
    for dead in dead_registrations(repo, branch).map_err(|e| e.to_string())? {
        if let Some(head) = &dead.operation_head {
            tracing::warn!(branch, head = %head, worktree = %dead.path.display(), "dropping an unfinished rebase or bisect of a deleted worktree");
        }
        remove_registration(repo, &dead.path).map_err(|e| e.to_string())?;
    }
    match add_worktree_in_folder(repo, folder, branch) {
        Ok(path) => {
            undo.worktree = Some(path.clone());
            Ok(path)
        }
        Err(e) => {
            // A failing checkout hook leaves the folder and its registration behind. Only a
            // registration on this branch shows the folder is ours to remove.
            let target = repo.join(".worktrees").join("nergal").join(folder);
            let wanted = resolved(&target);
            let registered = worktree_entries(repo).is_ok_and(|entries| {
                entries
                    .iter()
                    .any(|w| resolved(&w.path) == wanted && w.branch.as_deref() == Some(branch))
            });
            if registered {
                undo.worktree = Some(target);
            }
            Err(e.to_string())
        }
    }
}

/// Returns the outcome and the repository path. `gh` carries the deadline of the
/// pull request read.
pub(crate) fn open_pr_branch_session_core(
    db: &SharedDb,
    gh: &GhBin,
    request: OpenPrBranch<'_>,
) -> Result<(PrBranchOpen, PathBuf), String> {
    let OpenPrBranch {
        workspace_id,
        pr_number,
        active_session_id,
        accepted_commit,
        fetch_limit,
        ts,
        agent_capabilities,
    } = request;
    let repo = {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard
            .workspace_repo_path(workspace_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "workspace not found".to_string())?
    };
    let _no_prompt = NoPrompt::for_cwd(Some(&repo), &EnvView::process());

    let pr = read_pr(gh, &repo, pr_number)?;
    if pr.is_cross_repository {
        return Err(format!(
            "PR #{pr_number} comes from a fork. Check it out by hand, for example with: gh pr checkout {pr_number}"
        ));
    }
    let branch = pr.head_ref_name.as_str();
    validate_ref(branch).map_err(|e| e.message)?;
    // Valid for `check-ref-format`, but git reads them as the current commit.
    if branch == "HEAD" || branch == "@" {
        return Err(format!("`{branch}` is not a valid ref name for a branch"));
    }

    let request_lock = request_lock(&repo, branch);
    let _request = request_lock.lock().unwrap_or_else(|e| e.into_inner());
    let existing = |session: Session| {
        (
            PrBranchOpen::Opened(Box::new(PrBranchSession {
                session,
                created: false,
            })),
            repo.clone(),
        )
    };
    if let Some(session) = resolve_branch(db, &repo, workspace_id, branch, active_session_id)? {
        return Ok(existing(session));
    }

    remote_branch::fetch(&repo, branch, fetch_limit).map_err(|e| match e {
        remote_branch::FetchError::NoSuchBranch => format!(
            "Branch {branch} no longer exists on origin (PR #{pr_number} is {}).",
            pr.state.to_lowercase()
        ),
        remote_branch::FetchError::TimedOut => format!(
            "Could not fetch {branch} from origin: timed out after {} seconds",
            fetch_limit.as_secs()
        ),
        remote_branch::FetchError::Failed(reason) => {
            format!("Could not fetch {branch} from origin: {reason}")
        }
    })?;

    let repo_lock = branch_repo_lock(&repo);
    let _held = repo_lock.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(session) = resolve_branch(db, &repo, workspace_id, branch, active_session_id)? {
        return Ok(existing(session));
    }

    let folder = nergal_slug(branch)
        .map(str::to_string)
        .unwrap_or_else(|| format!("pr-{pr_number}"));
    check_folder(
        &repo,
        &repo.join(".worktrees").join("nergal").join(&folder),
        branch,
    )?;
    let tip = remote_branch::tracking_tip(&repo, branch).map_err(|e| e.to_string())?;
    let head = pr.head_ref_oid.as_str();
    if head.len() < 40
        || !is_valid_commit_id(head)
        || !remote_branch::contains_commit(&repo, &tip, head).map_err(|e| e.to_string())?
    {
        return Err(format!(
            "origin does not hold the branch of PR #{pr_number}: {branch} on origin does not contain the pull request head commit."
        ));
    }
    let step = plan_local(&repo, branch, &tip)?;
    if accepted_commit != Some(tip.as_str()) {
        let files = remote_branch::launch_files(&repo, &tip).map_err(|e| e.to_string())?;
        if !files.is_empty() {
            let ask = LaunchFiles {
                branch: branch.to_string(),
                commit: tip,
                files,
            };
            return Ok((PrBranchOpen::NeedsConfirmation(ask), repo));
        }
    }
    let default_pinned_notes = {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard
            .get_obsidian_config(workspace_id)
            .ok()
            .flatten()
            .map(|c| c.default_pinned_note_paths)
            .unwrap_or_default()
    };

    let mut undo = Undo::default();
    let checked = Checked {
        repo: &repo,
        branch,
        folder: &folder,
        tip: &tip,
    };
    let opened = write_worktree(&checked, step, &mut undo).and_then(|worktree| {
        let stamp = crate::mcp::worktree_sessions::BuildStamp::next_with_ts(ts);
        let session_id = format!(
            "{}-{}-{}",
            workspace_id.chars().take(6).collect::<String>(),
            stamp.ts,
            stamp.n
        );
        let session = build_new_session(
            session_id,
            folder.clone(),
            workspace_id.to_string(),
            Some(worktree.clone()),
            Some(branch.to_string()),
            ts,
            &AgentId::claude_code(),
            agent_capabilities,
            None,
            None,
            default_pinned_notes,
        );
        finish_branch_session(db, &repo, &worktree, session)
    });
    match opened {
        Ok(session) => Ok((
            PrBranchOpen::Opened(Box::new(PrBranchSession {
                session,
                created: true,
            })),
            repo,
        )),
        Err(error) => {
            let left = undo.run(&repo, branch);
            if left.is_empty() {
                Err(error)
            } else {
                Err(format!("{error} Could not undo: {}.", left.join(", ")))
            }
        }
    }
}

#[tauri::command]
pub async fn open_pr_branch_session(
    db: State<'_, SharedDb>,
    agents: State<'_, AgentRuntimeState>,
    plan_watcher: State<'_, crate::agents::claude_code::plan::SharedPlanWatcher>,
    workspace_id: String,
    pr_number: u32,
    active_session_id: Option<String>,
    accepted_commit: Option<String>,
) -> Result<PrBranchOpen, String> {
    let db = db.inner().clone();
    let agent_id = AgentId::claude_code();
    let agent_capabilities = capabilities_for_agent_id(&agents, agent_id.as_str());
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let (opened, repo) = blocking(move || {
        open_pr_branch_session_core(
            &db,
            &GhBin::default().with_deadline(Instant::now() + PR_READ_LIMIT),
            OpenPrBranch {
                workspace_id: &workspace_id,
                pr_number,
                active_session_id: active_session_id.as_deref(),
                accepted_commit: accepted_commit.as_deref(),
                fetch_limit: FETCH_LIMIT,
                ts,
                agent_capabilities,
            },
        )
    })
    .await?;
    if let PrBranchOpen::Opened(open) = &opened
        && open.created
    {
        agents.register_session(&open.session.id, agent_id);
        extend_plan_watcher_for_session(&agents, &plan_watcher, &open.session, &repo);
    }
    Ok(opened)
}

#[cfg(all(test, unix))]
#[path = "pr_branch_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "pr_branch_launch_files_tests.rs"]
mod launch_files_tests;
