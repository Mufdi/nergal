use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::*;
use crate::agents::state::AgentRuntimeState;
use crate::ctl::commands::git_files_support::{fifo_reader, make_fifo};
use crate::plan_state::{PlanStateManager, SharedPlanState};

struct Fixture {
    dir: tempfile::TempDir,
    plans: SharedPlanState,
    agents: AgentRuntimeState,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let plans_dir = dir.path().join("plans");
    std::fs::create_dir_all(&plans_dir).unwrap();
    Fixture {
        plans: Arc::new(Mutex::new(PlanStateManager::new(plans_dir))),
        agents: AgentRuntimeState::bootstrap().unwrap(),
        dir,
    }
}

impl Fixture {
    fn review(&self, session: &str, name: &str, content: &str) -> PathBuf {
        let path = self.dir.path().join("plans").join(name);
        std::fs::write(&path, content).unwrap();
        let mut mgr = self.plans.lock().unwrap();
        let runtime = mgr.get_or_create(session);
        runtime.set_plan(path.clone(), content.to_string());
        runtime.set_review_plan(path.clone(), content.to_string());
        path
    }

    fn fifo(&self, session: &str, name: &str) -> PathBuf {
        let fifo = self.dir.path().join(name);
        make_fifo(&fifo);
        self.agents
            .claude_code
            .register_pending_plan_fifo(session, fifo.clone());
        fifo
    }

    fn decide(
        &self,
        session: &str,
        fifo: &Path,
        approved: bool,
        feedback: Option<&str>,
        pinned: Option<&Path>,
    ) -> Result<(), String> {
        submit_plan_decision_core(
            &self.plans,
            &self.agents,
            session,
            &fifo.to_string_lossy(),
            approved,
            feedback,
            pinned,
        )
    }
}

fn payload(bytes: Vec<u8>) -> serde_json::Value {
    serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
}

#[test]
fn approving_writes_approved_true_to_the_fifo() {
    let fx = fixture();
    fx.review("N1", "p.md", "# Plan\n");
    let fifo = fx.fifo("N1", "n1.fifo");
    let reader = fifo_reader(&fifo);

    fx.decide("N1", &fifo, true, None, None).unwrap();

    assert_eq!(
        payload(reader.join().unwrap()),
        serde_json::json!({"approved": true})
    );
}

#[test]
fn one_builder_for_the_deny_text() {
    let fx = fixture();
    fx.review("N1", "p.md", "# Plan\n");
    let fifo = fx.fifo("N1", "n1.fifo");
    let reader = fifo_reader(&fifo);

    fx.decide("N1", &fifo, false, Some("use a smaller step"), None)
        .unwrap();

    let written = payload(reader.join().unwrap());
    let message = written["message"].as_str().unwrap();
    assert_eq!(written["approved"], false);
    assert!(
        message.starts_with("YOUR PLAN WAS NOT APPROVED."),
        "{message}"
    );
    assert!(message.ends_with("use a smaller step"), "{message}");
    assert_eq!(message, deny_message(Some("use a smaller step")));
}

#[test]
fn a_dirty_plan_is_saved_before_the_decision() {
    let fx = fixture();
    let path = fx.review("N1", "p.md", "# Plan\n");
    fx.plans
        .lock()
        .unwrap()
        .get_or_create("N1")
        .current_plan
        .as_mut()
        .unwrap()
        .content = "# Plan edited\n".to_string();
    let fifo = fx.fifo("N1", "n1.fifo");
    let reader = fifo_reader(&fifo);

    fx.decide("N1", &fifo, true, None, None).unwrap();

    reader.join().unwrap();
    assert_eq!(std::fs::read_to_string(path).unwrap(), "# Plan edited\n");
}

#[test]
fn edited_plan_that_cannot_be_saved_blocks_the_decision() {
    let fx = fixture();
    let path = fx.review("N1", "p.md", "# Plan\n");
    fx.plans
        .lock()
        .unwrap()
        .get_or_create("N1")
        .current_plan
        .as_mut()
        .unwrap()
        .content = "# Plan edited\n".to_string();
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    let fifo = fx.fifo("N1", "n1.fifo");
    let reader = fifo_reader(&fifo);

    let result = fx.decide("N1", &fifo, true, None, None);

    assert!(result.is_err());
    assert!(
        fx.agents.claude_code.peek_pending_plan_fifo("N1").is_some(),
        "the registration stays so a later decision still works"
    );
    std::fs::remove_dir(&path).unwrap();
    fx.decide("N1", &fifo, true, None, None).unwrap();
    assert_eq!(
        payload(reader.join().unwrap()),
        serde_json::json!({"approved": true})
    );
}

#[test]
fn panel_and_ctl_race_for_one_review() {
    let fx = Arc::new(fixture());
    fx.review("N1", "p.md", "# Plan\n");
    let fifo = fx.fifo("N1", "n1.fifo");
    let reader = fifo_reader(&fifo);

    let handles: Vec<_> = (0..2)
        .map(|_| {
            let fx = fx.clone();
            let fifo = fifo.clone();
            std::thread::spawn(move || fx.decide("N1", &fifo, true, None, None).is_ok())
        })
        .collect();
    let wins = handles
        .into_iter()
        .map(|h| h.join().unwrap())
        .filter(|won| *won)
        .count();

    assert_eq!(wins, 1);
    assert_eq!(
        std::str::from_utf8(&reader.join().unwrap())
            .unwrap()
            .matches("approved")
            .count(),
        1
    );
}

#[test]
fn released_review() {
    let fx = fixture();
    fx.review("N1", "p.md", "# Plan\n");
    let fifo = fx.dir.path().join("gone.fifo");

    let result = fx.decide("N1", &fifo, true, None, None);

    assert_eq!(
        result.unwrap_err(),
        "no pending plan review for this decision path"
    );
}

#[test]
fn a_pinned_path_that_changed_is_refused_and_the_fifo_stays_untouched() {
    let fx = fixture();
    let first = fx.review("N1", "first.md", "# First\n");
    let fifo = fx.fifo("N1", "n1.fifo");
    fx.review("N1", "second.md", "# Second\n");

    let result = fx.decide("N1", &fifo, true, None, Some(&first));

    assert!(result.is_err());
    assert!(fx.agents.claude_code.peek_pending_plan_fifo("N1").is_some());
}

#[test]
fn browsing_a_plan_does_not_replace_the_plan_under_review() {
    let fx = fixture();
    let review = fx.review("N1", "review.md", "# Review\n");
    let other = fx.dir.path().join("plans").join("other.md");
    std::fs::write(&other, "# Other\n").unwrap();

    let loaded = plan_load_core(&fx.plans, "N1", &other).unwrap();
    let current = plan_get_core(&fx.plans, "N1").unwrap().unwrap();
    let saved = plan_save_core(&fx.plans, "N1", "# Review v2\n").unwrap();

    assert_eq!(loaded.path, other);
    assert_eq!(current.path, review);
    assert_eq!(saved, review.to_string_lossy());
    assert_eq!(std::fs::read_to_string(&review).unwrap(), "# Review v2\n");
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "# Other\n");
}

#[test]
fn save_a_plan() {
    let fx = fixture();
    let path = fx.review("N1", "p.md", "# Plan\n");

    let saved = plan_save_core(&fx.plans, "N1", "# Plan v2\n").unwrap();

    assert_eq!(PathBuf::from(saved), path);
    assert_eq!(std::fs::read_to_string(path).unwrap(), "# Plan v2\n");
}

#[test]
fn plan_diff_compares_the_review_plan_with_its_original() {
    let fx = fixture();
    fx.review("N1", "p.md", "# Plan\n");
    plan_save_core(&fx.plans, "N1", "# Plan v2\n").unwrap();

    let diff = plan_diff_core(&fx.plans, "N1").unwrap().unwrap();

    assert!(
        diff.contains("-# Plan") && diff.contains("+# Plan v2"),
        "{diff}"
    );
}
