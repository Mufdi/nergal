use super::*;
use crate::agents::claude_code::plan::PlanWatcher;
use crate::ctl::fake_host::{TestEnv, init_git_repo};
use std::sync::Mutex;

struct Built {
    env: TestEnv,
    repo: PathBuf,
    watcher: crate::agents::claude_code::plan::SharedPlanWatcher,
}

fn built() -> Built {
    let env = TestEnv::new(Default::default());
    let repo = env.dir.path().join("repo-b1");
    init_git_repo(&repo);
    env.ctx
        .with_db(|db| db.create_workspace("B1", "b1", &repo.to_string_lossy()))
        .unwrap();
    let watcher = Arc::new(Mutex::new(PlanWatcher::for_tests().unwrap()));
    Built { env, repo, watcher }
}

fn request(b: &Built, id: &str, branch: Option<&str>) -> PendingWorktreeRequest {
    PendingWorktreeRequest {
        settings_cwd: None,
        id: id.into(),
        kind: RequestKind::Create,
        requesting_session: "R".into(),
        workspace_id: "B1".into(),
        repo_path: b.repo.clone(),
        branch_name: branch.map(String::from),
        prompt: "do it".into(),
        agent: None,
        permission_preset: None,
        startup_command: None,
        allow_skip_in_cycle: false,
        launch_options: None,
        created_at: 0,
        timeout_secs: 60,
    }
}

fn build(
    b: &Built,
    req: &PendingWorktreeRequest,
    ts: u64,
    resolver: &AgentResolver,
) -> Result<crate::models::Session, String> {
    build_worktree_session(
        req,
        None,
        None,
        None,
        None,
        &b.env.ctx.db,
        &b.env.ctx.agents,
        &b.watcher,
        BuildStamp::next_with_ts(ts),
        resolver,
    )
    .map(|(session, _)| session)
}

fn claude(_: &std::path::Path) -> crate::agents::AgentId {
    crate::agents::AgentId::new("claude-code").unwrap()
}

fn assert_distinct(a: &crate::models::Session, b: &crate::models::Session) {
    assert_ne!(a.id, b.id);
    assert_ne!(a.worktree_path, b.worktree_path);
    assert!(a.worktree_path.as_ref().is_some_and(|p| p.exists()));
    assert!(b.worktree_path.as_ref().is_some_and(|p| p.exists()));
}

#[test]
fn two_builds_in_one_second_with_different_branches_do_not_collide() {
    let b = built();
    let first = build(
        &b,
        &request(&b, "r1", Some("feat-a")),
        1_700_000_000,
        &claude,
    )
    .unwrap();
    let second = build(
        &b,
        &request(&b, "r2", Some("feat-b")),
        1_700_000_000,
        &claude,
    )
    .unwrap();

    assert_distinct(&first, &second);
}

#[test]
fn two_builds_in_one_second_without_a_branch_name_do_not_collide() {
    let b = built();
    let first = build(&b, &request(&b, "r1", None), 1_700_000_000, &claude).unwrap();
    let second = build(&b, &request(&b, "r2", None), 1_700_000_000, &claude).unwrap();

    assert_distinct(&first, &second);
}

#[test]
fn two_builds_in_one_second_with_the_same_branch_do_not_collide() {
    let b = built();
    let first = build(&b, &request(&b, "r1", Some("same")), 1_700_000_000, &claude).unwrap();
    let second = build(&b, &request(&b, "r2", Some("same")), 1_700_000_000, &claude).unwrap();

    assert_distinct(&first, &second);
}

#[test]
fn the_per_project_override_decides_the_session_agent() {
    let b = built();
    let mut cfg = crate::config::Config::default();
    cfg.agent_overrides.insert(
        crate::config::Config::canonicalize_project_path(&b.repo),
        "codex".into(),
    );
    let with_override = config_agent_resolver(cfg);
    let without_override = config_agent_resolver(crate::config::Config::default());

    let overridden = build(
        &b,
        &request(&b, "r1", Some("o")),
        1_700_000_001,
        &*with_override,
    )
    .unwrap();
    let default = build(
        &b,
        &request(&b, "r2", Some("d")),
        1_700_000_002,
        &*without_override,
    )
    .unwrap();

    assert_eq!(overridden.agent_id, "codex");
    assert_eq!(default.agent_id, "claude-code");
}

#[test]
fn the_build_and_core_bodies_never_read_the_real_config() {
    let src = include_str!("worktree_sessions.rs");
    let body = |name: &str| {
        let start = src.find(name).unwrap_or_else(|| panic!("{name} missing"));
        let rest = &src[start..];
        let end = rest[1..]
            .find("\npub ")
            .map(|i| i + 1)
            .unwrap_or(rest.len());
        rest[..end].to_string()
    };
    for name in ["fn build_worktree_session(", "fn approve_worktree_core("] {
        assert!(
            !body(name).contains("Config::load"),
            "{name} must take its config as a parameter"
        );
    }
}
