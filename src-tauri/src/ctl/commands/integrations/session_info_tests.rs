use serde_json::json;

use super::support::Ig;
use crate::ctl::commands::git_files_support::{ON, caller, reason};

const USAGE_LINE: &str = r#"{"type":"assistant","message":{"usage":{"input_tokens":100,"output_tokens":50,"cache_read_input_tokens":10,"cache_creation_input_tokens":5}}}"#;

fn with_transcript() -> Ig {
    let ig = Ig::new(ON);
    ig.gf.workspace("W1");
    ig.gf.session("S1", "W1");
    let transcript = ig.gf.root().join("transcript.jsonl");
    std::fs::write(&transcript, format!("{USAGE_LINE}\n")).unwrap();
    ig.gf
        .env
        .ctx
        .with_db(|db| db.set_session_transcript("S1", &transcript.to_string_lossy(), 1))
        .unwrap();
    ig
}

#[tokio::test]
async fn cost_by_session_reads_the_recorded_transcript() {
    let ig = with_transcript();

    let out = ig
        .run(&caller("S1"), "session.cost", json!({"session_id": "S1"}))
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["input_tokens"], 100, "{out}");
    assert_eq!(out["result"]["output_tokens"], 50, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn cost_without_a_session_id_defaults_to_the_callers_session() {
    let ig = with_transcript();

    let out = ig.run(&caller("S1"), "session.cost", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["input_tokens"], 100, "{out}");
}

#[tokio::test]
async fn no_path_argument_a_transcript_path_is_refused() {
    let ig = with_transcript();

    let out = ig
        .run(
            &caller("S1"),
            "session.cost",
            json!({"transcript_path": "/nonexistent/transcript.jsonl"}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
}

#[tokio::test]
async fn an_unknown_session_is_reported_by_both_commands() {
    let ig = with_transcript();

    for command in ["session.cost", "session.worktree-status"] {
        let out = ig
            .run(&caller("S1"), command, json!({"session_id": "missing"}))
            .await;

        assert_eq!(reason(&out), "unknown_session", "{command}: {out}");
    }
}

#[tokio::test]
async fn worktree_status_reports_a_dirty_tree_with_no_commit_ahead() {
    let ig = Ig::new(ON);
    let repo = ig.gf.workspace("W1");
    let worktree = ig.gf.worktree_session("S1", "W1", &repo, "feat/info");
    std::fs::write(worktree.join("scratch.txt"), "uncommitted\n").unwrap();

    let out = ig
        .run(
            &caller("S1"),
            "session.worktree-status",
            json!({"session_id": "S1"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["dirty"], true, "{out}");
    assert_eq!(out["result"]["commits_ahead"], false, "{out}");
}
