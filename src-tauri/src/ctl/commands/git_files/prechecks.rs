use serde_json::{Value, json};

use super::pins::{Want, ids_fingerprint, publish_pin, stash_row, state_pooled};
use super::plan::{active_plan, fingerprint, pending_decision};
use super::util::{
    arg_str, confine_relative, db_read, read_ctl, resolve_pooled, session_row_pooled,
};
use crate::commands::workspaces_sessions as sessions;
use crate::ctl::CtlError;
use crate::ctl::commands::blocking::{Pool, run_read};
use crate::ctl::commands::common::{detail, full_text_detail, require_window};
use crate::ctl::commands::resolve::ResolvedSession;
use crate::ctl::commands::session::check_spawn;
use crate::ctl::confine::Mode;
use crate::ctl::host::DetailLine;
use crate::ctl::precheck::PrecheckOutcome;
use crate::ctl::registry::Precheck;
use crate::ctl::spawn_guard::SpawnKind;
use crate::mcp::{CallerInfo, DaemonContext};

pub async fn run(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    check: Precheck,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    match check {
        Precheck::FrontendReady => frontend_ready(ctx, caller, args).await,
        Precheck::ResolveSession => resolve(ctx, caller, args).await,
        Precheck::ResolvePath => resolve_path(ctx, caller, args).await,
        Precheck::OpenspecWrite => openspec_write(ctx, caller, args).await,
        Precheck::PlanTarget => plan_target(ctx, caller, args).await,
        Precheck::PlanReview => plan_review(ctx, caller, args).await,
        Precheck::Cleanup => cleanup(ctx, caller, args).await,
        Precheck::GhAvailable => gh_available(ctx, caller, args).await,
        Precheck::PrMerge => pr_merge(ctx, caller, args).await,
        Precheck::PlanNoteDelete => plan_note_delete(ctx, caller, args).await,
        Precheck::SpecNoteDelete => spec_note_delete(ctx, args).await,
        Precheck::Publish => publish(ctx, caller, args, false, Want::default()).await,
        Precheck::PublishMerge => {
            let want = Want {
                target: arg_str(args, "target_branch").map(str::to_string),
                index: false,
            };
            publish(ctx, caller, args, false, want).await
        }
        Precheck::PublishCompleteMerge => {
            let want = Want {
                target: None,
                index: true,
            };
            publish(ctx, caller, args, false, want).await
        }
        Precheck::PublishGh => publish(ctx, caller, args, true, Want::default()).await,
        Precheck::PublishShip => {
            let want = Want {
                target: None,
                index: arg_str(args, "message").is_some(),
            };
            publish(ctx, caller, args, true, want).await
        }
        Precheck::StashEntry => stash_entry(ctx, caller, args).await,
        Precheck::NotesClear => notes_clear(ctx, caller, args).await,
        Precheck::SpecNotesClear => spec_notes_clear(ctx, args).await,
        Precheck::TaskScope => task_scope(ctx, caller, args).await,
        _ => Ok(PrecheckOutcome::default()),
    }
}

fn session_scoped(caller: &CallerInfo, args: &Value) -> bool {
    args.get("session_id").is_some()
        || (args.get("workspace_id").is_none() && caller.session.is_some())
}

fn pin_of(target: &ResolvedSession) -> Value {
    json!({
        "session_id": target.id,
        "cwd": target.cwd,
        "worktree_branch": target.worktree_branch,
    })
}

async fn target_lines(
    ctx: &DaemonContext,
    target: &ResolvedSession,
) -> Result<Vec<DetailLine>, CtlError> {
    let row = session_row_pooled(ctx, &target.id).await?;
    let branch = match target.worktree_branch.clone() {
        Some(branch) => branch,
        None => {
            let cwd = target.cwd.clone();
            run_read(&ctx.ctl.pools, Pool::Local, Some(&target.cwd), move || {
                crate::worktree::current_branch(&cwd).map_err(|e| e.to_string())
            })
            .await
            .unwrap_or_else(|_| "unknown".to_string())
        }
    };
    Ok(vec![
        detail("Session", &format!("{} ({})", row.name, row.id)),
        detail("Branch", &branch),
    ])
}

async fn resolved(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<(ResolvedSession, Vec<DetailLine>), CtlError> {
    let target = resolve_pooled(ctx, caller, args).await?;
    let lines = target_lines(ctx, &target).await?;
    Ok((target, lines))
}

fn with_pin(out: &mut PrecheckOutcome, extra: Value) {
    let mut pin = out.pin.take().unwrap_or_else(|| json!({}));
    if let (Some(map), Some(extra)) = (pin.as_object_mut(), extra.as_object()) {
        map.extend(extra.clone());
    }
    out.pin = Some(pin);
}

fn outcome(target: &ResolvedSession, details: Vec<DetailLine>) -> PrecheckOutcome {
    PrecheckOutcome {
        details,
        pin_session: Some(target.id.clone()),
        pin: Some(pin_of(target)),
        ..Default::default()
    }
}

async fn resolve(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    if !session_scoped(caller, args) {
        return workspace_target(ctx, args).await;
    }
    let (target, details) = resolved(ctx, caller, args).await?;
    Ok(outcome(&target, details))
}

async fn workspace_target(ctx: &DaemonContext, args: &Value) -> Result<PrecheckOutcome, CtlError> {
    let text = |key: &str| args.get(key).and_then(Value::as_str);
    let Some(workspace) = text("workspace_id") else {
        return Ok(PrecheckOutcome::default());
    };
    let wanted = workspace.to_string();
    let found = db_read(ctx, move |db| {
        Ok(db
            .get_workspaces()?
            .into_iter()
            .find(|row| row.id == wanted))
    })
    .await?;
    let shown = match found {
        Some(row) => format!("{} ({})", row.name, row.id),
        None => workspace.to_string(),
    };
    let mut details = vec![detail("Workspace", &shown)];
    if let Some(branch) = text("branch") {
        details.push(detail("Branch", branch));
    }
    Ok(PrecheckOutcome {
        details,
        ..Default::default()
    })
}

async fn resolve_path(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let (target, mut details) = resolved(ctx, caller, args).await?;
    let mut resolved_path = None;
    let path = ["file_path", "path"]
        .iter()
        .find_map(|key| args.get(*key).and_then(Value::as_str));
    if let Some(path) = path {
        let writes = args.get("content").is_some() || args.get("merged").is_some();
        let mode = if writes { Mode::Write } else { Mode::Read };
        let (_, relative) = confine_relative(ctx, &target.cwd, path, mode).await?;
        details.push(detail("Path", &relative));
        resolved_path = Some(relative.clone());
        if let Some(text) = args
            .get("content")
            .or_else(|| args.get("merged"))
            .and_then(Value::as_str)
        {
            details.extend(content_details(Some(&relative), text));
        }
    }
    let mut out = outcome(&target, details);
    if let Some(relative) = resolved_path {
        with_pin(&mut out, json!({"path": relative}));
    }
    Ok(out)
}

async fn openspec_write(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let (target, mut details) = resolved(ctx, caller, args).await?;
    let text = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or_default();
    let (change, path) = (text("change"), text("path"));
    let file = super::openspec::vet_write(ctx, &target.id, change, path).await?;
    details.push(detail("Artifact", &format!("{change}/{path}")));
    details.extend(content_details(None, text("content")));
    let mut out = outcome(&target, details);
    with_pin(&mut out, json!({"path": file.to_string_lossy()}));
    Ok(out)
}

async fn frontend_ready(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    require_window(ctx)?;
    let workspace = args
        .get("workspace_id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let repo = super::branch::workspace_repo(ctx, workspace).await?;
    check_spawn(ctx, caller, workspace, &repo, SpawnKind::Create).await?;
    let branch = args
        .get("branch")
        .and_then(Value::as_str)
        .unwrap_or_default();
    Ok(PrecheckOutcome {
        details: vec![detail("Workspace", workspace), detail("Branch", branch)],
        ..Default::default()
    })
}

async fn require_gh(ctx: &DaemonContext) -> Result<(), CtlError> {
    let gh = ctx.ctl.gh.clone();
    let resolves = read_ctl(ctx, None, move || Ok(gh.resolves())).await?;
    if resolves {
        return Ok(());
    }
    Err(CtlError::new(
        "gh_unavailable",
        "the GitHub CLI (`gh`) is not installed",
    ))
}

async fn gh_available(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let outcome_ = if session_scoped(caller, args) {
        let (target, details) = resolved(ctx, caller, args).await?;
        outcome(&target, details)
    } else {
        PrecheckOutcome::default()
    };
    require_gh(ctx).await?;
    Ok(outcome_)
}

async fn pr_merge(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    require_gh(ctx).await?;
    let number = args
        .get("pr_number")
        .and_then(Value::as_u64)
        .ok_or_else(|| CtlError::new("invalid_args", "`pr_number` is required"))?;
    let workspace_scoped = args.get("workspace_id").is_some();
    let (mut outcome_, cwd, session_branch) = if workspace_scoped {
        let workspace = args
            .get("workspace_id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let repo = super::branch::workspace_repo(ctx, workspace).await?;
        let details = vec![detail("Workspace", workspace)];
        (
            PrecheckOutcome {
                details,
                ..Default::default()
            },
            repo,
            None,
        )
    } else {
        let (target, details) = resolved(ctx, caller, args).await?;
        let branch = match target.worktree_branch.clone() {
            Some(branch) => Some(branch),
            None => {
                let cwd = target.cwd.clone();
                run_read(&ctx.ctl.pools, Pool::Local, Some(&target.cwd), move || {
                    crate::worktree::current_branch(&cwd).map_err(|e| e.to_string())
                })
                .await
                .ok()
            }
        };
        (outcome(&target, details), target.cwd.clone(), branch)
    };
    let (gh, number_arg) = (super::ship::read_gh(ctx), number.to_string());
    let pool_cwd = cwd.clone();
    let view = run_read(&ctx.ctl.pools, Pool::Network, Some(&pool_cwd), move || {
        let fields = "title,author,headRefName,baseRefName,headRefOid,isCrossRepository";
        let out = gh
            .run(&["pr", "view", &number_arg, "--json", fields], &cwd)
            .map_err(|e| format!("failed to invoke gh: {e}"))?;
        if !out.success {
            return Err(format!("gh pr view failed: {}", out.stderr.trim()));
        }
        Ok(out.stdout)
    })
    .await?;
    let info: Value = serde_json::from_str(&view).unwrap_or(Value::Null);
    let field = |name: &str| info.get(name).and_then(Value::as_str).unwrap_or_default();
    let head_ref = field("headRefName");
    let oid = field("headRefOid");
    if oid.is_empty() || (!workspace_scoped && head_ref.is_empty()) {
        return Err(CtlError::new(
            "failed",
            format!(
                "gh did not report the head commit or branch of pull request {number}; refusing to merge without pinning it"
            ),
        ));
    }
    if !workspace_scoped {
        let own_branch = session_branch.as_deref() == Some(head_ref);
        let from_fork = info.get("isCrossRepository").and_then(Value::as_bool) == Some(true);
        if !own_branch || from_fork {
            return Err(CtlError::new(
                "invalid_args",
                format!("pull request {number} is not the pull request of this session branch"),
            ));
        }
    }
    let author = info
        .get("author")
        .and_then(|a| a.get("login"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    outcome_.details.push(detail(
        "Pull request",
        &format!("#{number} {}", field("title")),
    ));
    outcome_.details.push(detail("Author", author));
    outcome_.details.push(detail(
        "Merges",
        &format!("{head_ref} into {}", field("baseRefName")),
    ));
    outcome_.details.push(detail("Head commit", oid));
    let mut pin = outcome_.pin.take().unwrap_or_else(|| json!({}));
    if let Some(map) = pin.as_object_mut() {
        map.insert("pr_number".into(), json!(number));
        map.insert("head_oid".into(), json!(oid));
    }
    outcome_.pin = Some(pin);
    Ok(outcome_)
}

fn first_heading(content: &str) -> String {
    content
        .lines()
        .find(|line| line.starts_with('#'))
        .or_else(|| content.lines().find(|line| !line.trim().is_empty()))
        .unwrap_or_default()
        .to_string()
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

async fn plan_target(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let (target, mut details) = resolved(ctx, caller, args).await?;
    let active = active_plan(ctx, &target.id)
        .ok_or_else(|| CtlError::new("no_plan", "this session has no plan to save into"))?;
    details.push(detail(
        "Plan",
        &format!("{} ({} plan)", active.path.display(), active.slot),
    ));
    let mut out = outcome(&target, details);
    out.pin = Some(json!({"slot": active.slot, "path": active.path}));
    Ok(out)
}

async fn applies_to_claude(ctx: &DaemonContext, session_id: &str) -> Result<(), CtlError> {
    let agent = match ctx.agents.resolve(session_id) {
        Some(agent) => agent.as_str().to_string(),
        None => session_row_pooled(ctx, session_id).await?.agent_id,
    };
    if agent == "claude-code" {
        return Ok(());
    }
    Err(CtlError::new(
        "not_applicable",
        "only Claude Code sessions have a plan review",
    ))
}

async fn plan_review(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let (target, mut details) = resolved(ctx, caller, args).await?;
    applies_to_claude(ctx, &target.id).await?;
    let decision = pending_decision(ctx, &target.id).ok_or_else(|| {
        CtlError::new(
            "no_pending_review",
            "no plan review is waiting for a decision",
        )
    })?;
    let rejecting = args.get("feedback").is_some();
    let active = active_plan(ctx, &target.id);
    if !rejecting && active.is_none() {
        return Err(CtlError::new(
            "plan_unknown",
            "the plan under review could not be found, so it cannot be approved",
        ));
    }
    let mut pin = json!({"decision_path": decision, "plan_path": null, "sha256": ""});
    if let Some(plan) = &active {
        let sha = fingerprint(&plan.content);
        details.push(detail("Plan file", &file_name(&plan.path)));
        details.push(detail("Plan heading", &first_heading(&plan.content)));
        details.push(detail("Plan fingerprint", &sha[..8]));
        pin = json!({"decision_path": decision, "plan_path": plan.path, "sha256": sha});
    }
    let mut out = outcome(&target, details);
    out.pin = Some(pin);
    Ok(out)
}

async fn cleanup(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    require_window(ctx)?;
    let id = args
        .get("session_id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if caller.session.as_deref() == Some(id) {
        return Err(CtlError::new(
            "self_target",
            "a session cannot clean itself up; ask another session or the user",
        ));
    }
    let row = session_row_pooled(ctx, id).await?;
    let (db, sid) = (ctx.db.clone(), id.to_string());
    let guard_db = db.clone();
    let guard_id = sid.clone();
    run_read(&ctx.ctl.pools, Pool::Local, None, move || {
        let db = guard_db.lock().map_err(|e| e.to_string())?;
        sessions::refuse_last_root_session(&db, &guard_id)
    })
    .await?;
    let preview = run_read(
        &ctx.ctl.pools,
        Pool::Local,
        row.worktree_path.as_deref(),
        move || sessions::cleanup_preview_core(&db, &sid),
    )
    .await?;
    let mut details = vec![detail("Session", &format!("{} ({})", row.name, row.id))];
    if let Some(branch) = &preview.branch {
        details.push(detail("Branch", branch));
    }
    details.push(detail(
        "Not merged",
        &format!(
            "{} commits not in {}",
            preview.commits_not_in_target, preview.target
        ),
    ));
    details.push(detail(
        "Worktree",
        &format!(
            "uncommitted changes: {}",
            if preview.dirty { "yes" } else { "no" }
        ),
    ));
    Ok(PrecheckOutcome {
        details,
        pin: Some(json!({
            "cleanup_session": id,
            "commits": preview.commits_not_in_target,
            "dirty": preview.dirty,
            "branch": preview.branch,
        })),
        ..Default::default()
    })
}

const HUMAN_NOTE: &str = "The note was written by the user in the panel, not added through ctl, so deleting it removes the user's own review text.";
const NOTE_PREVIEW_CHARS: usize = 80;

fn added_through_ctl(start_meta: &str) -> bool {
    serde_json::from_str::<Value>(start_meta)
        .ok()
        .is_some_and(|meta| meta.get("origin").is_some())
}

fn note_details(target: &str, content: &str) -> Vec<DetailLine> {
    let preview: String = content.chars().take(NOTE_PREVIEW_CHARS).collect();
    let cut = if content.chars().count() > NOTE_PREVIEW_CHARS {
        format!("{preview}...")
    } else {
        preview
    };
    vec![detail("Note target", target), detail("Note", &cut)]
}

async fn plan_note_delete(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let (target, mut details) = resolved(ctx, caller, args).await?;
    let id = args
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let session_id = target.id.clone();
    let note = db_read(ctx, move |db| {
        Ok(db
            .get_annotations(&session_id)?
            .into_iter()
            .find(|row| row.id == id))
    })
    .await?;
    let mut out = outcome(&target, Vec::new());
    if let Some(note) = note
        && !added_through_ctl(&note.start_meta)
    {
        details.extend(note_details(&note.target, &note.content));
        out.force_destructive = Some(HUMAN_NOTE);
    }
    out.details = details;
    Ok(out)
}

async fn spec_note_delete(ctx: &DaemonContext, args: &Value) -> Result<PrecheckOutcome, CtlError> {
    let id = args
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let note = db_read(ctx, move |db| {
        let Some(key) = db.spec_annotation_key(&id)? else {
            return Ok(None);
        };
        Ok(db
            .get_spec_annotations(&key)?
            .into_iter()
            .find(|row| row.id == id))
    })
    .await?;
    let Some(note) = note.filter(|note| !added_through_ctl(&note.start_meta)) else {
        return Ok(PrecheckOutcome::default());
    };
    Ok(PrecheckOutcome {
        force_destructive: Some(HUMAN_NOTE),
        details: note_details(&note.target, &note.content),
        ..Default::default()
    })
}

const TAIL_CHARS: usize = 160;
const RUNS_AS_CODE_DIRS: [&str; 4] = [".husky/", ".githooks/", ".github/workflows/", "scripts/"];
const RUNS_AS_CODE_NAMES: [&str; 7] = [
    "Makefile",
    "justfile",
    "Dockerfile",
    "package.json",
    "build.rs",
    ".gitlab-ci.yml",
    ".pre-commit-config.yaml",
];

fn runs_as_code(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    RUNS_AS_CODE_DIRS
        .iter()
        .any(|dir| path.starts_with(dir) || path.contains(&format!("/{dir}")))
        || RUNS_AS_CODE_NAMES.contains(&name)
        || [".sh", ".bash", ".zsh"]
            .iter()
            .any(|ext| name.ends_with(ext))
}

/// The argument body cuts long text at its start, so the dialog adds the end, the size and a
/// hash: a payload placed after a harmless opening cannot hide from the person approving.
fn content_details(path: Option<&str>, content: &str) -> Vec<DetailLine> {
    let chars = content.chars().count();
    let tail: String = content
        .chars()
        .skip(chars.saturating_sub(TAIL_CHARS))
        .collect();
    let mut lines = vec![
        detail("Bytes", &content.len().to_string()),
        detail("Lines", &content.lines().count().to_string()),
        detail("SHA-256", &fingerprint(content)[..16]),
        full_text_detail("Ends with", &tail),
    ];
    if path.is_some_and(runs_as_code) {
        lines.push(detail(
            "Runs as code",
            "a hook, CI or script path: its content runs the next time it is triggered",
        ));
    }
    lines
}

fn short(oid: &str) -> &str {
    oid.get(..7).unwrap_or(oid)
}

async fn publish(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    needs_gh: bool,
    want: Want,
) -> Result<PrecheckOutcome, CtlError> {
    let (target, mut details) = resolved(ctx, caller, args).await?;
    if needs_gh {
        require_gh(ctx).await?;
    }
    let state = state_pooled(ctx, &target.cwd, want).await?;
    details.push(detail(
        "Head commit",
        &format!("{} {}", short(&state.head), state.subject),
    ));
    if let Some(index) = &state.index {
        details.push(detail("Staged files", &index.staged.to_string()));
    }
    let mut out = outcome(&target, details);
    with_pin(&mut out, publish_pin(&state));
    Ok(out)
}

async fn stash_entry(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let (target, mut details) = resolved(ctx, caller, args).await?;
    let index = args
        .get("index")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| CtlError::new("invalid_args", "`index` must be a non-negative integer"))?;
    let cwd = target.cwd.clone();
    let row = read_ctl(ctx, Some(&target.cwd), move || Ok(stash_row(&cwd, index))).await?;
    let row = row.ok_or_else(|| {
        CtlError::new(
            "invalid_args",
            format!("there is no stash at index {index}"),
        )
    })?;
    details.push(detail("Stash", &format!("stash@{{{index}}}")));
    details.push(detail("Stash commit", short(&row.sha)));
    details.push(detail("Stash message", &row.subject));
    let mut out = outcome(&target, details);
    with_pin(&mut out, json!({"stash_sha": row.sha}));
    Ok(out)
}

async fn notes_clear(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let (target, mut details) = resolved(ctx, caller, args).await?;
    let session_id = target.id.clone();
    let notes = db_read(ctx, move |db| db.get_annotations(&session_id)).await?;
    details.push(detail("Notes", &notes.len().to_string()));
    let mut out = outcome(&target, details);
    let sha = ids_fingerprint(notes.iter().map(|note| note.id.as_str()));
    with_pin(&mut out, json!({"notes_sha": sha}));
    Ok(out)
}

async fn spec_notes_clear(ctx: &DaemonContext, args: &Value) -> Result<PrecheckOutcome, CtlError> {
    let key = args
        .get("spec_key")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let lookup = key.clone();
    let notes = db_read(ctx, move |db| db.get_spec_annotations(&lookup)).await?;
    let sha = ids_fingerprint(notes.iter().map(|note| note.id.as_str()));
    Ok(PrecheckOutcome {
        details: vec![
            detail("Spec key", &key),
            detail("Notes", &notes.len().to_string()),
        ],
        pin: Some(json!({"notes_sha": sha})),
        ..Default::default()
    })
}

async fn task_scope(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let (target, mut details) = resolved(ctx, caller, args).await?;
    let session_id = target.id.clone();
    let tasks = db_read(ctx, move |db| db.get_visible_tasks(&session_id)).await?;
    let completed: Vec<&str> = tasks
        .iter()
        .filter(|task| task.status == crate::tasks::TaskStatus::Completed)
        .map(|task| task.id.as_str())
        .collect();
    match args.get("task_id").and_then(Value::as_str) {
        Some(id) => {
            let subject = tasks
                .iter()
                .find(|task| task.id == id)
                .map_or("not found", |task| task.subject.as_str());
            details.push(detail("Task", &format!("{id} {subject}")));
        }
        None => details.push(detail(
            "Tasks",
            &format!("{} visible, {} completed", tasks.len(), completed.len()),
        )),
    }
    let mut out = outcome(&target, details);
    let all = ids_fingerprint(tasks.iter().map(|task| task.id.as_str()));
    let done = ids_fingerprint(completed.iter().copied());
    with_pin(&mut out, json!({"tasks_sha": all, "completed_sha": done}));
    Ok(out)
}
