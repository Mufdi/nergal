use super::*;
use crate::agents::claude_code::plan::PlanWatcher;
use crate::config::Config;
use crate::ctl::fake_host::init_git_repo;
use crate::db::Database;
use crate::mcp::worktree_sessions::BuildStamp;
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
    fn git_workspace(&self, id: &str) -> PathBuf {
        let repo = self.dir.path().join(format!("repo-{id}"));
        init_git_repo(&repo);
        self.db
            .lock()
            .unwrap()
            .create_workspace(id, id, &repo.to_string_lossy())
            .unwrap();
        repo
    }

    fn plain_workspace(&self, id: &str) -> PathBuf {
        let dir = self.dir.path().join(format!("plain-{id}"));
        std::fs::create_dir_all(&dir).unwrap();
        self.db
            .lock()
            .unwrap()
            .create_workspace(id, id, &dir.to_string_lossy())
            .unwrap();
        dir
    }

    fn input(&self, workspace: &str, name: &str, ts: u64) -> CreateSessionInput {
        CreateSessionInput {
            workspace_id: workspace.into(),
            name: name.into(),
            agent: AgentId::claude_code(),
            launch_options: None,
            env_shells: None,
            stamp: BuildStamp::next_with_ts(ts),
        }
    }

    fn create(&self, input: CreateSessionInput) -> Result<Session, String> {
        create_session_core(&self.db, &self.agents, &self.watcher, input)
    }

    fn workspace_count(&self) -> usize {
        self.db.lock().unwrap().get_workspaces().unwrap().len()
    }
}

fn worktree_dirs(repo: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(repo.join(".worktrees").join("nergal"))
        .map(|entries| entries.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default()
}

#[test]
fn creating_a_workspace_stores_one_row_named_after_the_directory() {
    let w = world();
    let repo = w.dir.path().join("api");
    init_git_repo(&repo);

    let made = create_workspace_core(&w.db.lock().unwrap(), &repo).unwrap();

    assert!(made.created);
    assert_eq!(made.workspace.name, "api");
    assert!(made.workspace.is_git);
    assert_eq!(made.workspace.id.len(), 12);
    assert_eq!(w.workspace_count(), 1);
}

#[test]
fn a_directory_without_git_becomes_a_workspace_that_is_not_git() {
    let w = world();
    let dir = w.dir.path().join("notes");
    std::fs::create_dir_all(&dir).unwrap();

    let made = create_workspace_core(&w.db.lock().unwrap(), &dir).unwrap();

    assert!(made.created);
    assert!(!made.workspace.is_git);
}

#[test]
fn creating_the_same_path_twice_returns_the_first_workspace() {
    let w = world();
    let repo = w.dir.path().join("api");
    init_git_repo(&repo);

    let first = create_workspace_core(&w.db.lock().unwrap(), &repo).unwrap();
    let second = create_workspace_core(&w.db.lock().unwrap(), &repo).unwrap();

    assert!(!second.created);
    assert_eq!(second.workspace.id, first.workspace.id);
    assert_eq!(w.workspace_count(), 1);
}

#[test]
fn a_row_stored_with_a_trailing_separator_is_found_by_its_canonical_path() {
    let w = world();
    let repo = w.dir.path().join("api");
    init_git_repo(&repo);
    let stored = format!("{}/", repo.display());
    w.db.lock()
        .unwrap()
        .create_workspace("old-row", "api", &stored)
        .unwrap();

    let made = create_workspace_core(&w.db.lock().unwrap(), &repo).unwrap();

    assert!(!made.created);
    assert_eq!(made.workspace.id, "old-row");
    assert_eq!(w.workspace_count(), 1);
}

#[cfg(unix)]
#[test]
fn a_symlink_to_a_workspace_is_the_same_workspace() {
    let w = world();
    let repo = w.dir.path().join("api");
    init_git_repo(&repo);
    let link = w.dir.path().join("api-link");
    std::os::unix::fs::symlink(&repo, &link).unwrap();

    let first = create_workspace_core(&w.db.lock().unwrap(), &repo).unwrap();
    let through_link = create_workspace_core(&w.db.lock().unwrap(), &link).unwrap();

    assert!(!through_link.created);
    assert_eq!(through_link.workspace.id, first.workspace.id);
    assert_eq!(w.workspace_count(), 1);
}

#[test]
fn a_trailing_separator_is_the_same_workspace() {
    let w = world();
    let repo = w.dir.path().join("api");
    init_git_repo(&repo);
    let first = create_workspace_core(&w.db.lock().unwrap(), &repo).unwrap();

    let with_slash = PathBuf::from(format!("{}/", repo.display()));
    let again = create_workspace_core(&w.db.lock().unwrap(), &with_slash).unwrap();

    assert!(!again.created);
    assert_eq!(again.workspace.id, first.workspace.id);
}

#[test]
fn a_file_is_not_a_workspace() {
    let w = world();
    let file = w.dir.path().join("README.md");
    std::fs::write(&file, "x").unwrap();

    let result = create_workspace_core(&w.db.lock().unwrap(), &file);

    assert!(result.is_err());
    assert_eq!(w.workspace_count(), 0);
}

#[test]
fn the_first_session_of_a_workspace_uses_the_repository_root() {
    let w = world();
    let repo = w.git_workspace("W1");

    let session = w.create(w.input("W1", "main", 1_700_000_000)).unwrap();

    assert_eq!(session.worktree_path, None);
    assert_eq!(session.agent_id, "claude-code");
    assert!(worktree_dirs(&repo).is_empty());
    assert!(
        w.db.lock()
            .unwrap()
            .find_session(&session.id)
            .unwrap()
            .is_some()
    );
}

#[test]
fn a_later_session_of_a_git_workspace_gets_its_own_worktree() {
    let w = world();
    let repo = w.git_workspace("W1");
    w.create(w.input("W1", "main", 1_700_000_000)).unwrap();

    let session = w.create(w.input("W1", "docs", 1_700_000_001)).unwrap();

    let path = session.worktree_path.clone().unwrap();
    assert!(path.exists());
    assert!(path.starts_with(&repo));
    assert!(
        session
            .worktree_branch
            .as_deref()
            .unwrap()
            .starts_with("nergal/")
    );
}

#[test]
fn two_creates_in_the_same_second_get_different_ids_and_worktrees() {
    let w = world();
    w.git_workspace("W1");
    w.create(w.input("W1", "main", 1_700_000_000)).unwrap();

    let first = w.create(w.input("W1", "docs", 1_700_000_005)).unwrap();
    let second = w.create(w.input("W1", "docs", 1_700_000_005)).unwrap();

    assert_ne!(first.id, second.id);
    assert_ne!(first.worktree_path, second.worktree_path);
    assert!(first.worktree_path.unwrap().exists());
    assert!(second.worktree_path.unwrap().exists());
}

#[test]
fn insert_failure_leaves_no_worktree() {
    let w = world();
    let repo = w.git_workspace("W1");
    w.create(w.input("W1", "main", 1_700_000_000)).unwrap();
    w.db.lock()
        .unwrap()
        .conn()
        .execute_batch(
            "CREATE TRIGGER refuse_sessions BEFORE INSERT ON sessions \
             BEGIN SELECT RAISE(ABORT, 'insert refused'); END;",
        )
        .unwrap();

    let result = w.create(w.input("W1", "docs", 1_700_000_001));

    assert!(result.is_err());
    assert!(
        worktree_dirs(&repo).is_empty(),
        "the worktree of the failed create must be gone: {:?}",
        worktree_dirs(&repo)
    );
}

#[test]
fn a_session_of_a_non_git_workspace_shares_the_workspace_directory() {
    let w = world();
    w.plain_workspace("W2");
    w.create(w.input("W2", "main", 1_700_000_000)).unwrap();

    let second = w.create(w.input("W2", "extra", 1_700_000_001)).unwrap();

    assert_eq!(second.worktree_path, None);
}

#[test]
fn an_unknown_workspace_is_an_error() {
    let w = world();

    let result = w.create(w.input("nope", "x", 1_700_000_000));

    assert!(result.unwrap_err().contains("workspace not found"));
}

#[test]
fn the_launch_options_and_env_shells_are_stored_with_the_session() {
    let w = world();
    w.git_workspace("W1");
    let mut input = w.input("W1", "main", 1_700_000_000);
    input.launch_options = Some(crate::models::LaunchOptions {
        permission_preset: crate::models::PermissionPreset::Bypass,
        ..Default::default()
    });
    input.env_shells = Some(vec![
        crate::models::EnvShellDef {
            label: "dev".into(),
            command: "pnpm dev".into(),
            cwd: None,
            shell_id: None,
        },
        crate::models::EnvShellDef {
            label: "blank".into(),
            command: "  ".into(),
            cwd: None,
            shell_id: None,
        },
    ]);

    let session = w.create(input).unwrap();

    assert_eq!(
        session.launch_options.unwrap().permission_preset,
        crate::models::PermissionPreset::Bypass
    );
    assert_eq!(session.env_shells.len(), 1);
}

fn config_with(override_agent: Option<(&Path, &str)>, default_agent: Option<&str>) -> Config {
    let mut cfg = Config {
        default_agent: default_agent.map(String::from),
        ..Config::default()
    };
    if let Some((repo, agent)) = override_agent {
        cfg.agent_overrides
            .insert(Config::canonicalize_project_path(repo), agent.into());
    }
    cfg
}

#[test]
fn the_agent_is_the_project_override_then_the_default_then_claude_code() {
    let w = world();
    let repo = w.dir.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();

    let resolve = |cfg: &Config, explicit: Option<&str>| {
        resolve_session_agent(cfg, &repo, explicit, &w.agents).map(|id| id.as_str().to_string())
    };

    assert_eq!(
        resolve(&config_with(Some((&repo, "codex")), Some("opencode")), None).unwrap(),
        "codex"
    );
    assert_eq!(
        resolve(&config_with(None, Some("codex")), None).unwrap(),
        "codex"
    );
    assert_eq!(
        resolve(&config_with(None, None), None).unwrap(),
        "claude-code"
    );
}

#[test]
fn an_explicit_agent_wins_over_the_config() {
    let w = world();
    let repo = w.dir.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let cfg = config_with(Some((&repo, "codex")), None);

    let agent = resolve_session_agent(&cfg, &repo, Some("claude-code"), &w.agents).unwrap();

    assert_eq!(agent.as_str(), "claude-code");
}

#[test]
fn an_agent_that_is_not_registered_is_refused() {
    let w = world();
    let repo = w.dir.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();

    for bad in ["not-an-agent", "Bad Id!"] {
        assert!(
            resolve_session_agent(&Config::default(), &repo, Some(bad), &w.agents).is_err(),
            "{bad} must be refused"
        );
    }
}
