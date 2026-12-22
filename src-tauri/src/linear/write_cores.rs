//! Registry-guarded field writes shared by the Tauri commands and the ctl commands, so a write
//! from either surface records its provisional entry before the request leaves and clears it
//! when the request fails.

use rusqlite::OptionalExtension;

use super::client::IssueUpdateInput;
use super::mirror;
use super::writeback::{WriteField, WritebackRegistry};
use crate::ctl::commands::integrations::ports::LinearApi;
use crate::db::SharedDb;

fn text_of(error: impl std::fmt::Display) -> String {
    format!("{error:#}")
}

fn current_value(
    db: &SharedDb,
    issue_id: &str,
    column: &'static str,
) -> Result<Option<String>, String> {
    let guard = db.lock().map_err(|_| "db lock poisoned".to_string())?;
    guard
        .conn()
        .query_row(
            &format!("SELECT {column} FROM linear_issues WHERE id = ?1"),
            [issue_id],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()
        .map(Option::flatten)
        .map_err(text_of)
}

async fn guarded_update(
    api: &dyn LinearApi,
    registry: &WritebackRegistry,
    issue_id: &str,
    field: WriteField,
    written: &str,
    pre: Option<&str>,
    input: IssueUpdateInput,
) -> Result<(), String> {
    let input = serde_json::to_value(&input).map_err(text_of)?;
    registry.record(issue_id, field.clone(), written, pre);
    match api.issue_update(issue_id, input).await {
        Ok(()) => Ok(()),
        Err(error) => {
            registry.clear_entry(issue_id, &field);
            Err(error)
        }
    }
}

/// The state must be a real, non-synthetic state of the issue's team: a placeholder id must never
/// reach `issueUpdate`.
fn checked_state_pre(
    db: &SharedDb,
    issue_id: &str,
    state_id: &str,
) -> Result<Option<String>, String> {
    {
        let guard = db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let team_id = mirror::get_issue_team_id(guard.conn(), issue_id).map_err(text_of)?;
        mirror::validate_state_for_team(guard.conn(), &team_id, state_id).map_err(text_of)?;
    }
    current_value(db, issue_id, "state_id")
}

pub(crate) async fn set_state(
    db: &SharedDb,
    api: &dyn LinearApi,
    registry: &WritebackRegistry,
    issue_id: &str,
    state_id: &str,
) -> Result<(), String> {
    let pre = checked_state_pre(db, issue_id, state_id)?;
    let input = IssueUpdateInput {
        state_id: Some(state_id.to_string()),
        ..Default::default()
    };
    guarded_update(
        api,
        registry,
        issue_id,
        WriteField::State,
        state_id,
        pre.as_deref(),
        input,
    )
    .await
}

/// Linear rejects a move into a duplicate-typed state unless the `duplicate` relation exists
/// first, so the relation goes out before the state.
pub(crate) async fn mark_duplicate(
    db: &SharedDb,
    api: &dyn LinearApi,
    registry: &WritebackRegistry,
    issue_id: &str,
    canonical_issue_id: &str,
    state_id: &str,
) -> Result<(), String> {
    let pre = checked_state_pre(db, issue_id, state_id)?;
    api.relation_create(issue_id, canonical_issue_id, "duplicate")
        .await?;
    let input = IssueUpdateInput {
        state_id: Some(state_id.to_string()),
        ..Default::default()
    };
    guarded_update(
        api,
        registry,
        issue_id,
        WriteField::State,
        state_id,
        pre.as_deref(),
        input,
    )
    .await
}

/// `None` unassigns (`assigneeId: null`).
pub(crate) async fn set_assignee(
    db: &SharedDb,
    api: &dyn LinearApi,
    registry: &WritebackRegistry,
    issue_id: &str,
    assignee_id: Option<&str>,
) -> Result<(), String> {
    let pre = current_value(db, issue_id, "assignee_id")?;
    let input = IssueUpdateInput {
        assignee_id: Some(assignee_id.map(str::to_string)),
        ..Default::default()
    };
    guarded_update(
        api,
        registry,
        issue_id,
        WriteField::Assignee,
        assignee_id.unwrap_or(""),
        pre.as_deref(),
        input,
    )
    .await
}

/// `None` removes the issue from its cycle (`cycleId: null`).
pub(crate) async fn set_cycle(
    db: &SharedDb,
    api: &dyn LinearApi,
    registry: &WritebackRegistry,
    issue_id: &str,
    cycle_id: Option<&str>,
) -> Result<(), String> {
    let pre = current_value(db, issue_id, "cycle_id")?;
    let input = IssueUpdateInput {
        cycle_id: Some(cycle_id.map(str::to_string)),
        ..Default::default()
    };
    guarded_update(
        api,
        registry,
        issue_id,
        WriteField::Cycle,
        cycle_id.unwrap_or(""),
        pre.as_deref(),
        input,
    )
    .await
}
