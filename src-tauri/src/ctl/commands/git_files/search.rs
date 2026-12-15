use serde_json::{Value, json};

use super::util::*;
use crate::commands::{files, tasks_costs};
use crate::ctl::CtlError;
use crate::ctl::commands::common::session_row;
use crate::mcp::DaemonContext;

pub(super) async fn run(name: &str, ctx: &DaemonContext, args: &Value) -> Option<Out> {
    Some(match name {
        "search.global" => global(ctx, args).await,
        "session.transcript" => transcript(ctx, args).await,
        _ => return None,
    })
}

async fn global(ctx: &DaemonContext, args: &Value) -> Out {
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
    let active = arg_str(args, "active_workspace_id").map(str::to_string);
    let subdir = arg_str(args, "vault_subdir").map(str::to_string);
    if let Some(subdir) = subdir.as_deref() {
        files::validate_vault_subdir(subdir).map_err(invalid)?;
    }
    let roots = crate::ctl::confine::protected_roots_from(&ctx.ctl.confinement);
    let (db, transcripts) = (db(ctx), ctx.ctl.transcripts_dir.clone());
    let hits = read(ctx, None, move || {
        let context = files::build_search_context(
            &db,
            active.as_deref(),
            subdir.as_deref(),
            transcripts,
            Some(&roots),
        )?;
        crate::search::SearchEngine::search(&query, &context).map_err(|e| e.to_string())
    })
    .await?;
    Ok(json!({"hits": hits}))
}

async fn transcript(ctx: &DaemonContext, args: &Value) -> Out {
    let id = need(args, "session_id")?;
    if !tasks_costs::valid_transcript_id(id) {
        return Err(invalid("`session_id` is not a valid session id"));
    }
    let session = session_row(ctx, id)?;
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
    let tail = arg_u64(args, "tail").map_or(100, |n| n as usize);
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
