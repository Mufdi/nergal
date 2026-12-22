use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::*;
use crate::agents::state::AgentRuntimeState;
use crate::ctl::commands::git_files_support::make_fifo;
use crate::db::Database;
use crate::plan_state::PlanStateManager;

struct Fixture {
    dir: tempfile::TempDir,
    db: crate::db::SharedDb,
    plans: SharedPlanState,
    agents: AgentRuntimeState,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("ipc")).unwrap();
    let plans_dir = dir.path().join("plans");
    std::fs::create_dir_all(&plans_dir).unwrap();
    Fixture {
        db: Arc::new(Mutex::new(Database::open_in_memory().unwrap())),
        plans: Arc::new(Mutex::new(PlanStateManager::new(plans_dir))),
        agents: AgentRuntimeState::bootstrap().unwrap(),
        dir,
    }
}

fn review_event(fifo: &std::path::Path, plan: &str) -> HookEvent {
    serde_json::from_value(json!({
        "hook_event_name": "PlanReview",
        "session_id": "C1",
        "tool_name": "ExitPlanMode",
        "tool_input": {"plan": plan},
        "fifo_path": fifo.to_string_lossy(),
    }))
    .unwrap()
}

fn start_review(fx: &Fixture, name: &str, plan: &str) -> std::path::PathBuf {
    let fifo = fx.dir.path().join("ipc").join(name);
    make_fifo(&fifo);
    let emit = |_: &str, _: Value| {};
    handle_plan_review(
        &emit,
        &fx.db,
        &fx.plans,
        &fx.agents,
        &review_event(&fifo, plan),
        Some("N1"),
        Some(&fx.dir.path().join("ipc")),
    );
    fifo
}

fn review_content(fx: &Fixture) -> Option<String> {
    fx.plans
        .lock()
        .unwrap()
        .get_or_create("N1")
        .review_plan
        .as_ref()
        .map(|plan| plan.content.clone())
}

fn current_content(fx: &Fixture) -> Option<String> {
    fx.plans
        .lock()
        .unwrap()
        .get_or_create("N1")
        .current_content()
        .map(str::to_string)
}

#[test]
fn the_review_slot_is_cleared_when_the_session_releases_the_review() {
    let fx = fixture();
    start_review(&fx, "plan-1.fifo", "# One\n");
    assert_eq!(review_content(&fx).as_deref(), Some("# One\n"));

    close_plan_review(&fx.agents, &fx.plans, "N1");

    assert_eq!(review_content(&fx), None);
    assert_eq!(current_content(&fx).as_deref(), Some("# One\n"));
    assert!(fx.agents.claude_code.peek_pending_plan_fifo("N1").is_none());
}

#[test]
fn a_replacement_registration_replaces_the_review_slot() {
    let fx = fixture();
    start_review(&fx, "plan-1.fifo", "# One\n");

    start_review(&fx, "plan-2.fifo", "# Two\n");

    assert_eq!(review_content(&fx).as_deref(), Some("# Two\n"));
    assert_eq!(current_content(&fx).as_deref(), Some("# Two\n"));
}

#[test]
fn a_claim_clears_the_review_slot_and_keeps_the_current_plan() {
    let fx = fixture();
    let fifo = start_review(&fx, "plan-1.fifo", "# One\n");
    let reader = std::thread::spawn({
        let fifo = fifo.clone();
        move || std::fs::read(&fifo).unwrap_or_default()
    });

    let result = crate::commands::plans::submit_plan_decision_core(
        &fx.plans,
        &fx.agents,
        "N1",
        &fifo.to_string_lossy(),
        true,
        None,
        Some(&fifo),
    );
    let _ = reader.join();

    assert!(result.is_ok(), "{result:?}");
    assert_eq!(review_content(&fx), None);
    assert_eq!(current_content(&fx).as_deref(), Some("# One\n"));
}

#[test]
fn a_replacement_review_with_no_resolved_plan_does_not_keep_the_old_slot() {
    let fx = fixture();
    start_review(&fx, "plan-1.fifo", "# One\n");
    assert_eq!(review_content(&fx).as_deref(), Some("# One\n"));

    let fifo = fx.dir.path().join("ipc").join("plan-2.fifo");
    make_fifo(&fifo);
    let emit = |_: &str, _: Value| {};
    let empty = serde_json::from_value(json!({
        "hook_event_name": "PlanReview",
        "session_id": "C1",
        "tool_name": "ExitPlanMode",
        "tool_input": {},
        "fifo_path": fifo.to_string_lossy(),
    }))
    .unwrap();
    handle_plan_review(
        &emit,
        &fx.db,
        &fx.plans,
        &fx.agents,
        &empty,
        Some("N1"),
        Some(&fx.dir.path().join("ipc")),
    );

    assert_eq!(review_content(&fx), None);
    assert!(fx.agents.claude_code.peek_pending_plan_fifo("N1").is_some());
}
