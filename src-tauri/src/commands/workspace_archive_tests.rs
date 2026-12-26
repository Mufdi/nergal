use std::sync::{Arc, Mutex};

use super::*;
use crate::ctl::fake_host::session_row;
use crate::db::Database;

#[test]
fn restore_keeps_the_mark_of_a_worktree_that_waits_for_its_delete() {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("api");
    let worktree = repo.join(".worktrees/nergal/fix");
    std::fs::create_dir_all(&worktree).unwrap();
    std::fs::write(worktree.join("left-over.txt"), "x").unwrap();
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    {
        let db = db.lock().unwrap();
        db.create_workspace("api", "api", &repo.to_string_lossy())
            .unwrap();
        let mut row = session_row("fix", "api", "fix");
        row.worktree_path = Some(worktree);
        db.create_session(&row).unwrap();
        db.set_workspace_archived("api", true).unwrap();
    }
    let agents = AgentRuntimeState::bootstrap().unwrap();

    let restored = restore(&db, &agents, "api");

    let restored = restored.expect("restore answers with the workspace");
    assert_eq!(restored.id, "api");
    assert!(restored.sessions[0].worktree_pending_delete);
    assert!(
        !restored.sessions[0].agent_capabilities.is_empty(),
        "the window gets the runtime fields"
    );
    let db = db.lock().unwrap();
    assert_eq!(db.get_workspaces().unwrap().len(), 1);
    assert!(db.get_archived_workspaces().unwrap().is_empty());
}
