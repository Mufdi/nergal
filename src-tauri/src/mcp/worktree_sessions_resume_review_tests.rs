use super::*;
use crate::agents::ResumeTraits;
use crate::agents::state::TurnOwner;
use crate::db::Database;
use crate::mcp::delivery::{EmitHandle, SessionDelivery, SettleCallback, drain_idle};
use std::sync::{Arc, Mutex};

const U1: &str = "0199a1b2-0000-7000-8000-000000000001";

const CODEX: ResumeTraits = ResumeTraits {
    takes_launch_prompt: false,
    agent_revive_needs_stored_id: true,
};

#[derive(Default)]
struct Capture {
    notes: Mutex<Vec<String>>,
    settle: Mutex<Option<SettleCallback>>,
}

impl SessionDelivery for Capture {
    fn wake_idle(
        &self,
        _session_id: &str,
        note: &str,
        on_settled: SettleCallback,
    ) -> anyhow::Result<()> {
        self.notes.lock().unwrap().push(note.to_string());
        *self.settle.lock().unwrap() = Some(on_settled);
        Ok(())
    }
    fn ready_for_wake(&self, _session_id: &str) -> Option<crate::agents::state::OwnerKey> {
        Some(crate::agents::state::OwnerKey::NoOwner)
    }
    fn emit(&self, _event: &str, _payload: serde_json::Value) {}
    fn emit_handle(&self) -> EmitHandle {
        Box::new(|_, _| {})
    }
}

fn cross() -> crate::config::CrossSessionConfig {
    crate::config::CrossSessionConfig {
        enabled: true,
        max_hops: 4,
        deadline_secs: 1800,
    }
}

fn target() -> crate::models::Session {
    crate::models::Session {
        id: "codex-retry".into(),
        name: "codex-retry".into(),
        workspace_id: "ws1".into(),
        worktree_path: None,
        worktree_branch: None,
        merge_target: None,
        status: crate::models::SessionStatus::Idle,
        created_at: 0,
        updated_at: 0,
        agent_id: "codex".into(),
        agent_internal_session_id: Some(U1.into()),
        agent_capabilities: Vec::new(),
        worktree_pending_delete: false,
        pinned_note_paths: Vec::new(),
        launch_options: None,
        env_shells: Vec::new(),
        active_clickup_task_id: None,
        pinned_clickup_task_ids: Vec::new(),
        active_linear_issue_id: None,
        pinned_linear_issue_ids: Vec::new(),
    }
}

#[test]
fn a_retried_approval_reuses_the_undelivered_relayed_message() {
    let db = Database::open_in_memory().unwrap();
    let t = target();

    let first = resume_delivery(&db, &cross(), CODEX, &t, "R", "revisa el PR", 1000).unwrap();
    let second = resume_delivery(&db, &cross(), CODEX, &t, "R", "  revisa el PR ", 1100).unwrap();

    let (ResumeDelivery::Stored { thread_id: a }, ResumeDelivery::Stored { thread_id: b }) =
        (first, second)
    else {
        panic!("both approvals must report Stored");
    };
    assert_eq!(a, b, "the retry reuses the first thread");
    assert_eq!(
        db.cross_session_undelivered_for("codex-retry")
            .unwrap()
            .len(),
        1
    );
    assert_eq!(db.cross_session_all_threads().unwrap().len(), 1);
}

#[test]
fn a_different_body_or_requester_is_a_new_message() {
    let db = Database::open_in_memory().unwrap();
    let t = target();

    resume_delivery(&db, &cross(), CODEX, &t, "R", "revisa el PR", 1000).unwrap();
    resume_delivery(&db, &cross(), CODEX, &t, "R", "otra cosa", 1000).unwrap();
    resume_delivery(&db, &cross(), CODEX, &t, "Q", "revisa el PR", 1000).unwrap();

    assert_eq!(
        db.cross_session_undelivered_for("codex-retry")
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn a_retried_approval_pastes_exactly_one_wake_note_after_the_first_turn() {
    let capture = Arc::new(Capture::default());
    let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    let agents = AgentRuntimeState::bootstrap().unwrap();
    let t = target();
    for now in [1000, 1100] {
        let guard = db.lock().unwrap();
        resume_delivery(&guard, &cross(), CODEX, &t, "R", "revisa el PR", now).unwrap();
    }
    agents.mark_live("codex-retry", "pty-1");
    agents.record_turn_owner("codex-retry", "pty-1", TurnOwner::Group(4242));

    let pasted = drain_idle(&db, capture.as_ref(), "codex-retry", true);
    if let Some(cb) = capture.settle.lock().unwrap().take() {
        cb(true);
    }
    let again = drain_idle(&db, capture.as_ref(), "codex-retry", true);

    assert_eq!(pasted, 1);
    assert_eq!(again, 0);
    assert_eq!(capture.notes.lock().unwrap().len(), 1);
}
