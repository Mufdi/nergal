use std::path::Path;
use std::sync::{Arc, Mutex};

use super::*;
use crate::ctl::fake_host::session_row;
use crate::db::Database;

#[test]
fn a_restart_with_the_archived_folder_missing_keeps_the_worktree_links() {
    let db = Database::open_in_memory().unwrap();
    for (ws, session) in [("w1", "s1"), ("w2", "s2")] {
        db.create_workspace(ws, ws, &format!("/{ws}")).unwrap();
        let mut row = session_row(session, ws, session);
        row.worktree_path = Some(format!("/offline/{session}").into());
        db.create_session(&row).unwrap();
    }
    db.set_workspace_archived("w1", true).unwrap();

    let checked: Vec<String> = db
        .worktree_sessions()
        .unwrap()
        .into_iter()
        .map(|(id, ..)| id)
        .collect();

    assert_eq!(checked, ["s2"]);
}

#[test]
fn a_restored_workspace_goes_last() {
    let db = Database::open_in_memory().unwrap();
    for ws in ["a", "b", "c"] {
        db.create_workspace(ws, ws, &format!("/{ws}")).unwrap();
    }
    db.set_workspace_archived("a", true).unwrap();
    db.restore_workspace("a").unwrap();

    let order: Vec<String> = db
        .get_workspaces()
        .unwrap()
        .into_iter()
        .map(|w| w.id)
        .collect();

    assert_eq!(order, ["b", "c", "a"]);
}

#[test]
fn adding_a_folder_inside_an_archived_worktree_fails() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let inside = root.join("api/.worktrees/nergal/fix/src");
    std::fs::create_dir_all(&inside).unwrap();
    let db = Database::open_in_memory().unwrap();
    let id = create_workspace_core(&db, &root.join("api"))
        .unwrap()
        .workspace
        .id;
    let mut row = session_row("s1", &id, "fix");
    row.worktree_path = Some(root.join("api/.worktrees/nergal/fix"));
    db.create_session(&row).unwrap();
    db.set_workspace_archived(&id, true).unwrap();

    assert!(create_workspace_core(&db, &inside).is_err());
    assert!(db.get_workspaces().unwrap().is_empty());
}

#[test]
fn adding_the_folder_of_an_archived_session_without_its_link_fails() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let worktree = root.join("api/.worktrees/nergal/fix");
    std::fs::create_dir_all(&worktree).unwrap();
    let db = Database::open_in_memory().unwrap();
    let created = create_workspace_core(&db, &root.join("api")).unwrap();
    db.set_workspace_archived(&created.workspace.id, true)
        .unwrap();

    assert!(create_workspace_core(&db, &worktree).is_err());
}

#[test]
fn a_session_that_is_created_during_the_archive_is_refused() {
    let db = Database::open_in_memory().unwrap();
    db.create_workspace("w1", "w1", "/w1").unwrap();
    db.set_workspace_archived("w1", true).unwrap();

    let refused = db.create_session(&session_row("s1", "w1", "s1"));

    assert_eq!(refused.unwrap_err().to_string(), "workspace not found");
    assert!(db.get_all_workspaces().unwrap()[0].sessions.is_empty());
}

/// Returns the transcripts that a search over `projects` may return.
fn searchable(db: Database, transcripts: &Path) -> Vec<String> {
    let db = Arc::new(Mutex::new(db));
    let context =
        crate::commands::files::build_search_context(&db, None, None, transcripts.into(), None)
            .unwrap();
    let query = serde_json::from_value(serde_json::json!({
        "text": "invoice",
        "scopes": [{"kind": "sessionTranscripts"}],
    }))
    .unwrap();
    let mut found: Vec<String> = crate::search::SearchEngine::search(&query, &context)
        .unwrap()
        .into_iter()
        .map(|hit| hit.path.replace(&*transcripts.to_string_lossy(), ""))
        .collect();
    found.sort();
    found
}

fn transcripts_in(folder: &Path) {
    for file in ["a.jsonl", "b.jsonl", "b/subagents/agent-1.jsonl"] {
        let path = folder.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "invoice\n").unwrap();
    }
}

#[test]
fn search_hides_an_archived_transcript_whose_worktree_link_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let transcripts = dir.path().canonicalize().unwrap().join("projects");
    let old = transcripts.join("-old-worktree");
    transcripts_in(&old);
    let db = Database::open_in_memory().unwrap();
    db.create_workspace("w1", "w1", "/w1").unwrap();
    db.create_session(&session_row("s1", "w1", "s1")).unwrap();
    db.set_session_transcript("s1", &old.join("b.jsonl").to_string_lossy(), 1)
        .unwrap();
    db.set_workspace_archived("w1", true).unwrap();

    assert_eq!(searchable(db, &transcripts), Vec::<String>::new());
}

#[test]
fn a_folder_that_a_visible_session_shares_keeps_its_own_transcripts() {
    let dir = tempfile::tempdir().unwrap();
    let transcripts = dir.path().canonicalize().unwrap().join("projects");
    let shared = transcripts.join("-shared");
    transcripts_in(&shared);
    let db = Database::open_in_memory().unwrap();
    for (ws, session, file) in [("w1", "s1", "b.jsonl"), ("w2", "s2", "a.jsonl")] {
        db.create_workspace(ws, ws, &format!("/{ws}")).unwrap();
        db.create_session(&session_row(session, ws, session))
            .unwrap();
        db.set_session_transcript(session, &shared.join(file).to_string_lossy(), 1)
            .unwrap();
    }
    db.set_workspace_archived("w1", true).unwrap();

    assert_eq!(searchable(db, &transcripts), ["/-shared/a.jsonl"]);
}
