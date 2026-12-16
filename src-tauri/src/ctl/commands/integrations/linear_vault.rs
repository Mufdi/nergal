use serde::Serialize;
use serde_json::{Value, json};

use super::obsidian::{Scope, no_vault, workspace_scope};
use crate::ctl::CtlError;
use crate::ctl::commands::common::{detail, multiline_detail};
use crate::ctl::commands::git_files::util::{Out, arg_str, json_of, need, read_ctl};
use crate::ctl::precheck::PrecheckOutcome;
use crate::linear::vault_notes::{self, VaultIssueView};
use crate::mcp::DaemonContext;

const REASON: &str = "The call replaces the body of an archived Linear note in your Obsidian vault; the frontmatter stays, but the old body is gone once written.";

pub(super) async fn run(name: &str, ctx: &DaemonContext, args: &Value) -> Option<Out> {
    Some(match name {
        "linear.vault-list" => list(ctx, args).await,
        "linear.vault-read" => read_note(ctx, args).await,
        "linear.vault-write" => write_note(ctx, args).await,
        _ => return None,
    })
}

#[derive(Serialize)]
struct NoteDto {
    id: String,
    title: String,
    project_dir: String,
    project: Option<String>,
    linear_status: Option<String>,
    linear_status_type: Option<String>,
    linear_priority: Option<String>,
    milestone: Option<String>,
    estimate: Option<f64>,
    labels: Vec<String>,
    assignee: Option<String>,
    promoted_to: Option<String>,
    hash: String,
}

impl From<VaultIssueView> for NoteDto {
    fn from(note: VaultIssueView) -> Self {
        Self {
            id: note.id,
            title: note.title,
            project_dir: note.project_dir,
            project: note.project,
            linear_status: note.linear_status,
            linear_status_type: note.linear_status_type,
            linear_priority: note.linear_priority,
            milestone: note.milestone,
            estimate: note.estimate,
            labels: note.labels,
            assignee: note.assignee,
            promoted_to: note.promoted_to,
            hash: note.hash,
        }
    }
}

fn denied(message: &str) -> CtlError {
    CtlError::new("path_denied", message.to_string())
}

fn note_error(error: anyhow::Error) -> CtlError {
    let message = format!("{error:#}");
    if message.contains("Invalid note reference") {
        return denied("that is not a Linear note inside the vault");
    }
    if message.contains("Note not found") {
        return CtlError::new("note_not_found", "no such archived Linear note")
            .with_hint("run `linear.vault-list` to see the notes");
    }
    if message == vault_notes::CHANGED_ON_DISK {
        return CtlError::new("note_changed", message)
            .with_hint("read the note again with `linear.vault-read`, then retry");
    }
    CtlError::new("failed", message)
}

/// A project folder is a single plain name: anything with a separator or a dot segment would
/// leave `Projects/` before the vault code gets to look at it.
fn project_dir_of(args: &Value) -> Result<String, CtlError> {
    let dir = need(args, "project_dir")?;
    let plain = !dir.is_empty()
        && dir != "."
        && !dir.contains(['/', '\\'])
        && !dir.contains("..")
        && !dir.contains('\0');
    if !plain {
        return Err(denied(
            "`project_dir` must be one folder name under Projects",
        ));
    }
    Ok(dir.to_string())
}

fn issue_id_of(args: &Value) -> Result<String, CtlError> {
    let id = need(args, "issue")?;
    if !vault_notes::is_issue_id(id) {
        return Err(CtlError::new(
            "invalid_args",
            "`issue` must be an identifier such as FRI-12",
        ));
    }
    Ok(id.to_string())
}

/// The vault root every note is resolved against: confined like any other vault path, so a
/// vault folder that overlaps a protected one is refused here too.
async fn confined_root(ctx: &DaemonContext, scope: &Scope) -> Result<std::path::PathBuf, CtlError> {
    let configured = scope.root()?;
    let dirs = ctx.ctl.confinement.clone();
    read_ctl(ctx, None, move || {
        super::vault::check_root(&dirs, &configured)
    })
    .await
}

async fn list(ctx: &DaemonContext, args: &Value) -> Out {
    let scope = workspace_scope(ctx, args).await?;
    if scope.root().is_err() {
        return Ok(json!({
            "workspace_id": scope.workspace_id,
            "vault_configured": false,
            "issues": [],
        }));
    }
    let root = confined_root(ctx, &scope).await?;
    let found = read_ctl(ctx, None, move || {
        Ok(vault_notes::list_notes(&root)
            .into_iter()
            .filter(|note| {
                vault_notes::resolve_note_path(&root, &note.project_dir, &note.id).is_ok()
            })
            .map(NoteDto::from)
            .collect::<Vec<_>>())
    })
    .await?;
    Ok(json!({
        "workspace_id": scope.workspace_id,
        "vault_configured": true,
        "issues": json_of(&found)?,
    }))
}

async fn read_note(ctx: &DaemonContext, args: &Value) -> Out {
    let scope = workspace_scope(ctx, args).await?;
    let (project_dir, id) = (project_dir_of(args)?, issue_id_of(args)?);
    let root = confined_root(ctx, &scope).await?;
    let live =
        crate::linear::live_identifiers(&ctx.db).map_err(super::linear_common::api_failure)?;
    read_ctl(ctx, None, move || {
        let path = vault_notes::resolve_note_path(&root, &project_dir, &id).map_err(note_error)?;
        let mut note = vault_notes::read_note(&root, &project_dir, &id).map_err(note_error)?;
        let editable = note.editable && vault_notes::refuse_if_live(&id, &live).is_ok();
        note.editable = editable;
        let mut out = json_of(&NoteDto::from(note.issue))?;
        out["body"] = json!(note.body);
        out["editable"] = json!(editable);
        out["path"] = json!(path.to_string_lossy());
        Ok(out)
    })
    .await
}

pub(super) async fn precheck_write(
    ctx: &DaemonContext,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let (project_dir, id) = (project_dir_of(args)?, issue_id_of(args)?);
    let body = need(args, "body")?;
    workspace_scope(ctx, args)
        .await?
        .root()
        .map_err(|_| no_vault())?;
    Ok(PrecheckOutcome {
        force_destructive: Some(REASON),
        details: vec![
            detail("Note", &format!("{project_dir}/{id}")),
            multiline_detail("Body", body),
        ],
        ..PrecheckOutcome::default()
    })
}

async fn write_note(ctx: &DaemonContext, args: &Value) -> Out {
    let scope = workspace_scope(ctx, args).await?;
    let (project_dir, id) = (project_dir_of(args)?, issue_id_of(args)?);
    let body = need(args, "body")?.to_string();
    let expected = arg_str(args, "expected_hash")
        .filter(|hash| !hash.is_empty())
        .ok_or_else(|| CtlError::new("invalid_args", "`expected_hash` is required"))?
        .to_string();
    let root = confined_root(ctx, &scope).await?;
    let live =
        crate::linear::live_identifiers(&ctx.db).map_err(super::linear_common::api_failure)?;
    let wrote = id.clone();
    read_ctl(ctx, None, move || {
        vault_notes::refuse_if_live(&id, &live)
            .map_err(|error| CtlError::new("failed", format!("{error:#}")))?;
        vault_notes::write_body(&root, &project_dir, &id, &body, &expected).map_err(note_error)
    })
    .await?;
    Ok(json!({"issue": wrote, "written": true}))
}
