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

fn approve(b: &Built, id: &str, edits: ApproveEdits) -> Result<crate::models::Session, String> {
    let pty = crate::pty::PtyManager::new();
    approve_worktree_core(
        ApproveDeps {
            gate: &b.env.ctx.worktree_gate,
            db: &b.env.ctx.db,
            agents: &b.env.ctx.agents,
            plan_watcher: &b.watcher,
            pty: &pty,
            delivery: &crate::mcp::delivery::NoopDelivery,
            agent_worktrees: AgentWorktreesConfig {
                enabled: true,
                ..Default::default()
            },
            cross_session: Default::default(),
            resolve_agent: config_agent_resolver(Default::default()),
        },
        id,
        edits,
        true,
    )
}

fn approve_with_switch(
    b: &Built,
    id: &str,
    enabled: bool,
) -> Result<crate::models::Session, String> {
    let pty = crate::pty::PtyManager::new();
    approve_worktree_core(
        ApproveDeps {
            gate: &b.env.ctx.worktree_gate,
            db: &b.env.ctx.db,
            agents: &b.env.ctx.agents,
            plan_watcher: &b.watcher,
            pty: &pty,
            delivery: &crate::mcp::delivery::NoopDelivery,
            agent_worktrees: AgentWorktreesConfig {
                enabled,
                ..Default::default()
            },
            cross_session: Default::default(),
            resolve_agent: config_agent_resolver(Default::default()),
        },
        id,
        ApproveEdits::default(),
        true,
    )
}

fn session_count(b: &Built) -> usize {
    b.env
        .ctx
        .with_db(|db| db.session_count_for_workspace("B1"))
        .unwrap()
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
fn a_branch_name_prefixes_the_worktree_directory_under_the_nergal_folder() {
    let b = built();

    let session = build(
        &b,
        &request(&b, "r1", Some("parser-tests")),
        1_700_000_000,
        &claude,
    )
    .unwrap();

    let path = session.worktree_path.unwrap();
    assert_eq!(
        path.parent(),
        Some(b.repo.join(".worktrees").join("nergal").as_path())
    );
    assert!(
        path.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("parser-tests-"))
    );
}

#[test]
fn nothing_created_before_approval() {
    let b = built();
    b.env
        .ctx
        .worktree_gate
        .insert_pending(request(&b, "r1", Some("feat")));

    assert!(matches!(
        b.env.ctx.worktree_gate.status("r1"),
        WorktreeRequestState::Pending
    ));
    assert!(!b.repo.join(".worktrees").join("nergal").exists());
    assert_eq!(session_count(&b), 0);

    let session = approve(&b, "r1", ApproveEdits::default()).unwrap();

    assert!(session.worktree_path.is_some_and(|p| p.exists()));
    assert_eq!(session_count(&b), 1);
}

#[test]
fn user_edits_before_approving() {
    let b = built();
    b.env
        .ctx
        .worktree_gate
        .insert_pending(request(&b, "r1", Some("agent-branch")));

    let session = approve(
        &b,
        "r1",
        ApproveEdits {
            branch: Some("edited-branch".into()),
            ..Default::default()
        },
    )
    .unwrap();

    let dir = session.worktree_path.unwrap();
    assert!(
        dir.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("edited-branch-"))
    );
    let (_, first_turn) = build_worktree_session(
        &request(&b, "r2", Some("agent-branch")),
        Some("edited prompt".into()),
        None,
        None,
        None,
        &b.env.ctx.db,
        &b.env.ctx.agents,
        &b.watcher,
        BuildStamp::next_with_ts(1_700_000_000),
        &claude,
    )
    .unwrap();
    assert_eq!(first_turn, "edited prompt");
}

#[test]
fn two_auto_approved_creates_in_the_same_second() {
    let b = built();
    let branches = [Some("feat-a"), Some("feat-b"), None, None];
    for (n, branch) in branches.iter().enumerate() {
        b.env
            .ctx
            .worktree_gate
            .insert_auto_inflight(request(&b, &format!("a{n}"), *branch));
    }

    let sessions: Vec<_> = (0..branches.len())
        .map(|n| approve(&b, &format!("a{n}"), ApproveEdits::default()).unwrap())
        .collect();

    for (n, session) in sessions.iter().enumerate() {
        assert!(matches!(
            b.env.ctx.worktree_gate.status(&format!("a{n}")),
            WorktreeRequestState::Approved { .. }
        ));
        for other in &sessions[n + 1..] {
            assert_ne!(session.id, other.id);
            assert_ne!(session.worktree_path, other.worktree_path);
        }
    }
}

#[test]
fn two_sessions_in_the_same_second() {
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
fn two_sessions_in_the_same_second_without_a_branch_name() {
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
fn per_project_agent_override_is_honored() {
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

#[test]
fn approval_through_ctl_reuses_the_core() {
    let b = built();
    b.env
        .ctx
        .worktree_gate
        .insert_pending(request(&b, "R1", Some("feat")));

    let session = approve_with_switch(&b, "R1", true).unwrap();

    assert!(matches!(
        b.env.ctx.worktree_gate.status("R1"),
        WorktreeRequestState::Approved { session_id } if session_id == session.id
    ));
    assert_eq!(b.env.ctx.worktree_gate.take_outcomes("R").len(), 1);
}

#[test]
fn feature_switch_still_halts_approval() {
    let b = built();
    b.env
        .ctx
        .worktree_gate
        .insert_pending(request(&b, "R1", Some("feat")));

    let err = approve_with_switch(&b, "R1", false).unwrap_err();

    assert_eq!(err, "feature disabled before approval");
    assert!(matches!(
        b.env.ctx.worktree_gate.status("R1"),
        WorktreeRequestState::Failed { reason } if reason == "feature disabled before approval"
    ));
    assert_eq!(session_count(&b), 0);
}
