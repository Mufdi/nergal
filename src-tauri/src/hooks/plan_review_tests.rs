use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::*;
use crate::agents::state::AgentRuntimeState;
use crate::ctl::commands::git_files_support::make_fifo;
use crate::db::Database;
use crate::plan_state::PlanStateManager;

struct Fixture {
    dir: tempfile::TempDir,
    ipc: PathBuf,
    db: SharedDb,
    plans: SharedPlanState,
    agents: AgentRuntimeState,
    events: Arc<Mutex<Vec<(String, Value)>>>,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let ipc = dir.path().join("ipc");
    let plans_dir = dir.path().join("plans");
    std::fs::create_dir_all(&ipc).unwrap();
    std::fs::create_dir_all(&plans_dir).unwrap();
    Fixture {
        db: Arc::new(Mutex::new(Database::open_in_memory().unwrap())),
        plans: Arc::new(Mutex::new(PlanStateManager::new(plans_dir))),
        agents: AgentRuntimeState::bootstrap().unwrap(),
        events: Arc::new(Mutex::new(Vec::new())),
        ipc,
        dir,
    }
}

fn plan_review(claude_id: &str, fifo: &std::path::Path, plan: &str) -> HookEvent {
    serde_json::from_value(json!({
        "hook_event_name": "PlanReview",
        "session_id": claude_id,
        "tool_name": "ExitPlanMode",
        "tool_input": {"plan": plan},
        "fifo_path": fifo.to_string_lossy(),
    }))
    .unwrap()
}

impl Fixture {
    fn run(&self, event: &HookEvent, nergal: &str) {
        let events = self.events.clone();
        let emit = move |name: &str, payload: Value| {
            events.lock().unwrap().push((name.to_string(), payload));
        };
        handle_plan_review(
            &emit,
            &self.db,
            &self.plans,
            &self.agents,
            event,
            Some(nergal),
            Some(&self.ipc),
        );
    }

    fn fifo(&self, name: &str) -> PathBuf {
        let path = self.ipc.join(name);
        make_fifo(&path);
        path
    }

    fn emitted(&self, name: &str) -> Vec<Value> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter(|(event, _)| event == name)
            .map(|(_, payload)| payload.clone())
            .collect()
    }
}

#[test]
fn ctl_sees_the_plan_the_hook_stored() {
    let fx = fixture();
    let fifo = fx.fifo("plan-1.fifo");

    fx.run(&plan_review("C1", &fifo, "# Reviewed\n"), "N1");

    let mut mgr = fx.plans.lock().unwrap();
    let under_nergal = mgr.get_or_create("N1");
    assert_eq!(under_nergal.current_content(), Some("# Reviewed\n"));
    assert!(under_nergal.review_plan.is_some());
    assert_eq!(
        mgr.get_or_create("C1").current_content(),
        None,
        "nothing is stored under the Claude Code id"
    );
    drop(mgr);
    assert_eq!(
        fx.agents.claude_code.peek_pending_plan_fifo("N1"),
        Some(fifo)
    );
    let ready = fx.emitted("plan:ready");
    assert_eq!(ready.len(), 1, "{ready:?}");
    assert_eq!(ready[0]["session_id"], "N1");
}

#[test]
fn reviewed_slot_lifecycle() {
    let fx = fixture();
    let first = fx.fifo("plan-1.fifo");
    let second = fx.fifo("plan-2.fifo");

    fx.run(&plan_review("C1", &first, "# One\n"), "N1");
    let one = fx
        .plans
        .lock()
        .unwrap()
        .get_or_create("N1")
        .review_plan
        .as_ref()
        .map(|plan| plan.content.clone());
    fx.run(&plan_review("C1", &second, "# Two\n"), "N1");
    let two = fx
        .plans
        .lock()
        .unwrap()
        .get_or_create("N1")
        .review_plan
        .as_ref()
        .map(|plan| plan.content.clone());

    assert_eq!(one.as_deref(), Some("# One\n"));
    assert_eq!(two.as_deref(), Some("# Two\n"));
    assert_eq!(
        fx.agents.claude_code.peek_pending_plan_fifo("N1"),
        Some(second)
    );
}

#[test]
fn browsing_a_plan_keeps_the_review_plan_after_the_hook() {
    let fx = fixture();
    let fifo = fx.fifo("plan-1.fifo");
    let other = fx.dir.path().join("plans").join("other.md");
    std::fs::write(&other, "# Other\n").unwrap();
    fx.run(&plan_review("C1", &fifo, "# Reviewed\n"), "N1");

    let mut mgr = fx.plans.lock().unwrap();
    let runtime = mgr.get_or_create("N1");
    runtime.load_plan(&other).unwrap();

    assert_eq!(runtime.current_content(), Some("# Other\n"));
    assert_eq!(
        runtime
            .review_plan
            .as_ref()
            .map(|plan| plan.content.as_str()),
        Some("# Reviewed\n")
    );
}

#[test]
fn a_second_review_registered_while_the_first_is_open_replaces_it() {
    let fx = fixture();
    let first = fx.fifo("plan-1.fifo");
    let second = fx.fifo("plan-2.fifo");

    fx.run(&plan_review("C1", &first, "# One\n"), "N1");
    fx.run(&plan_review("C1", &second, "# Two\n"), "N1");

    assert_eq!(
        fx.agents.claude_code.peek_pending_plan_fifo("N1"),
        Some(second)
    );
    assert_eq!(fx.emitted("plan:ready").len(), 2);
}

#[test]
fn a_fifo_outside_the_ipc_dir_is_not_registered() {
    let fx = fixture();
    let outside = fx.dir.path().join("outside.fifo");
    make_fifo(&outside);

    fx.run(&plan_review("C1", &outside, "# Plan\n"), "N1");

    assert_eq!(fx.agents.claude_code.peek_pending_plan_fifo("N1"), None);
}
