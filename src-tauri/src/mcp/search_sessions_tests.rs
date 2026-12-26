use super::search_sessions;
use crate::agents::state::AgentRuntimeState;
use crate::db::Database;
use crate::mcp::DaemonContext;
use crate::models::{Session, SessionStatus};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const MINUTE: u64 = 60;
const HOUR: u64 = 3600;
const NOTHING: [&str; 0] = [];

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn ctx() -> DaemonContext {
    let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    db.lock()
        .unwrap()
        .create_workspace("ws1", "ws", "/tmp/repo")
        .unwrap();
    DaemonContext {
        ctl: crate::ctl::CtlRuntime::headless(),
        db,
        agents: AgentRuntimeState::bootstrap().unwrap(),
        delivery: Arc::new(crate::mcp::delivery::NoopDelivery),
        worktree_gate: Default::default(),
    }
}

struct Seed<'a> {
    id: &'a str,
    name: &'a str,
    workspace: &'a str,
    summary: Option<&'a str>,
    /// Age of the transcript marker; a session that is not live is listed only with one.
    stopped_ago: u64,
    updated_ago: u64,
    /// Sets the directory order inside a workspace.
    position: u64,
}

fn seed<'a>(id: &'a str, position: u64, summary: Option<&'a str>) -> Seed<'a> {
    Seed {
        id,
        name: id,
        workspace: "ws1",
        summary,
        stopped_ago: MINUTE,
        updated_ago: HOUR,
        position,
    }
}

fn add(ctx: &DaemonContext, seed: Seed<'_>) {
    let now = now_secs();
    let session = Session {
        id: seed.id.to_string(),
        name: seed.name.to_string(),
        workspace_id: seed.workspace.to_string(),
        worktree_path: None,
        worktree_branch: None,
        merge_target: None,
        status: SessionStatus::Idle,
        created_at: seed.position,
        updated_at: now - seed.updated_ago,
        agent_id: "claude-code".into(),
        agent_internal_session_id: None,
        agent_capabilities: Vec::new(),
        worktree_pending_delete: false,
        pinned_note_paths: Vec::new(),
        launch_options: None,
        env_shells: Vec::new(),
        active_clickup_task_id: None,
        pinned_clickup_task_ids: Vec::new(),
        active_linear_issue_id: None,
        pinned_linear_issue_ids: Vec::new(),
    };
    let db = ctx.db.lock().unwrap();
    db.create_session(&session).unwrap();
    if let Some(summary) = seed.summary {
        db.set_session_summary(seed.id, summary, None, None, now)
            .unwrap();
    }
    db.set_session_transcript(
        seed.id,
        &format!("/t/{}.jsonl", seed.id),
        now - seed.stopped_ago,
    )
    .unwrap();
}

fn results(ctx: &DaemonContext, query: &str) -> Vec<Value> {
    let response = search_sessions(ctx, query)
        .unwrap_or_else(|e| panic!("search for {query:?} failed: {e:#}"));
    response["results"].as_array().unwrap().clone()
}

fn found(ctx: &DaemonContext, query: &str) -> Vec<String> {
    results(ctx, query)
        .iter()
        .map(|r| r["session_id"].as_str().unwrap().to_string())
        .collect()
}

fn indexed_sessions(ctx: &DaemonContext) -> rusqlite::Result<Vec<String>> {
    let db = ctx.db.lock().unwrap();
    let mut stmt = db
        .conn()
        .prepare("SELECT session_id FROM session_summaries_fts ORDER BY session_id")?;
    stmt.query_map([], |row| row.get(0))?.collect()
}

#[test]
fn find_an_inactive_session_read_only() {
    let ctx = ctx();
    add(&ctx, seed("s1", 1, Some("Built the quake terminal")));

    let hits = results(&ctx, "quake");

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["session_id"], json!("s1"));
    assert_eq!(hits[0]["is_live"], json!(false));
    assert_eq!(hits[0]["messageable"], json!(false));
}

#[test]
fn the_most_relevant_summary_comes_first() {
    let ctx = ctx();
    add(&ctx, seed("s1", 1, Some("Fixed the sidebar toast once")));
    add(&ctx, seed("s2", 2, Some("toast toast toast sidebar")));

    assert_eq!(found(&ctx, "toast"), ["s2", "s1"]);
}

#[test]
fn name_word_and_inner_text_matches_keep_their_order() {
    let ctx = ctx();
    add(
        &ctx,
        Seed {
            name: "alpha",
            ..seed("s1", 1, Some("Moved the sidebar to the left"))
        },
    );
    add(
        &ctx,
        Seed {
            name: "beta",
            ..seed("s2", 2, Some("Added a bar chart"))
        },
    );
    add(
        &ctx,
        Seed {
            name: "toolbar",
            ..seed("s3", 3, None)
        },
    );

    let hits = results(&ctx, "bar");

    assert_eq!(found(&ctx, "bar"), ["s3", "s2", "s1"]);
    assert_eq!(hits[0]["summary"], Value::Null);
}

#[test]
fn words_match_in_any_order_and_all_are_required() {
    let ctx = ctx();
    add(
        &ctx,
        seed("s1", 1, Some("Fixed login after the auth change")),
    );
    add(&ctx, seed("s2", 2, Some("Fixed login styles")));

    assert_eq!(found(&ctx, "auth login"), ["s1"]);
}

#[test]
fn accents_and_word_prefixes_match() {
    let ctx = ctx();
    add(&ctx, seed("s1", 1, Some("Migración de la base de datos")));

    for query in ["migracion", "MIGRA", "migración"] {
        assert_eq!(found(&ctx, query), ["s1"], "query {query:?}");
    }
}

#[test]
fn search_syntax_is_plain_text() {
    let ctx = ctx();
    add(
        &ctx,
        Seed {
            name: "alpha",
            ..seed("s1", 1, Some("Fixed FRI-774 near the auth:token parser"))
        },
    );
    add(
        &ctx,
        Seed {
            name: "beta",
            ..seed("s2", 2, Some("Unrelated login work"))
        },
    );

    for query in [
        "fri-774",
        "auth:token",
        "\"auth",
        "auth*",
        "(auth",
        "NEAR",
        "-",
        "auth\0token",
    ] {
        assert_eq!(found(&ctx, query), ["s1"], "query {query:?}");
    }
    assert_eq!(found(&ctx, "login -"), ["s2"]);
    for query in ["login OR parser", "summary:login", "*", "\""] {
        assert_eq!(found(&ctx, query), NOTHING, "query {query:?}");
    }
}

#[test]
fn equal_relevance_puts_recent_activity_first() {
    // No hook activity is recorded, which is the state after an app restart.
    let ctx = ctx();
    add(
        &ctx,
        Seed {
            stopped_ago: 2 * HOUR,
            updated_ago: MINUTE,
            ..seed("s1", 1, Some("Fixed the toast"))
        },
    );
    add(
        &ctx,
        Seed {
            stopped_ago: HOUR,
            updated_ago: 3 * HOUR,
            ..seed("s2", 2, Some("Fixed the toast"))
        },
    );

    assert_eq!(found(&ctx, "toast"), ["s2", "s1"]);
}

#[test]
fn a_running_session_uses_the_later_of_its_current_activity_and_its_last_turn() {
    let ctx = ctx();
    let summary = Some("Fixed the toast");
    add(
        &ctx,
        Seed {
            stopped_ago: 10 * MINUTE,
            ..seed("ended", 1, summary)
        },
    );
    add(
        &ctx,
        Seed {
            stopped_ago: MINUTE,
            updated_ago: 3 * HOUR,
            ..seed("turn-ended", 2, summary)
        },
    );
    add(
        &ctx,
        Seed {
            stopped_ago: 2 * HOUR,
            updated_ago: 3 * HOUR,
            ..seed("active-now", 3, summary)
        },
    );
    ctx.agents.mark_live("turn-ended", "pty-1");
    ctx.agents.mark_live("active-now", "pty-2");
    ctx.agents.record_activity("active-now", "running", None);

    assert_eq!(found(&ctx, "toast"), ["active-now", "turn-ended", "ended"]);
}

#[test]
fn a_name_match_without_summary_relevance_comes_after_one_that_has_it() {
    let ctx = ctx();
    add(
        &ctx,
        Seed {
            name: "toast one",
            ..seed("s1", 1, None)
        },
    );
    add(
        &ctx,
        Seed {
            name: "toast two",
            stopped_ago: HOUR,
            ..seed("s2", 2, Some("Fixed the toast"))
        },
    );

    assert_eq!(found(&ctx, "toast"), ["s2", "s1"]);
}

#[test]
fn an_empty_query_lists_every_session() {
    let ctx = ctx();
    add(
        &ctx,
        Seed {
            stopped_ago: HOUR,
            ..seed("s1", 1, Some("Fixed the toast"))
        },
    );
    add(&ctx, seed("s2", 2, None));

    for query in ["", "   "] {
        assert_eq!(found(&ctx, query), ["s1", "s2"], "query {query:?}");
    }
}

#[test]
fn a_regenerated_summary_replaces_the_indexed_text() {
    let ctx = ctx();
    add(&ctx, seed("s1", 1, Some("Fixed the toast")));
    assert_eq!(found(&ctx, "toast fixed"), ["s1"]);

    ctx.db
        .lock()
        .unwrap()
        .set_session_summary("s1", "Built the quake terminal", None, None, now_secs())
        .unwrap();

    assert_eq!(found(&ctx, "terminal quake"), ["s1"]);
    assert_eq!(found(&ctx, "toast"), NOTHING);
}

#[test]
fn deleting_sessions_empties_their_index_entries() {
    let ctx = ctx();
    ctx.db
        .lock()
        .unwrap()
        .create_workspace("ws2", "other", "/tmp/other")
        .unwrap();
    add(&ctx, seed("s1", 1, Some("Fixed the toast")));
    add(&ctx, seed("s2", 2, Some("Fixed login styles")));
    add(
        &ctx,
        Seed {
            workspace: "ws2",
            ..seed("s3", 3, Some("Built the quake terminal"))
        },
    );

    {
        let db = ctx.db.lock().unwrap();
        db.delete_session("s1").unwrap();
        db.delete_workspace("ws2").unwrap();
    }

    assert_eq!(indexed_sessions(&ctx), Ok(vec!["s2".to_string()]));
}

// Found by suffix so that renumbering the migration at merge leaves this file untouched.
fn index_migration() -> Option<String> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.to_string_lossy()
                .ends_with("_session_summaries_fts.sql")
        })
        .map(|path| std::fs::read_to_string(path).unwrap())
}

fn drop_index(db: &Database) {
    let triggers: Vec<String> = db
        .conn()
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'trigger' AND tbl_name = 'session_summaries'",
        )
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    for trigger in triggers {
        db.conn()
            .execute_batch(&format!("DROP TRIGGER \"{trigger}\""))
            .unwrap();
    }
    db.conn()
        .execute_batch("DROP TABLE IF EXISTS session_summaries_fts")
        .unwrap();
}

fn stored_summary(db: &Database) -> (String, Option<String>, Option<i64>, u64) {
    db.conn()
        .query_row(
            "SELECT summary, model, token_cost, updated_at FROM session_summaries WHERE session_id = 's1'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap()
}

#[test]
fn an_upgrade_indexes_existing_summaries() {
    let ctx = ctx();
    add(&ctx, seed("s1", 1, None));
    {
        let db = ctx.db.lock().unwrap();
        drop_index(&db);
        db.set_session_summary("s1", "Fixed the toast", Some("m1"), Some(12), 100)
            .unwrap();
    }

    let migration =
        index_migration().expect("a migration named *_session_summaries_fts.sql exists");
    for _ in 0..2 {
        ctx.db
            .lock()
            .unwrap()
            .conn()
            .execute_batch(&migration)
            .unwrap();
    }

    assert_eq!(found(&ctx, "toast fixed"), ["s1"]);
    assert_eq!(indexed_sessions(&ctx), Ok(vec!["s1".to_string()]));
    assert_eq!(
        stored_summary(&ctx.db.lock().unwrap()),
        ("Fixed the toast".into(), Some("m1".into()), Some(12), 100)
    );
}
