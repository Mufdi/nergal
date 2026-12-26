use super::*;
use crate::agents::claude_code::plan::PlanWatcher;
use crate::ctl::fake_host::init_git_repo;
use crate::db::Database;
use crate::mcp::worktree_sessions::BuildStamp;
use crate::obsidian::config::ObsidianConfig;
use std::sync::{Arc, Mutex};

struct World {
    dir: tempfile::TempDir,
    db: SharedDb,
    agents: AgentRuntimeState,
    watcher: crate::agents::claude_code::plan::SharedPlanWatcher,
}

fn world() -> World {
    World {
        dir: tempfile::tempdir().unwrap(),
        db: Arc::new(Mutex::new(Database::open_in_memory().unwrap())),
        agents: AgentRuntimeState::bootstrap().unwrap(),
        watcher: Arc::new(Mutex::new(PlanWatcher::for_tests().unwrap())),
    }
}

impl World {
    fn workspace(&self, id: &str, default_pins: &[&str]) -> PathBuf {
        let repo = self.dir.path().join(format!("repo-{id}"));
        init_git_repo(&repo);
        let db = self.db.lock().unwrap();
        db.create_workspace(id, id, &repo.to_string_lossy())
            .unwrap();
        let config = ObsidianConfig {
            default_pinned_note_paths: default_pins.iter().map(|p| p.to_string()).collect(),
            ..Default::default()
        };
        db.upsert_obsidian_config(id, &config).unwrap();
        repo
    }

    fn create(&self, workspace: &str) -> Session {
        create_session_core(
            &self.db,
            &self.agents,
            &self.watcher,
            CreateSessionInput {
                workspace_id: workspace.into(),
                name: "main".into(),
                agent: AgentId::claude_code(),
                launch_options: None,
                env_shells: None,
                stamp: BuildStamp::next_with_ts(1_700_000_000),
            },
        )
        .unwrap()
    }

    fn stored_pins(&self, session: &Session) -> Vec<String> {
        self.db
            .lock()
            .unwrap()
            .find_session(&session.id)
            .unwrap()
            .unwrap()
            .pinned_note_paths
    }
}

#[test]
fn a_new_session_stores_the_workspace_default_pins() {
    let w = world();
    w.workspace("pinsA", &["/vault/Std.md"]);

    let session = w.create("pinsA");

    assert_eq!(w.stored_pins(&session), vec!["/vault/Std.md"]);
}

// Guard, passes today: catches stored default pins that a later pin of the same note repeats.
#[test]
fn picks_follow_the_default_pins_without_duplicates() {
    let w = world();
    w.workspace("pinsB", &["/vault/Std.md"]);
    let session = w.create("pinsB");

    {
        let db = w.db.lock().unwrap();
        db.add_pinned_note(&session.id, "/vault/Std.md").unwrap();
        db.add_pinned_note(&session.id, "/vault/Alpha.md").unwrap();
    }

    assert_eq!(
        w.stored_pins(&session),
        vec!["/vault/Std.md", "/vault/Alpha.md"]
    );
}

// Guard, passes today: catches a stored placeholder where the workspace has no default pins.
#[test]
fn no_default_pins_stores_no_pins() {
    let w = world();
    w.workspace("pinsC", &[]);

    let session = w.create("pinsC");

    assert_eq!(w.stored_pins(&session), Vec::<String>::new());
}

#[test]
fn creating_a_session_refreshes_the_note_watch() {
    let w = world();
    let repo = w.workspace("hookws", &["/vault/Std.md"]);
    let branched = std::process::Command::new("git")
        .args(["branch", "nergal/feat"])
        .current_dir(&repo)
        .status()
        .unwrap();
    assert!(branched.success());

    // The hook is process-wide, so other tests' sessions reach it too.
    let runs: Arc<Mutex<Vec<(String, bool)>>> = Arc::default();
    let seen = runs.clone();
    let db = w.db.clone();
    crate::obsidian::pinned_notes_watcher::install_refresh_hook(move |session_id| {
        if session_id.starts_with("hookws-") {
            let unlocked = db.try_lock().is_ok();
            seen.lock()
                .unwrap()
                .push((session_id.to_string(), unlocked));
        }
    });

    let first = w.create("hookws");
    let (second, _) = crate::commands::open_branch_session_core(
        &w.db,
        "hookws",
        "nergal/feat",
        1_700_000_001,
        Vec::new(),
    )
    .unwrap();
    let mut from_pr = second.clone();
    from_pr.id = "hookws-pr".into();
    from_pr.worktree_branch = Some("feature/login".into());
    let folder = repo.join(".worktrees/nergal/pr");
    crate::commands::finish_branch_session(&w.db, &repo, &folder, from_pr).unwrap();

    assert_eq!(
        *runs.lock().unwrap(),
        vec![
            (first.id, true),
            (second.id, true),
            ("hookws-pr".into(), true)
        ],
        "one refresh per stored session, run without the database lock"
    );
}
