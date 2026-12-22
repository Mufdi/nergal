use serde_json::{Value, json};

use super::linear_common::{IssueDto, StateDto, issue_id_of, team_of, team_states};
use crate::ctl::CtlError;
use crate::ctl::commands::git_files::util::{Out, arg_str, arg_u64, db_read, json_of};
use crate::linear::mirror::{self, IssueFilter, IssueView};
use crate::mcp::DaemonContext;

const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 200;
const COMMENT_BUDGET: i64 = 10;
const COMMENT_TEXT_CAP: usize = 1000;

pub(super) async fn run(name: &str, ctx: &DaemonContext, args: &Value) -> Option<Out> {
    Some(match name {
        "linear.teams" => teams(ctx).await,
        "linear.issues" => issues(ctx, args).await,
        "linear.issue" => issue(ctx, args).await,
        "linear.projects" => projects(ctx).await,
        "linear.states" => states(ctx, args).await,
        "linear.cycles" => cycles(ctx, args).await,
        "linear.closed-out" => closed_out(ctx).await,
        _ => return None,
    })
}

async fn teams(ctx: &DaemonContext) -> Out {
    let listed = db_read(ctx, |db| mirror::read_teams(db.conn())).await?;
    Ok(json!({"teams": json_of(&listed)?}))
}

async fn projects(ctx: &DaemonContext) -> Out {
    let listed = db_read(ctx, |db| mirror::read_projects(db.conn())).await?;
    Ok(json!({"projects": json_of(&listed)?}))
}

async fn closed_out(ctx: &DaemonContext) -> Out {
    let ids = db_read(ctx, |db| mirror::read_closed_out(db.conn())).await?;
    Ok(json!({"issue_ids": ids}))
}

async fn team_arg(ctx: &DaemonContext, args: &Value) -> Result<String, CtlError> {
    if let Some(issue) = arg_str(args, "issue") {
        let id = issue_id_of(ctx, &json!({"issue": issue}), "issue").await?;
        return team_of(ctx, &id).await;
    }
    arg_str(args, "team_id")
        .map(str::to_string)
        .ok_or_else(|| CtlError::new("invalid_args", "pass `team_id` or `issue`"))
}

async fn states(ctx: &DaemonContext, args: &Value) -> Out {
    let team = team_arg(ctx, args).await?;
    let listed: Vec<StateDto> = team_states(ctx, &team)
        .await?
        .into_iter()
        .map(StateDto::from)
        .collect();
    Ok(json!({"team_id": team, "states": json_of(&listed)?}))
}

async fn cycles(ctx: &DaemonContext, args: &Value) -> Out {
    let team = team_arg(ctx, args).await?;
    let wanted = team.clone();
    let listed = db_read(ctx, move |db| mirror::read_team_cycles(db.conn(), &wanted)).await?;
    Ok(json!({"team_id": team, "cycles": json_of(&listed)?}))
}

fn matches_text(issue: &IssueView, query: &str) -> bool {
    let needle = query.to_lowercase();
    issue.title.to_lowercase().contains(&needle)
        || issue
            .identifier
            .as_deref()
            .is_some_and(|id| id.to_lowercase().contains(&needle))
}

fn matches_state(issue: &IssueView, wanted: &str) -> bool {
    issue.state_id.as_deref() == Some(wanted)
        || issue
            .state_name
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case(wanted))
}

async fn issues(ctx: &DaemonContext, args: &Value) -> Out {
    let limit = arg_u64(args, "limit").map_or(DEFAULT_LIMIT, |n| (n as usize).clamp(1, MAX_LIMIT));
    let filter = IssueFilter {
        team_id: arg_str(args, "team").map(str::to_string),
        include_stale: args
            .get("include_stale")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    };
    let (all, viewer) = db_read(ctx, move |db| {
        Ok((
            mirror::read_issues(db.conn(), &filter)?,
            mirror::get_sync_state(db.conn())?.viewer_id,
        ))
    })
    .await?;
    let assignee = match arg_str(args, "assignee") {
        Some("me") => Some(viewer.ok_or_else(|| {
            CtlError::new("viewer_unknown", "the Linear user is not known yet")
                .with_hint("run `linear.sync`, then retry")
        })?),
        Some(id) => Some(id.to_string()),
        None => None,
    };
    let state = arg_str(args, "state");
    let query = arg_str(args, "query").filter(|text| !text.trim().is_empty());
    let kept: Vec<IssueDto> = all
        .into_iter()
        .filter(|issue| state.is_none_or(|wanted| matches_state(issue, wanted)))
        .filter(|issue| {
            assignee
                .as_deref()
                .is_none_or(|id| issue.assignee_id.as_deref() == Some(id))
        })
        .filter(|issue| query.is_none_or(|text| matches_text(issue, text)))
        .take(limit)
        .map(IssueDto::from)
        .collect();
    Ok(json!({"issues": json_of(&kept)?}))
}

fn cap_text(text: &str) -> String {
    let mut cut: String = text.chars().take(COMMENT_TEXT_CAP).collect();
    if text.chars().count() > COMMENT_TEXT_CAP {
        cut.push('…');
    }
    cut
}

fn mirrored_comments(db: &crate::db::Database, issue_id: &str) -> anyhow::Result<Vec<Value>> {
    let mut stmt = db.conn().prepare(
        "SELECT id, user_json, body, created_at FROM linear_comments \
         WHERE issue_id = ?1 ORDER BY created_at DESC LIMIT ?2",
    )?;
    let rows = stmt
        .query_map(rusqlite::params![issue_id, COMMENT_BUDGET], |row| {
            let user: Option<String> = row.get(1)?;
            let body: Option<String> = row.get(2)?;
            let author = user
                .and_then(|json| serde_json::from_str::<Value>(&json).ok())
                .and_then(|user| user.get("id").and_then(Value::as_str).map(str::to_string));
            Ok(json!({
                "id": row.get::<_, String>(0)?,
                "author_id": author,
                "text": body.as_deref().map(cap_text),
                "created_at": row.get::<_, Option<i64>>(3)?,
            }))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

async fn issue(ctx: &DaemonContext, args: &Value) -> Out {
    let id = issue_id_of(ctx, args, "issue").await?;
    let wanted = id.clone();
    let (found, comments) = db_read(ctx, move |db| {
        let team = mirror::get_issue_team_id(db.conn(), &wanted)?;
        let found = mirror::read_issues(
            db.conn(),
            &IssueFilter {
                team_id: Some(team),
                include_stale: true,
            },
        )?
        .into_iter()
        .find(|issue| issue.id == wanted);
        Ok((found, mirrored_comments(db, &wanted)?))
    })
    .await?;
    let found = found.ok_or_else(|| super::linear_common::unknown_issue(&id))?;
    let mut out = json_of(&IssueDto::from(found))?;
    out["comments"] = json!(comments);
    Ok(out)
}
