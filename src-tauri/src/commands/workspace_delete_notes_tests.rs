use std::path::Path;
use std::sync::{Arc, Mutex};

use super::*;
use crate::ctl::fake_host::session_row;
use crate::db::Database;
use crate::obsidian::config::ObsidianConfig;
use crate::tasks::{Task, TaskStatus};

fn git(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

struct Effects;

impl CleanupEffects for Effects {
    fn session_forgotten(&self) {}
    fn threads_deleted(&self, _ids: &[String]) {}
}

#[test]
fn deleting_a_workspace_writes_no_session_note() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let vault = root.join("vault");
    std::fs::create_dir_all(&vault).unwrap();
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "init"]);
    let worktree = repo.join(".worktrees/a");
    git(
        &repo,
        &["worktree", "add", "-q", "-b", "nergal/a", ".worktrees/a"],
    );
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    {
        let db = db.lock().unwrap();
        db.create_workspace("w1", "w1", &repo.to_string_lossy())
            .unwrap();
        let mut row = session_row("s1", "w1", "s1");
        row.worktree_path = Some(worktree.clone());
        row.worktree_branch = Some("nergal/a".into());
        db.create_session(&row).unwrap();
        db.upsert_task(
            "s1",
            &Task {
                id: "1".into(),
                subject: "done".into(),
                description: String::new(),
                status: TaskStatus::Completed,
                active_form: None,
                blocked_by: Vec::new(),
            },
        )
        .unwrap();
        let config = ObsidianConfig {
            vault_root: Some(vault.to_string_lossy().into_owned()),
            ..ObsidianConfig::defaults()
        };
        db.upsert_obsidian_config("w1", &config).unwrap();
        // Raw SQL: the retired columns have no field on the config type.
        db.conn()
            .execute(
                "UPDATE obsidian_config SET session_log_path = ?1, moc_path = ?2 \
                 WHERE workspace_id = 'w1'",
                [
                    vault.join("log.md").to_string_lossy(),
                    vault.join("MOCs").to_string_lossy(),
                ],
            )
            .unwrap();
    }
    let agents = AgentRuntimeState::bootstrap().unwrap();

    let gathered = gather(&db, "w1").unwrap();
    let removed = remove(gathered, &[], &root.join("deleted-branches.log"));
    finish(&db, &agents, &Effects, removed).unwrap();

    let left: Vec<_> = std::fs::read_dir(&vault)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert!(left.is_empty(), "the vault holds {left:?}");
    assert!(!worktree.exists());
    assert!(db.lock().unwrap().find_session("s1").unwrap().is_none());
}
