use super::*;
use crate::agents::claude_code::plan::PlanWatcher;
use crate::db::Database;
use crate::mcp::delivery::test_support::MockDelivery;
use crate::models::{Session, SessionStatus};
use std::sync::{Arc, Mutex};

const THREAD: &str = "0199a1b2-0000-7000-8000-000000000001";

fn request(id: &str, session: &str) -> PendingWorktreeRequest {
    PendingWorktreeRequest {
        settings_cwd: None,
        id: id.into(),
        kind: RequestKind::Create,
        requesting_session: session.into(),
        workspace_id: "ws1".into(),
        repo_path: PathBuf::from("/nonexistent-repo"),
        branch_name: Some("feature".into()),
        prompt: "do the thing".into(),
        agent: None,
        permission_preset: Some("bypass".into()),
        startup_command: None,
        allow_skip_in_cycle: false,
        launch_options: None,
        created_at: 0,
        timeout_secs: 3600,
    }
}

fn resume_request(session: &str, target: &str, prompt: &str) -> PendingWorktreeRequest {
    PendingWorktreeRequest {
        settings_cwd: None,
        kind: RequestKind::Resume {
            target_session_id: target.into(),
        },
        prompt: prompt.into(),
        permission_preset: None,
        ..request("resume-1", session)
    }
}

#[test]
fn listing_returns_every_pending_request_with_its_resource_block() {
    let gate = WorktreeGateState::default();
    gate.insert_pending(request("R1", "A"));
    gate.insert_pending(request("R2", "B"));

    let views = list_worktree_requests_core(&gate, 8);

    let mut ids: Vec<&str> = views.iter().map(|v| v.request.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(ids, vec!["R1", "R2"]);
    assert!(views.iter().all(|v| v.resources.soft_cap == 8));
}

#[test]
fn listing_skips_requests_that_are_already_resolved() {
    let gate = WorktreeGateState::default();
    gate.insert_pending(request("R1", "A"));
    gate.insert_pending(request("R2", "A"));
    gate.take_pending("R2");

    let views = list_worktree_requests_core(&gate, 8);

    assert_eq!(views.len(), 1);
    assert_eq!(views[0].request.id, "R1");
}

#[test]
fn denying_a_pending_request_resolves_it_as_denied() {
    let gate = WorktreeGateState::default();
    let agents = AgentRuntimeState::bootstrap().unwrap();
    gate.insert_pending(request("R3", "A"));

    deny_worktree_core(&gate, &MockDelivery::new(false), &agents, "R3", None).unwrap();

    assert!(matches!(gate.status("R3"), WorktreeRequestState::Denied));
    assert!(gate.list_pending().is_empty());
}

#[test]
fn denying_a_request_that_is_not_pending_is_refused() {
    let gate = WorktreeGateState::default();
    let agents = AgentRuntimeState::bootstrap().unwrap();

    let result = deny_worktree_core(&gate, &MockDelivery::new(false), &agents, "gone", None);

    assert_eq!(result.unwrap_err(), NO_LONGER_PENDING);
}

#[test]
fn a_denial_through_the_gate_button_reads_as_denied_by_the_user() {
    let gate = WorktreeGateState::default();
    let agents = AgentRuntimeState::bootstrap().unwrap();
    gate.insert_pending(request("R3", "A"));

    deny_worktree_core(&gate, &MockDelivery::new(false), &agents, "R3", None).unwrap();

    let notes = gate.take_outcomes("A");
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("denied by the user"), "{}", notes[0]);
}

#[test]
fn deny_names_the_caller() {
    let gate = WorktreeGateState::default();
    let agents = AgentRuntimeState::bootstrap().unwrap();
    gate.insert_pending(request("R3", "A"));

    deny_worktree_core(
        &gate,
        &MockDelivery::new(false),
        &agents,
        "R3",
        Some("api-fix"),
    )
    .unwrap();

    let notes = gate.take_outcomes("A");
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("ctl"), "{}", notes[0]);
    assert!(notes[0].contains("api-fix"), "{}", notes[0]);
    assert!(!notes[0].contains("denied by the user"), "{}", notes[0]);
}

#[test]
fn deny_through_ctl() {
    let gate = WorktreeGateState::default();
    let agents = AgentRuntimeState::bootstrap().unwrap();
    gate.insert_pending(request("R3", "A"));

    deny_worktree_core(
        &gate,
        &MockDelivery::new(false),
        &agents,
        "R3",
        Some("api-fix"),
    )
    .unwrap();

    assert!(matches!(gate.status("R3"), WorktreeRequestState::Denied));
    assert!(gate.list_pending().is_empty());
    assert_eq!(gate.take_outcomes("A").len(), 1);
}

fn ctx_db() -> crate::db::SharedDb {
    let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    db.lock()
        .unwrap()
        .create_workspace("ws1", "ws", "/tmp/repo")
        .unwrap();
    db
}

fn seed(db: &crate::db::SharedDb, id: &str, agent: &str, internal: Option<&str>) {
    let session = Session {
        id: id.to_string(),
        name: id.to_string(),
        workspace_id: "ws1".into(),
        worktree_path: None,
        worktree_branch: None,
        merge_target: None,
        status: SessionStatus::Idle,
        created_at: 0,
        updated_at: 0,
        agent_id: agent.to_string(),
        agent_internal_session_id: internal.map(String::from),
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
    db.lock().unwrap().create_session(&session).unwrap();
}

fn cross(enabled: bool) -> crate::config::CrossSessionConfig {
    crate::config::CrossSessionConfig {
        enabled,
        max_hops: 4,
        deadline_secs: 1800,
    }
}

fn resume(
    db: &crate::db::SharedDb,
    agents: &AgentRuntimeState,
    prompt: &str,
    cross_cfg: &crate::config::CrossSessionConfig,
    target: &str,
) -> Result<(Session, ResumeDelivery), String> {
    let watcher = Arc::new(Mutex::new(PlanWatcher::for_tests().unwrap()));
    resume_session_core(
        &resume_request("REQ", target, prompt),
        target,
        None,
        cross_cfg,
        db,
        agents,
        &watcher,
    )
}

#[test]
fn reviving_a_session_that_takes_a_launch_prompt_delivers_the_labeled_message() {
    let db = ctx_db();
    let agents = AgentRuntimeState::bootstrap().unwrap();
    seed(&db, "S5", "claude-code", None);
    let (session, delivery) = resume(
        &db,
        &agents,
        "continue with the failing test",
        &cross(true),
        "S5",
    )
    .unwrap();

    assert_eq!(session.id, "S5");
    let ResumeDelivery::LaunchText(text) = delivery else {
        panic!("a prompted agent takes the message as launch text");
    };
    assert!(text.contains("advisory"), "{text}");
    assert!(text.contains("continue with the failing test"), "{text}");
    assert!(text.contains("REQ"), "the requester is named: {text}");
}

#[test]
fn reviving_without_a_message_delivers_nothing() {
    let db = ctx_db();
    let agents = AgentRuntimeState::bootstrap().unwrap();
    seed(&db, "S5", "claude-code", None);

    let (_, delivery) = resume(&db, &agents, "   ", &cross(true), "S5").unwrap();

    assert!(matches!(delivery, ResumeDelivery::Nothing));
}

#[test]
fn a_codex_revive_stores_the_message_as_a_thread_for_the_session() {
    let db = ctx_db();
    let agents = AgentRuntimeState::bootstrap().unwrap();
    seed(&db, "S6", "codex", Some(THREAD));

    let (_, delivery) = resume(&db, &agents, "go on", &cross(true), "S6").unwrap();

    assert!(matches!(delivery, ResumeDelivery::Stored { .. }));
    assert_eq!(
        db.lock()
            .unwrap()
            .cross_session_all_threads()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_codex_revive_with_a_message_needs_cross_session_messaging() {
    let db = ctx_db();
    let agents = AgentRuntimeState::bootstrap().unwrap();
    seed(&db, "S6", "codex", Some(THREAD));

    let result = resume(&db, &agents, "go on", &cross(false), "S6");

    assert!(result.is_err());
    assert_eq!(
        db.lock()
            .unwrap()
            .cross_session_all_threads()
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn a_session_that_is_live_is_not_revived() {
    let db = ctx_db();
    let agents = AgentRuntimeState::bootstrap().unwrap();
    seed(&db, "S1", "claude-code", None);
    agents.register_session("S1", crate::agents::AgentId::claude_code());
    agents.mark_live("S1", "pty-1");

    let result = resume(&db, &agents, "hi", &cross(true), "S1");

    assert!(result.unwrap_err().contains("became live"));
}

#[test]
fn an_unknown_session_is_not_revived() {
    let db = ctx_db();
    let agents = AgentRuntimeState::bootstrap().unwrap();

    let result = resume(&db, &agents, "hi", &cross(true), "ghost");

    assert!(result.is_err());
}

#[test]
fn a_revived_session_is_registered_and_marked_busy_until_its_first_stop() {
    let db = ctx_db();
    let agents = AgentRuntimeState::bootstrap().unwrap();
    seed(&db, "S5", "claude-code", None);

    resume(&db, &agents, "", &cross(true), "S5").unwrap();

    assert!(agents.resolve("S5").is_some());
    assert_eq!(agents.session_activity("S5").unwrap().mode, "running");
}
