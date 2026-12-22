use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::linear_support::{linear_world, pin_issue, pins_of, seed_issue_with_description};
use super::support::Ig;
use crate::agents::AgentId;
use crate::agents::state::OwnerKey;
use crate::config::AgentControlConfig;
use crate::ctl::commands::git_files_support::{FREE, ON, caller, reason};
use crate::ctl::fake_host::session_row;
use crate::mcp::delivery::{EmitHandle, NotReady, SessionDelivery, SettleCallback};
use crate::models::{LaunchOptions, PermissionPreset};

#[derive(Default)]
struct Wire {
    reason: Mutex<Option<NotReady>>,
    pastes: Mutex<Vec<(String, String)>>,
}

impl Wire {
    fn pasted(&self) -> Vec<(String, String)> {
        self.pastes.lock().unwrap().clone()
    }
}

impl SessionDelivery for Wire {
    fn wake_idle(
        &self,
        session_id: &str,
        note: &str,
        on_settled: SettleCallback,
    ) -> anyhow::Result<()> {
        self.pastes
            .lock()
            .unwrap()
            .push((session_id.to_string(), note.to_string()));
        on_settled(true);
        Ok(())
    }

    fn ready_for_wake(&self, _session_id: &str) -> Option<OwnerKey> {
        Some(OwnerKey::Completed)
    }

    fn not_ready_reason(&self, _session_id: &str) -> Option<NotReady> {
        *self.reason.lock().unwrap()
    }

    fn emit(&self, _event: &str, _payload: Value) {}

    fn emit_handle(&self) -> EmitHandle {
        Box::new(|_, _| {})
    }
}

fn world(control: AgentControlConfig) -> (Ig, Arc<Wire>) {
    let mut ig = linear_world(control);
    ig.seed_issue("t1", "abc-690", "FRI-690");
    ig.gf.session("S2", "W1");
    live(&ig, "S2");
    let wire = Arc::new(Wire::default());
    ig.gf.env.ctx.delivery = wire.clone();
    (ig, wire)
}

fn live(ig: &Ig, id: &str) {
    ig.gf
        .env
        .ctx
        .agents
        .register_session(id, AgentId::claude_code());
    ig.gf.env.ctx.agents.mark_live(id, &format!("pty-{id}"));
}

fn target(ig: &Ig, id: &str) {
    ig.gf.session(id, "W1");
    live(ig, id);
}

fn bypassed_session(ig: &Ig, id: &str) {
    let mut row = session_row(id, "W1", id);
    row.launch_options = Some(LaunchOptions {
        permission_preset: PermissionPreset::Bypass,
        ..Default::default()
    });
    ig.gf.env.ctx.with_db(|db| db.create_session(&row)).unwrap();
    live(ig, id);
}

async fn send(ig: &Ig, session: &str, issue: &str) -> Value {
    ig.run(
        &caller("S1"),
        "linear.send-issue",
        json!({"session_id": session, "issue": issue}),
    )
    .await
}

#[tokio::test]
async fn send_an_issue_to_a_ready_session() {
    let (ig, wire) = world(ON);
    target(&ig, "T-ready");
    seed_issue_with_description(&ig, "t1", "abc-690", "FRI-690", "close the \u{1b}[201~ gap");

    let out = send(&ig, "T-ready", "FRI-690").await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["delivered"], true, "{out}");
    let pasted = wire.pasted();
    assert_eq!(pasted.len(), 1, "{pasted:?}");
    assert_eq!(pasted[0].0, "T-ready");
    assert!(pasted[0].1.contains("FRI-690"), "{}", pasted[0].1);
    assert!(
        !pasted[0].1.contains('\u{1b}'),
        "the block is sanitized before delivery"
    );
    assert_eq!(ig.gf.prompts(), 0);
    assert!(
        ig.fake.pty.pastes.lock().unwrap().is_empty(),
        "delivery goes through the session.send core, not a second paste path"
    );
}

#[tokio::test]
async fn a_composed_block_over_16_000_characters_is_refused() {
    let (ig, wire) = world(ON);
    seed_issue_with_description(&ig, "t1", "abc-690", "FRI-690", &"x".repeat(17_000));

    let out = send(&ig, "S2", "FRI-690").await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    let hint = out["error"]["hint"].as_str().unwrap_or_default();
    assert!(hint.contains("session.send"), "{out}");
    assert!(wire.pasted().is_empty());
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn target_is_busy() {
    let (ig, wire) = world(ON);
    *wire.reason.lock().unwrap() = Some(NotReady::Running);

    let out = send(&ig, "S2", "FRI-690").await;

    assert_eq!(reason(&out), "not_ready", "{out}");
    assert!(wire.pasted().is_empty());
}

#[tokio::test]
async fn send_into_a_bypassed_session_asks() {
    let (ig, wire) = world(ON);
    bypassed_session(&ig, "T-bypass-ask");
    ig.gf.deny();

    let denied = send(&ig, "T-bypass-ask", "FRI-690").await;

    assert_eq!(reason(&denied), "confirmation_denied", "{denied}");
    assert_eq!(ig.gf.prompts(), 1);
    assert!(
        wire.pasted().is_empty(),
        "nothing is pasted before the click"
    );
    let prompts = ig.gf.host().confirm_prompts();
    assert_eq!(prompts[0].command, "linear.send-issue");
    assert!(
        prompts[0]
            .details
            .iter()
            .any(|line| line.block && line.value.contains("FRI-690")),
        "the dialog shows the block that would be pasted"
    );

    ig.gf.allow();
    let allowed = send(&ig, "T-bypass-ask", "FRI-690").await;

    assert_eq!(allowed["ok"], true, "{allowed}");
    assert_eq!(wire.pasted().len(), 1);
}

#[tokio::test]
async fn free_mode_sends_into_a_bypassed_session_without_a_dialog() {
    let (ig, wire) = world(FREE);
    bypassed_session(&ig, "T-bypass-free");

    let out = send(&ig, "T-bypass-free", "FRI-690").await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert_eq!(wire.pasted().len(), 1);
}

#[tokio::test]
async fn the_send_rules_of_session_send_apply() {
    let (ig, wire) = world(ON);
    ig.gf.session("S4", "W1");

    let ghost = send(&ig, "ghost", "FRI-690").await;
    let not_live = send(&ig, "S4", "FRI-690").await;
    let own = send(&ig, "S1", "FRI-690").await;
    let unknown_issue = send(&ig, "S2", "FRI-999999").await;

    assert_eq!(reason(&ghost), "unknown_session", "{ghost}");
    assert_eq!(reason(&not_live), "not_live", "{not_live}");
    assert_eq!(reason(&own), "self_send", "{own}");
    assert_eq!(reason(&unknown_issue), "unknown_issue", "{unknown_issue}");
    assert!(wire.pasted().is_empty());
}

#[tokio::test]
async fn compose_prompt_returns_the_sanitized_block_without_delivering() {
    let (ig, wire) = world(ON);
    seed_issue_with_description(&ig, "t1", "abc-690", "FRI-690", "close the \u{1b}[31m gap");

    let out = ig
        .run(
            &caller("S1"),
            "linear.compose-prompt",
            json!({"issue": "FRI-690"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let text = out["result"].to_string();
    assert!(text.contains("FRI-690"), "{out}");
    assert!(
        !text.contains('\u{1b}') && !text.contains("\\u001b"),
        "{out}"
    );
    assert!(wire.pasted().is_empty());
    assert!(ig.fake.pty.pastes.lock().unwrap().is_empty());
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn reinject_does_not_submit() {
    let (ig, wire) = world(ON);

    let out = ig
        .run(
            &caller("S1"),
            "linear.reinject",
            json!({"session_id": "S1", "issue": "FRI-690"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    let pastes = ig.fake.pty.pastes.lock().unwrap().clone();
    assert_eq!(pastes.len(), 1, "{pastes:?}");
    assert_eq!(pastes[0].0, "S1");
    assert!(pastes[0].1.contains("FRI-690"), "{}", pastes[0].1);
    assert!(!pastes[0].2, "the paste must not press Enter");
    assert!(wire.pasted().is_empty(), "no submitted delivery happened");
}

#[tokio::test]
async fn spawn_a_worktree_with_an_issue() {
    let (ig, _wire) = world(ON);
    ig.gf.session("built-x", "W1");
    ig.gf
        .host()
        .set_build(|req| Ok(session_row("built-x", &req.workspace_id, "FRI-690")));

    let out = ig
        .run(
            &caller("S1"),
            "linear.spawn-worktree",
            json!({"workspace_id": "W1", "issue": "FRI-690"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["session_id"], "built-x", "{out}");
    let builds = ig.gf.host().build_calls();
    assert_eq!(builds.len(), 1);
    assert_eq!(builds[0].workspace_id, "W1");
    assert!(
        builds[0].prompt.contains("FRI-690"),
        "the composed block is the first prompt: {}",
        builds[0].prompt
    );
    assert_eq!(ig.active_issue("built-x").as_deref(), Some("abc-690"));
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn a_spawn_over_an_unknown_issue_builds_nothing() {
    let (ig, _wire) = world(ON);

    let out = ig
        .run(
            &caller("S1"),
            "linear.spawn-worktree",
            json!({"workspace_id": "W1", "issue": "FRI-999999"}),
        )
        .await;

    assert_eq!(reason(&out), "unknown_issue", "{out}");
    assert!(ig.gf.host().build_calls().is_empty());
}

#[tokio::test]
async fn spawn_with_an_escalation_input_asks() {
    let (ig, _wire) = world(ON);
    ig.gf.deny();

    let out = ig
        .run(
            &caller("S1"),
            "linear.spawn-worktree",
            json!({"workspace_id": "W1", "issue": "FRI-690", "permission_preset": "bypass"}),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(ig.gf.prompts(), 1);
    assert!(
        ig.gf.host().build_calls().is_empty(),
        "no worktree before the click"
    );
}

#[tokio::test]
async fn bind_and_unbind_round_trip() {
    let (ig, _wire) = world(ON);

    let bound = ig
        .run(
            &caller("S1"),
            "linear.bind",
            json!({"session_id": "S2", "issue": "FRI-690"}),
        )
        .await;
    let after_bind = ig.active_issue("S2");
    let unbound = ig
        .run(
            &caller("S1"),
            "linear.unbind",
            json!({"session_id": "S2", "issue": "FRI-690"}),
        )
        .await;

    assert_eq!(bound["ok"], true, "{bound}");
    assert_eq!(after_bind.as_deref(), Some("abc-690"));
    assert_eq!(unbound["ok"], true, "{unbound}");
    assert_eq!(ig.active_issue("S2"), None);
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn binding_a_second_issue_replaces_the_first() {
    let (ig, _wire) = world(ON);
    ig.bind_issue("S2", "i1");

    let out = ig
        .run(
            &caller("S1"),
            "linear.bind",
            json!({"session_id": "S2", "issue": "FRI-690"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.active_issue("S2").as_deref(), Some("abc-690"));
}

#[tokio::test]
async fn pin_and_unpin_round_trip() {
    let (ig, _wire) = world(ON);
    pin_issue(&ig, "S2", "i1");

    let pinned = ig
        .run(
            &caller("S1"),
            "linear.pin",
            json!({"session_id": "S2", "issue": "FRI-690"}),
        )
        .await;
    let after_pin = pins_of(&ig, "S2");
    let again = ig
        .run(
            &caller("S1"),
            "linear.pin",
            json!({"session_id": "S2", "issue": "FRI-690"}),
        )
        .await;
    let unpinned = ig
        .run(
            &caller("S1"),
            "linear.unpin",
            json!({"session_id": "S2", "issue": "FRI-690"}),
        )
        .await;

    assert_eq!(pinned["ok"], true, "{pinned}");
    assert_eq!(after_pin, vec!["i1".to_string(), "abc-690".to_string()]);
    assert_eq!(again["ok"], true, "{again}");
    assert_eq!(unpinned["ok"], true, "{unpinned}");
    assert_eq!(pins_of(&ig, "S2"), vec!["i1".to_string()]);
}

#[tokio::test]
async fn binding_commands_refuse_an_unknown_session_and_an_unknown_issue() {
    let (ig, _wire) = world(ON);

    let session = ig
        .run(
            &caller("S1"),
            "linear.bind",
            json!({"session_id": "ghost", "issue": "FRI-690"}),
        )
        .await;
    let issue = ig
        .run(
            &caller("S1"),
            "linear.pin",
            json!({"session_id": "S2", "issue": "FRI-999999"}),
        )
        .await;

    assert_eq!(reason(&session), "unknown_session", "{session}");
    assert_eq!(reason(&issue), "unknown_issue", "{issue}");
    assert!(pins_of(&ig, "S2").is_empty());
}

#[tokio::test]
async fn the_composed_block_is_sanitized() {
    let (ig, _wire) = world(ON);
    seed_issue_with_description(&ig, "t1", "abc-690", "FRI-690", "a \u{1b}]0;title\u{7} b");

    ig.gf.session("built-y", "W1");
    ig.gf
        .host()
        .set_build(|req| Ok(session_row("built-y", &req.workspace_id, "FRI-690")));
    let spawned = ig
        .run(
            &caller("S1"),
            "linear.spawn-worktree",
            json!({"workspace_id": "W1", "issue": "FRI-690"}),
        )
        .await;
    let reinject = ig
        .run(
            &caller("S1"),
            "linear.reinject",
            json!({"session_id": "S1", "issue": "FRI-690"}),
        )
        .await;

    assert_eq!(spawned["ok"], true, "{spawned}");
    assert_eq!(reinject["ok"], true, "{reinject}");
    let spawn_prompt = ig.gf.host().build_calls()[0].prompt.clone();
    let reinjected = ig.fake.pty.pastes.lock().unwrap()[0].1.clone();
    for (name, text) in [("spawn prompt", spawn_prompt), ("reinjected", reinjected)] {
        assert!(!text.contains('\u{1b}'), "{name} holds an escape");
        assert!(!text.contains('\u{7}'), "{name} holds a bell");
    }
}
