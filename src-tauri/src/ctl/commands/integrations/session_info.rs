use std::path::PathBuf;

use serde_json::{Value, json};

use crate::commands::git::{worktree_paths_of, worktree_status_core};
use crate::ctl::commands::git_files::util::{Out, db, db_read, json_of, read, session_row_pooled};
use crate::ctl::commands::resolve::session_id_of;
use crate::mcp::{CallerInfo, DaemonContext};

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Option<Out> {
    Some(match name {
        "session.cost" => cost(ctx, caller, args).await,
        "session.worktree-status" => worktree_status(ctx, caller, args).await,
        _ => return None,
    })
}

async fn cost(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let id = session_id_of(caller, args)?;
    session_row_pooled(ctx, &id).await?;
    let lookup = id.clone();
    let recorded = db_read(ctx, move |db| db.get_session_transcript(&lookup)).await?;
    let summary = match recorded {
        Some(transcript) => {
            let path = PathBuf::from(transcript.transcript_path);
            read(ctx, None, move || {
                Ok(crate::agents::claude_code::cost::parse_cost_from_transcript(&path))
            })
            .await?
        }
        None => Default::default(),
    };
    let mut out = json_of(&summary)?;
    out["session_id"] = json!(id);
    Ok(out)
}

async fn worktree_status(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let id = session_id_of(caller, args)?;
    session_row_pooled(ctx, &id).await?;
    let (shared, lookup) = (db(ctx), id.clone());
    let paths = read(ctx, None, move || worktree_paths_of(&shared, &lookup)).await?;
    let status = match paths {
        None => json!({"dirty": false, "commits_ahead": false}),
        Some((worktree, repo)) => {
            let cwd = worktree.clone();
            let status = read(ctx, Some(&cwd), move || {
                worktree_status_core(&worktree, &repo)
            })
            .await?;
            json_of(&status)?
        }
    };
    let mut out = status;
    out["session_id"] = json!(id);
    Ok(out)
}
