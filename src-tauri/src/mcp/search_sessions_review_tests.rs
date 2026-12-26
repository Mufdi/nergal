use std::sync::{Arc, Mutex};

use super::search_sessions;
use crate::agents::state::AgentRuntimeState;
use crate::ctl::fake_host::session_row;
use crate::db::Database;
use crate::mcp::DaemonContext;

/// Ended sessions, one per summary, in directory order.
fn world(summaries: &[(&str, &str)]) -> DaemonContext {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let db = Database::open_in_memory().unwrap();
    db.create_workspace("w1", "w1", "/w1").unwrap();
    for (created_at, (id, summary)) in (0..).zip(summaries) {
        let mut row = session_row(id, "w1", id);
        row.created_at = created_at;
        db.create_session(&row).unwrap();
        db.set_session_summary(id, summary, None, None, now)
            .unwrap();
        db.set_session_transcript(id, &format!("/t/{id}.jsonl"), now - 60)
            .unwrap();
    }
    DaemonContext {
        ctl: crate::ctl::CtlRuntime::headless(),
        db: Arc::new(Mutex::new(db)),
        agents: AgentRuntimeState::bootstrap().unwrap(),
        delivery: Arc::new(crate::mcp::delivery::NoopDelivery),
        worktree_gate: Default::default(),
    }
}

fn found(ctx: &DaemonContext, query: &str) -> Vec<String> {
    search_sessions(ctx, query).unwrap()["results"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["session_id"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn a_word_that_ends_in_punctuation_does_not_match_other_words() {
    let ctx = world(&[
        ("s1", "Fixed the C# build"),
        ("s2", "Changed the CSS colors"),
        ("s3", "Ported the C++ parser to Rust"),
    ]);

    assert_eq!(found(&ctx, "C++"), ["s3", "s1"]);
}

#[test]
fn a_very_long_query_uses_its_first_words_only() {
    let ctx = world(&[("s1", "Fixed the toast")]);

    assert_eq!(found(&ctx, &"toast ".repeat(200_000)), ["s1"]);
    let padded = format!("toast{}missing", " ".repeat(1_100));
    assert_eq!(found(&ctx, &padded), ["s1"]);
}

#[test]
fn a_session_of_an_archived_workspace_is_not_found() {
    let ctx = world(&[("s1", "Fixed the toast")]);
    assert_eq!(found(&ctx, "toast"), ["s1"]);

    ctx.db
        .lock()
        .unwrap()
        .set_workspace_archived("w1", true)
        .unwrap();

    assert!(found(&ctx, "toast").is_empty());
    assert!(found(&ctx, "s1").is_empty());
}
