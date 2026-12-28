use crate::ctl::fake_host::{ConfirmStep, read_config, session_row, write_config};
use crate::ctl::host::ConfirmOutcome;
use crate::ctl::sessions_layout_support::*;
use serde_json::json;

fn world(control: crate::config::AgentControlConfig) -> SlEnv {
    let sl = SlEnv::new(control);
    sl.git_workspace("W1");
    sl.session("A", "W1", "requester");
    sl.session("B", "W1", "approver");
    sl
}

fn allow(sl: &SlEnv) {
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Allow));
}

#[tokio::test]
async fn approve_a_waiting_request() {
    let sl = world(ON);
    sl.pending_request_of(
        "R1",
        "A",
        "W1",
        crate::mcp::worktree_sessions::RequestKind::Create,
        Some("bypass"),
        None,
    );
    allow(&sl);
    sl.host
        .script_approve(Ok(session_row("new-1", "W1", "feature")));

    let out = sl
        .run(
            &session_caller("B"),
            "worktree.approve",
            json!({"request_id": "R1"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["session_id"], "new-1");
    assert_eq!(out["result"]["workspace_id"], "W1");
    assert!(out["result"].get("name").is_some() && out["result"].get("kind").is_some());
    let approved = sl.host.approved.lock().unwrap().clone();
    assert_eq!(approved.len(), 1);
    assert_eq!(approved[0].request_id, "R1");
    assert!(approved[0].had_ticket, "a spawn ticket guards the build");
    assert_eq!(sl.fake().confirm_prompts().len(), 1);
    assert_eq!(sl.rows().last().unwrap().confirmation.as_str(), "confirmed");
    assert_eq!(sl.fake().calls_to("session.activate-new").len(), 1);
}

#[tokio::test]
async fn the_edits_of_the_caller_reach_the_approval_core() {
    let sl = world(FREE);
    sl.pending_request("R1", "A", "W1");

    sl.run(
        &session_caller("B"),
        "worktree.approve",
        json!({"request_id": "R1", "prompt": "edited", "branch": "fix/x", "preset": "plan", "agent": "codex"}),
    )
    .await;

    let edits = sl.host.approved.lock().unwrap()[0].edits.clone();
    assert_eq!(edits.prompt.as_deref(), Some("edited"));
    assert_eq!(edits.branch.as_deref(), Some("fix/x"));
    assert_eq!(edits.preset.as_deref(), Some("plan"));
    assert_eq!(edits.agent.as_deref(), Some("codex"));
}

#[tokio::test]
async fn a_feature_switch_turned_off_while_pending_fails_the_approval() {
    let sl = world(FREE);
    sl.pending_request("R1", "A", "W1");
    sl.host
        .script_approve(Err("feature disabled before approval".into()));

    let out = sl
        .run(
            &session_caller("B"),
            "worktree.approve",
            json!({"request_id": "R1"}),
        )
        .await;

    assert_eq!(reason(&out), "failed", "{out}");
    assert!(
        out["error"]["message"]
            .as_str()
            .unwrap()
            .contains("feature disabled before approval"),
        "{out}"
    );
}

#[tokio::test]
async fn agent_control_off_keeps_the_gate_human() {
    let sl = world(OFF);
    sl.pending_request("R1", "A", "W1");

    let out = sl
        .run(
            &session_caller("B"),
            "worktree.approve",
            json!({"request_id": "R1"}),
        )
        .await;
    let denied = sl
        .run(
            &session_caller("B"),
            "worktree.deny",
            json!({"request_id": "R1"}),
        )
        .await;

    assert_eq!(reason(&out), "agent_control_disabled", "{out}");
    assert_eq!(reason(&denied), "agent_control_disabled", "{denied}");
    assert_eq!(sl.ctx().worktree_gate.list_pending().len(), 1);
    assert!(sl.host.approved.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_requester_cannot_approve_itself() {
    let sl = world(FREE);
    sl.pending_request("R2", "A", "W1");

    let out = sl
        .run(
            &session_caller("A"),
            "worktree.approve",
            json!({"request_id": "R2"}),
        )
        .await;

    assert_eq!(reason(&out), "self_approval", "{out}");
    assert_eq!(sl.ctx().worktree_gate.list_pending().len(), 1);
    assert!(sl.host.approved.lock().unwrap().is_empty());
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn request_already_resolved() {
    let sl = world(FREE);

    let approve = sl
        .run(
            &session_caller("B"),
            "worktree.approve",
            json!({"request_id": "R4"}),
        )
        .await;
    let deny = sl
        .run(
            &session_caller("B"),
            "worktree.deny",
            json!({"request_id": "R4"}),
        )
        .await;

    assert_eq!(reason(&approve), "unknown_request", "{approve}");
    assert_eq!(reason(&deny), "unknown_request", "{deny}");
}

#[tokio::test]
async fn deny_never_asks_and_names_the_caller() {
    let sl = world(ON);
    sl.pending_request("R3", "A", "W1");

    let out = sl
        .run(
            &session_caller("B"),
            "worktree.deny",
            json!({"request_id": "R3"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
    let denied = sl.host.denied();
    assert_eq!(denied.len(), 1);
    assert_eq!(denied[0].0, "R3");
    assert_eq!(denied[0].1, "agent B");
}

#[tokio::test]
async fn listing_returns_every_pending_request_with_its_resources() {
    let sl = world(ON);
    sl.pending_request("R1", "A", "W1");
    sl.pending_request("R2", "B", "W1");

    let out = sl.run(&external(), "worktree.list", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    let rows = out["result"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    for field in [
        "id",
        "kind",
        "requesting_session",
        "workspace_id",
        "branch_name",
        "prompt",
        "agent",
        "permission_preset",
        "startup_command",
        "allow_skip_in_cycle",
        "resources",
    ] {
        assert!(rows[0].get(field).is_some(), "missing {field}: {}", rows[0]);
    }
}

#[tokio::test]
async fn a_confirmed_approval_does_not_hit_the_auto_cap_but_a_free_one_does() {
    let confirmed = world(ON);
    confirmed.pending_request("R1", "A", "W1");
    allow(&confirmed);
    fill_auto_cap(&confirmed, 10);
    let free = world(FREE);
    free.pending_request("R1", "A", "W1");
    fill_auto_cap(&free, 10);

    let confirmed_out = confirmed
        .run(
            &session_caller("B"),
            "worktree.approve",
            json!({"request_id": "R1"}),
        )
        .await;
    let free_out = free
        .run(
            &session_caller("B"),
            "worktree.approve",
            json!({"request_id": "R1"}),
        )
        .await;

    assert_eq!(confirmed_out["ok"], true, "{confirmed_out}");
    assert_eq!(reason(&free_out), "rate_limited", "{free_out}");
}

#[tokio::test]
async fn approving_at_the_worktree_cap_is_refused_before_anything_is_built() {
    let sl = world(FREE);
    let mut cfg = read_config(&sl.env.config_path);
    cfg.agent_spawned_worktrees.soft_worktree_cap = 8;
    write_config(&sl.env.config_path, &cfg);
    sl.pending_request("R1", "A", "W1");
    sl.fake().set_worktree_count(Some(99));

    let out = sl
        .run(
            &session_caller("B"),
            "worktree.approve",
            json!({"request_id": "R1"}),
        )
        .await;

    assert_eq!(reason(&out), "worktree_limit", "{out}");
    assert!(sl.host.approved.lock().unwrap().is_empty());
}

#[tokio::test]
async fn approve_obeys_the_spawn_guard() {
    let sl = world(ON);
    let mut cfg = read_config(&sl.env.config_path);
    cfg.agent_spawned_worktrees.soft_worktree_cap = 8;
    write_config(&sl.env.config_path, &cfg);
    sl.pending_request("R1", "A", "W1");
    allow(&sl);
    sl.fake().set_worktree_count(Some(99));

    let out = sl
        .run(
            &session_caller("B"),
            "worktree.approve",
            json!({"request_id": "R1"}),
        )
        .await;

    assert_eq!(reason(&out), "worktree_limit", "{out}");
    assert!(sl.host.approved.lock().unwrap().is_empty());
}

#[tokio::test]
async fn approval_in_free_mode_registers_the_auto_session() {
    let sl = world(FREE);
    sl.pending_request("R1", "A", "W1");

    let out = sl
        .run(
            &session_caller("B"),
            "worktree.approve",
            json!({"request_id": "R1"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.host.approved.lock().unwrap()[0].had_ticket);
    assert!(sl.rows().last().unwrap().confirmation.as_str() == "free_mode");
}
