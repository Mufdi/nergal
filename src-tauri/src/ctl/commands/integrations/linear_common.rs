use serde::Serialize;
use serde_json::Value;

use crate::ctl::CtlError;
use crate::ctl::commands::git_files::emit_domain;
use crate::ctl::commands::git_files::util::{db_read, need};
use crate::linear::mirror::{self, IssueView, LabelView, WorkflowStateView, WorkspaceRow};
use crate::mcp::DaemonContext;

pub(super) fn announce(ctx: &DaemonContext, session_id: Option<&str>) {
    emit_domain(&*ctx.ctl.host, "linear", session_id, None, None);
}

pub(super) fn unknown_issue(reference: &str) -> CtlError {
    CtlError::new(
        "unknown_issue",
        format!("no Linear issue `{reference}` in the mirror"),
    )
    .with_hint("run `linear.issues` to see the identifiers")
}

pub(super) async fn issue_id_of(
    ctx: &DaemonContext,
    args: &Value,
    key: &str,
) -> Result<String, CtlError> {
    let reference = need(args, key)?.to_string();
    let lookup = reference.clone();
    db_read(ctx, move |db| mirror::resolve_issue_id(db.conn(), &lookup))
        .await?
        .ok_or_else(|| unknown_issue(&reference))
}

pub(super) fn no_key_failure(message: &str) -> bool {
    message.contains("no active Linear workspace") || message.contains("no Linear key")
}

pub(super) fn api_failure(message: String) -> CtlError {
    if no_key_failure(&message) {
        return CtlError::new("no_linear_key", message)
            .with_hint("add a workspace with `linear.add-workspace`");
    }
    CtlError::new("failed", message)
}

pub(super) async fn team_of(ctx: &DaemonContext, issue_id: &str) -> Result<String, CtlError> {
    let id = issue_id.to_string();
    db_read(ctx, move |db| mirror::get_issue_team_id(db.conn(), &id)).await
}

pub(super) async fn team_states(
    ctx: &DaemonContext,
    team_id: &str,
) -> Result<Vec<WorkflowStateView>, CtlError> {
    let team = team_id.to_string();
    db_read(ctx, move |db| mirror::read_team_states(db.conn(), &team)).await
}

/// A state is named by its name in any case or by its id, so an agent never has to look the id up.
pub(super) fn pick_state<'a>(
    states: &'a [WorkflowStateView],
    wanted: &str,
) -> Result<&'a WorkflowStateView, CtlError> {
    let wanted = wanted.trim();
    states
        .iter()
        .find(|state| state.id == wanted || state.name.eq_ignore_ascii_case(wanted))
        .ok_or_else(|| {
            let names: Vec<&str> = states.iter().map(|state| state.name.as_str()).collect();
            CtlError::new("unknown_state", format!("the team has no state `{wanted}`"))
                .with_hint(format!("the team's states are: {}", names.join(", ")))
        })
}

pub(super) async fn state_of(
    ctx: &DaemonContext,
    issue_id: &str,
    wanted: &str,
) -> Result<String, CtlError> {
    let team = team_of(ctx, issue_id).await?;
    let states = team_states(ctx, &team).await?;
    Ok(pick_state(&states, wanted)?.id.clone())
}

#[derive(Serialize)]
pub(super) struct LabelDto {
    id: String,
    name: String,
    color: Option<String>,
}

impl From<LabelView> for LabelDto {
    fn from(label: LabelView) -> Self {
        Self {
            id: label.id,
            name: label.name,
            color: label.color,
        }
    }
}

#[derive(Serialize)]
pub(super) struct IssueDto {
    pub id: String,
    pub identifier: Option<String>,
    team_id: String,
    title: String,
    description: Option<String>,
    priority: i64,
    estimate: Option<f64>,
    state_id: Option<String>,
    state_name: Option<String>,
    state_type: Option<String>,
    assignee_id: Option<String>,
    assignee_name: Option<String>,
    project_id: Option<String>,
    project_name: Option<String>,
    cycle_id: Option<String>,
    cycle_name: Option<String>,
    cycle_number: Option<i64>,
    parent_id: Option<String>,
    created_at: Option<i64>,
    updated_at: Option<i64>,
    due_date: Option<i64>,
    url: Option<String>,
    stale: bool,
    labels: Vec<LabelDto>,
    estimation_type: Option<String>,
}

impl From<IssueView> for IssueDto {
    fn from(issue: IssueView) -> Self {
        Self {
            id: issue.id,
            identifier: issue.identifier,
            team_id: issue.team_id,
            title: issue.title,
            description: issue.description,
            priority: issue.priority,
            estimate: issue.estimate,
            state_id: issue.state_id,
            state_name: issue.state_name,
            state_type: issue.state_type,
            assignee_id: issue.assignee_id,
            assignee_name: issue.assignee_name,
            project_id: issue.project_id,
            project_name: issue.project_name,
            cycle_id: issue.cycle_id,
            cycle_name: issue.cycle_name,
            cycle_number: issue.cycle_number,
            parent_id: issue.parent_id,
            created_at: issue.created_at,
            updated_at: issue.updated_at,
            due_date: issue.due_date,
            url: issue.url,
            stale: issue.stale,
            labels: issue.labels.into_iter().map(LabelDto::from).collect(),
            estimation_type: issue.estimation_type,
        }
    }
}

#[derive(Serialize)]
pub(super) struct StateDto {
    id: String,
    name: String,
    state_type: String,
    color: Option<String>,
    position: Option<f64>,
}

impl From<WorkflowStateView> for StateDto {
    fn from(state: WorkflowStateView) -> Self {
        Self {
            id: state.id,
            name: state.name,
            state_type: state.state_type,
            color: state.color,
            position: state.position,
        }
    }
}

#[derive(Serialize)]
pub(super) struct WorkspaceDto {
    org_id: String,
    name: String,
    url_key: Option<String>,
    active: bool,
}

impl From<WorkspaceRow> for WorkspaceDto {
    fn from(row: WorkspaceRow) -> Self {
        Self {
            org_id: row.org_id,
            name: row.name,
            url_key: row.url_key,
            active: row.active,
        }
    }
}
