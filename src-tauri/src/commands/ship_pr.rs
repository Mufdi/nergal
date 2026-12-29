use tauri::State;

use super::shared::blocking;

use super::shared::{resolve_session_base, resolve_session_branch, resolve_session_cwd};
use crate::db::SharedDb;
use crate::worktree::GhBin;

/// Summary of a single PR rendered in the GitPanel PRs sidebar list.
#[derive(Clone, serde::Serialize)]
pub struct PrSummary {
    pub number: u32,
    pub title: String,
    pub state: String,
    pub url: String,
    pub base_ref_name: String,
    pub head_ref_name: String,
    pub updated_at: String,
    /// Empty when `gh` sends none, so the row still shows.
    pub head_ref_oid: String,
}

pub(super) fn workspace_repo(
    db: &SharedDb,
    workspace_id: &str,
) -> Result<std::path::PathBuf, String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    db.workspace_repo_path(workspace_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "workspace not found".to_string())
}

/// List the workspace's pull requests via `gh pr list`. Ordered with OPEN
/// first (by `updatedAt` desc), then MERGED/CLOSED. Capped at 20.
#[tauri::command]
pub async fn list_prs(
    db: State<'_, SharedDb>,
    workspace_id: String,
) -> Result<Vec<PrSummary>, String> {
    let db = db.inner().clone();
    blocking(move || list_prs_blocking(&db, workspace_id, &GhBin::default())).await
}

pub(crate) fn list_prs_blocking(
    db: &SharedDb,
    workspace_id: String,
    gh: &GhBin,
) -> Result<Vec<PrSummary>, String> {
    let repo_path = workspace_repo(db, &workspace_id)?;

    let output = gh
        .run(
            &[
                "pr",
                "list",
                "--state",
                "all",
                "--limit",
                "20",
                "--json",
                "number,title,state,url,baseRefName,headRefName,updatedAt,headRefOid",
            ],
            &repo_path,
        )
        .map_err(|e| format!("failed to invoke gh: {e}"))?;

    if output.timed_out {
        return Err("gh pr list timed out".to_string());
    }
    if !output.success {
        return Err(format!("gh pr list failed: {}", output.stderr));
    }

    let raw: Vec<serde_json::Value> = serde_json::from_str(&output.stdout).unwrap_or_default();

    let mut prs: Vec<PrSummary> = raw
        .into_iter()
        .filter_map(|v| {
            Some(PrSummary {
                number: v.get("number")?.as_u64()? as u32,
                title: v.get("title")?.as_str()?.to_owned(),
                state: v.get("state")?.as_str()?.to_owned(),
                url: v.get("url")?.as_str()?.to_owned(),
                base_ref_name: v.get("baseRefName")?.as_str()?.to_owned(),
                head_ref_name: v.get("headRefName")?.as_str()?.to_owned(),
                updated_at: v.get("updatedAt")?.as_str()?.to_owned(),
                head_ref_oid: v
                    .get("headRefOid")
                    .and_then(|head| head.as_str())
                    .unwrap_or_default()
                    .to_owned(),
            })
        })
        .collect();

    // OPEN first, then everything else; within each bucket, newest update first.
    prs.sort_by(|a, b| {
        let a_open = a.state == "OPEN";
        let b_open = b.state == "OPEN";
        b_open
            .cmp(&a_open)
            .then_with(|| b.updated_at.cmp(&a.updated_at))
    });

    Ok(prs)
}

/// Fetch the PR's unified diff via `gh pr diff <num>`. Returned text is
/// parsed by the frontend into chunks for rendering and chunk-by-chunk
/// navigation. Errors from `gh` are surfaced verbatim so the inline error
/// path in the PR Viewer can show them.
#[tauri::command]
pub async fn get_pr_diff(
    db: State<'_, SharedDb>,
    workspace_id: String,
    pr_number: u32,
) -> Result<String, String> {
    let db = db.inner().clone();
    blocking(move || pr_diff_core(&db, &workspace_id, pr_number, &GhBin::default())).await
}

pub(crate) fn pr_diff_core(
    db: &SharedDb,
    workspace_id: &str,
    pr_number: u32,
    gh: &GhBin,
) -> Result<String, String> {
    let repo_path = workspace_repo(db, workspace_id)?;

    let output = gh
        .run(&["pr", "diff", &pr_number.to_string()], &repo_path)
        .map_err(|e| format!("failed to invoke gh: {e}"))?;

    if output.timed_out {
        return Err("gh pr diff timed out".to_string());
    }
    if !output.success {
        return Err(format!("gh pr diff failed: {}", output.stderr));
    }

    Ok(output.stdout)
}

/// CI checks for an arbitrary PR (workspace-scoped, not session-scoped). Used
/// by the PR Viewer header where the active session may not be the one that
/// owns the PR.
#[tauri::command]
pub async fn get_pr_checks(
    db: State<'_, SharedDb>,
    workspace_id: String,
    pr_number: u32,
) -> Result<crate::worktree::PrChecks, String> {
    let db = db.inner().clone();
    blocking(move || pr_checks_core(&db, &workspace_id, pr_number, &GhBin::default())).await
}

pub(crate) fn pr_checks_core(
    db: &SharedDb,
    workspace_id: &str,
    pr_number: u32,
    gh: &GhBin,
) -> Result<crate::worktree::PrChecks, String> {
    let repo_path = workspace_repo(db, workspace_id)?;
    crate::worktree::pr_checks(gh, &repo_path, pr_number).map_err(|e| e.to_string())
}

/// Merge a PR via `gh pr merge <number>`. `strategy` is one of `squash`
/// (default, matches the project's PR convention), `merge`, or `rebase`.
/// Workspace-scoped (not session-scoped) so the PR Viewer can drive merges
/// for any PR the user clicks into, regardless of which session is active.
/// On `mergeable=false` (typically a conflict), the returned error string
/// contains `mergeable=false` so the frontend can switch to opening the
/// conflicts tab instead of just toasting the failure.
#[tauri::command]
pub async fn gh_pr_merge(
    db: State<'_, SharedDb>,
    workspace_id: String,
    pr_number: u32,
    strategy: Option<String>,
) -> Result<(), String> {
    let db = db.inner().clone();
    blocking(move || {
        gh_pr_merge_core(
            &db,
            &workspace_id,
            pr_number,
            strategy.as_deref(),
            &GhBin::default(),
        )
    })
    .await
}

pub(crate) fn gh_pr_merge_core(
    db: &SharedDb,
    workspace_id: &str,
    pr_number: u32,
    strategy: Option<&str>,
    gh: &GhBin,
) -> Result<(), String> {
    gh_pr_merge_core_at(db, workspace_id, pr_number, strategy, gh, None)
}

pub(crate) fn gh_pr_merge_core_at(
    db: &SharedDb,
    workspace_id: &str,
    pr_number: u32,
    strategy: Option<&str>,
    gh: &GhBin,
    match_head: Option<&str>,
) -> Result<(), String> {
    let strategy = strategy.unwrap_or("squash");
    if !matches!(strategy, "squash" | "merge" | "rebase") {
        return Err(format!("unknown merge strategy: {strategy}"));
    }

    let cwd = workspace_repo(db, workspace_id)?;
    let strategy_flag = format!("--{strategy}");
    let pr_arg = pr_number.to_string();

    if let Ok(view) = gh.run(&["pr", "view", &pr_arg, "--json", "mergeable"], &cwd)
        && view.success
        && serde_json::from_str::<serde_json::Value>(&view.stdout)
            .ok()
            .and_then(|v| {
                v.get("mergeable")
                    .and_then(|m| m.as_str().map(str::to_owned))
            })
            .as_deref()
            == Some("CONFLICTING")
    {
        return Err(format!(
            "mergeable=false: pull request {pr_number} has merge conflicts"
        ));
    }

    let mut merge_args = vec!["pr", "merge", pr_arg.as_str(), strategy_flag.as_str()];
    if let Some(oid) = match_head {
        merge_args.extend(["--match-head-commit", oid]);
    }
    let output = gh
        .run(&merge_args, &cwd)
        .map_err(|e| format!("failed to invoke gh: {e}"))?;

    if !output.success {
        let stderr = output.stderr;
        // Marker the frontend can grep for to route to the conflicts tab
        // instead of a generic error toast.
        if stderr.contains("not mergeable") || stderr.contains("merge conflict") {
            return Err(format!("mergeable=false: {stderr}"));
        }
        return Err(format!("gh pr merge failed: {stderr}"));
    }

    Ok(())
}

#[tauri::command]
pub async fn get_pr_status(
    db: State<'_, SharedDb>,
    session_id: String,
) -> Result<Option<crate::worktree::PrInfo>, String> {
    let db = db.inner().clone();
    blocking(move || get_pr_status_blocking(&db, session_id, &GhBin::default())).await
}

pub(crate) fn get_pr_status_blocking(
    db: &SharedDb,
    session_id: String,
    gh: &GhBin,
) -> Result<Option<crate::worktree::PrInfo>, String> {
    let (cwd, worktree_branch) = {
        let db = db.lock().map_err(|e| e.to_string())?;

        let Some(session) = db
            .find_session(&session_id)
            .map_err(|e: anyhow::Error| e.to_string())?
        else {
            return Err("session not found".into());
        };

        let cwd = resolve_session_cwd(&db, &session_id)?;
        (cwd, session.worktree_branch)
    }; // guard dropped here

    // Sessions without a worktree (e.g., working directly on main or a
    // user-created feature branch) still benefit from PR detection — fall
    // back to whatever branch the cwd is currently on.
    let branch_owned;
    let branch: &str = match worktree_branch.as_deref() {
        Some(b) => b,
        None => {
            branch_owned = crate::worktree::current_branch(&cwd).map_err(|e| e.to_string())?;
            &branch_owned
        }
    };
    crate::worktree::pr_status(gh, &cwd, branch).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_pr(
    db: State<'_, SharedDb>,
    session_id: String,
    title: String,
    body: String,
) -> Result<crate::worktree::PrInfo, String> {
    create_pr_core(db.inner(), &session_id, &title, &body, &GhBin::default())
}

pub(crate) fn create_pr_core(
    db: &SharedDb,
    session_id: &str,
    title: &str,
    body: &str,
    gh: &GhBin,
) -> Result<crate::worktree::PrInfo, String> {
    // Extract everything under a short guard, then drop it before the
    // network-bound list_branches / create_pr calls below.
    let (cwd, branch, repo_path) = {
        let db = db.lock().map_err(|e| e.to_string())?;

        let Some(session) = db
            .find_session(session_id)
            .map_err(|e: anyhow::Error| e.to_string())?
        else {
            return Err("session not found".into());
        };

        let Some(branch) = session.worktree_branch.clone() else {
            return Err("session has no worktree branch".into());
        };

        let cwd = resolve_session_cwd(&db, session_id)?;

        let repo_path = db
            .workspace_repo_path(&session.workspace_id)
            .map_err(|e: anyhow::Error| e.to_string())?
            .ok_or("workspace not found")?;

        (cwd, branch, repo_path)
    };

    let branches = crate::worktree::list_branches(&repo_path).map_err(|e| e.to_string())?;
    let base = if branches.iter().any(|b| b == "main") {
        "main"
    } else {
        "master"
    };

    crate::worktree::create_pr(gh, &cwd, &branch, base, title, body).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn complete_pending_merge(
    db: State<'_, SharedDb>,
    session_id: String,
) -> Result<String, String> {
    complete_pending_merge_core(db.inner(), &session_id)
}

pub(crate) fn complete_pending_merge_core(
    db: &SharedDb,
    session_id: &str,
) -> Result<String, String> {
    let cwd = {
        let db = db.lock().map_err(|e| e.to_string())?;
        resolve_session_cwd(&db, session_id)?
    };
    crate::worktree::complete_pending_merge(&cwd).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn has_pending_merge(
    db: State<'_, SharedDb>,
    session_id: String,
) -> Result<bool, String> {
    let db = db.inner().clone();
    blocking(move || has_pending_merge_blocking(&db, session_id)).await
}

pub(crate) fn has_pending_merge_blocking(
    db: &SharedDb,
    session_id: String,
) -> Result<bool, String> {
    let cwd = {
        let db = db.lock().map_err(|e| e.to_string())?;
        resolve_session_cwd(&db, &session_id)?
    };
    Ok(crate::worktree::has_pending_merge(&cwd))
}

#[tauri::command]
pub fn enable_pr_auto_merge(
    db: State<'_, SharedDb>,
    session_id: String,
    pr_number: u32,
) -> Result<(), String> {
    enable_auto_merge_core(db.inner(), &session_id, pr_number, &GhBin::default())
}

pub(crate) fn enable_auto_merge_core(
    db: &SharedDb,
    session_id: &str,
    pr_number: u32,
    gh: &GhBin,
) -> Result<(), String> {
    enable_auto_merge_core_at(db, session_id, pr_number, gh, None)
}

pub(crate) fn enable_auto_merge_core_at(
    db: &SharedDb,
    session_id: &str,
    pr_number: u32,
    gh: &GhBin,
    match_head: Option<&str>,
) -> Result<(), String> {
    let cwd = {
        let db = db.lock().map_err(|e| e.to_string())?;
        resolve_session_cwd(&db, session_id)?
    };
    crate::worktree::enable_pr_auto_merge_at(gh, &cwd, pr_number, match_head)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn gh_available() -> bool {
    crate::worktree::gh_available(&GhBin::default())
}

#[tauri::command]
pub async fn get_pr_preview_data(
    db: State<'_, SharedDb>,
    session_id: String,
) -> Result<crate::worktree::PrPreviewData, String> {
    let db = db.inner().clone();
    blocking(move || get_pr_preview_data_blocking(&db, session_id)).await
}

pub(crate) fn get_pr_preview_data_blocking(
    db: &SharedDb,
    session_id: String,
) -> Result<crate::worktree::PrPreviewData, String> {
    let (cwd, base) = {
        let db = db.lock().map_err(|e| e.to_string())?;
        (
            resolve_session_cwd(&db, &session_id)?,
            resolve_session_base(&db, &session_id)?,
        )
    };
    crate::worktree::pr_preview_data(&cwd, &base, "HEAD").map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn poll_pr_checks(
    db: State<'_, SharedDb>,
    session_id: String,
) -> Result<Option<crate::worktree::PrChecks>, String> {
    let db = db.inner().clone();
    blocking(move || poll_pr_checks_blocking(&db, session_id, &GhBin::default())).await
}

pub(crate) fn poll_pr_checks_blocking(
    db: &SharedDb,
    session_id: String,
    gh: &GhBin,
) -> Result<Option<crate::worktree::PrChecks>, String> {
    let (cwd, branch) = {
        let db = db.lock().map_err(|e| e.to_string())?;
        (
            resolve_session_cwd(&db, &session_id)?,
            resolve_session_branch(&db, &session_id)?,
        )
    };
    let Some(pr) = crate::worktree::pr_status(gh, &cwd, &branch).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    if pr.state != "OPEN" {
        return Ok(None);
    }
    crate::worktree::pr_checks(gh, &cwd, pr.number)
        .map(Some)
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)] // Tauri command surface — collapsing to a struct breaks the JS call shape.
pub async fn git_ship(
    app: tauri::AppHandle,
    db: State<'_, SharedDb>,
    session_id: String,
    message: Option<String>,
    pr_title: String,
    pr_body: String,
    auto_merge: Option<bool>,
    target_branch: Option<String>,
) -> Result<crate::worktree::ShipResult, String> {
    use tauri::Emitter;

    let db = db.inner().clone();
    blocking(move || {
        let sid = session_id.clone();
        let stage_app = app.clone();
        let on_stage = move |stage: crate::worktree::ShipStage, ok: bool| {
            let _ = stage_app.emit(
                "ship:progress",
                serde_json::json!({
                    "session_id": sid,
                    "stage": stage.as_str(),
                    "ok": ok,
                }),
            );
        };
        let auto_sid = session_id.clone();
        let on_auto_merge = move |ok: bool| {
            let _ = app.emit(
                "ship:progress",
                serde_json::json!({ "session_id": auto_sid, "stage": "auto-merge", "ok": ok }),
            );
        };
        git_ship_core(
            &db,
            &session_id,
            &ShipArgs {
                message: message.as_deref(),
                pr_title: &pr_title,
                pr_body: &pr_body,
                auto_merge: auto_merge.unwrap_or(false),
                target_branch: target_branch.as_deref(),
            },
            &GhBin::default(),
            &on_stage,
            &on_auto_merge,
        )
    })
    .await
}

pub(crate) struct ShipArgs<'a> {
    pub message: Option<&'a str>,
    pub pr_title: &'a str,
    pub pr_body: &'a str,
    pub auto_merge: bool,
    pub target_branch: Option<&'a str>,
}

pub(crate) fn git_ship_core(
    db: &SharedDb,
    session_id: &str,
    args: &ShipArgs<'_>,
    gh: &GhBin,
    on_stage: &dyn Fn(crate::worktree::ShipStage, bool),
    on_auto_merge: &dyn Fn(bool),
) -> Result<crate::worktree::ShipResult, String> {
    // Extract everything under a short guard, then drop it before the
    // git/network work below (branch/base resolution can shell out to git,
    // and worktree::ship pushes + calls gh).
    let (cwd, worktree_branch, repo_path) = {
        let db = db.lock().map_err(|e| e.to_string())?;
        let cwd = resolve_session_cwd(&db, session_id)?;
        let Some(session) = db
            .find_session(session_id)
            .map_err(|e: anyhow::Error| e.to_string())?
        else {
            return Err("session not found".into());
        };
        let repo_path = db
            .workspace_repo_path(&session.workspace_id)
            .map_err(|e: anyhow::Error| e.to_string())?
            .ok_or("workspace not found")?;
        (cwd, session.worktree_branch, repo_path)
    };

    let branch = match worktree_branch {
        Some(b) => b,
        None => crate::worktree::current_branch(&cwd).map_err(|e| e.to_string())?,
    };

    // Frontend override (PR target picker on Step 2) wins over the
    // session's resolved base when supplied; otherwise fall back to
    // the workspace default.
    let base = match args.target_branch.map(str::trim).filter(|s| !s.is_empty()) {
        Some(override_base) => override_base.to_string(),
        None => {
            let branches = crate::worktree::list_branches(&repo_path).map_err(|e| e.to_string())?;
            if branches.iter().any(|b| b == "main") {
                "main".to_string()
            } else {
                "master".to_string()
            }
        }
    };
    let result = crate::worktree::ship(
        gh,
        &cwd,
        &branch,
        &base,
        args.message,
        args.pr_title,
        args.pr_body,
        on_stage,
    )
    .map_err(|e| e.to_string())?;

    if args.auto_merge && result.pr_info.number > 0 {
        let enabled = crate::worktree::enable_pr_auto_merge(gh, &cwd, result.pr_info.number);
        on_auto_merge(enabled.is_ok());
        if let Err(e) = enabled {
            return Err(format!("PR created but auto-merge failed: {e}"));
        }
    }

    Ok(result)
}

#[cfg(test)]
#[path = "ship_pr_core_tests.rs"]
mod ship_pr_core_tests;

#[cfg(all(test, unix))]
#[path = "ship_pr_list_tests.rs"]
mod ship_pr_list_tests;
