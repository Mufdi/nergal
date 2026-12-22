use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::support::Ig;
use crate::agents::state::TurnOwner;
use crate::config::AgentControlConfig;
use crate::ctl::commands::git_files_support::{FREE, ON, caller, external_caller, reason};
use crate::ctl::fake_host::{read_config, write_config};
use crate::db::CrossSessionMessage;
use crate::mcp::delivery::{EmitHandle, SessionDelivery, SettleCallback};
use crate::mcp::{JsonRpcRequest, dispatch};

#[derive(Default)]
struct EmitLog {
    events: Arc<Mutex<Vec<(String, Value)>>>,
}

impl SessionDelivery for EmitLog {
    fn wake_idle(
        &self,
        _session_id: &str,
        _note: &str,
        _on_settled: SettleCallback,
    ) -> anyhow::Result<()> {
        Err(anyhow::anyhow!("the log never pastes"))
    }

    fn ready_for_wake(&self, _session_id: &str) -> Option<crate::agents::state::OwnerKey> {
        None
    }

    fn emit(&self, event: &str, payload: Value) {
        self.events
            .lock()
            .unwrap()
            .push((event.to_string(), payload));
    }

    fn emit_handle(&self) -> EmitHandle {
        let events = self.events.clone();
        Box::new(move |event, payload| {
            events.lock().unwrap().push((event.to_string(), payload));
        })
    }
}

fn world(control: AgentControlConfig, enabled: bool, max_hops: u32) -> Ig {
    let ig = Ig::new(control);
    let mut cfg = read_config(&ig.gf.env.config_path);
    cfg.cross_session.enabled = enabled;
    cfg.cross_session.max_hops = max_hops;
    write_config(&ig.gf.env.config_path, &cfg);
    ig.gf.workspace("W1");
    for id in ["A", "B", "C", "D"] {
        ig.gf.session(id, "W1");
    }
    ig
}

fn go_live(ig: &Ig, ids: &[&str]) {
    for id in ids {
        let pty = format!("pty-test-{id}");
        ig.gf.env.ctx.agents.mark_live(id, &pty);
        ig.gf
            .env
            .ctx
            .agents
            .record_turn_owner(id, &pty, TurnOwner::Group(4242));
    }
}

fn seed_message(ig: &Ig, id: &str, thread: &str, from: &str, to: &str) {
    ig.gf
        .env
        .ctx
        .with_db(|db| {
            db.insert_cross_session_message(&CrossSessionMessage {
                id: id.into(),
                thread_id: thread.into(),
                from_session: from.into(),
                to_session: to.into(),
                body: "please look".into(),
                depth: 1,
                dedup_key: format!("dedup-{id}"),
                agent_consumed_at: None,
                human_seen_at: None,
                created_at: 1,
            })
        })
        .unwrap();
}

fn thread_ids(ig: &Ig) -> Vec<String> {
    let mut ids: Vec<String> = ig
        .gf
        .env
        .ctx
        .with_db(|db| db.cross_session_all_threads())
        .unwrap()
        .into_iter()
        .map(|t| t.id)
        .collect();
    ids.sort();
    ids
}

async fn send(ig: &Ig, from: &str, to: &str, thread: Option<&str>) -> Value {
    let mut args = json!({"to": to, "text": "hello there"});
    if let Some(thread) = thread {
        args["thread_id"] = json!(thread);
    }
    ig.run(&caller(from), "crosssession.send", args).await
}

#[tokio::test]
async fn read_all_conversations() {
    let ig = world(ON, true, 4);
    ig.seed_thread("T1", "A", "B");
    ig.seed_thread("T2", "C", "D");

    let out = ig
        .run(&caller("A"), "crosssession.conversations", json!({}))
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let listed = out["result"].to_string();
    assert!(
        listed.contains("T1"),
        "the A-B conversation is missing: {out}"
    );
    assert!(
        listed.contains("T2"),
        "the C-D conversation is missing: {out}"
    );
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn mcp_stays_scoped() {
    let ig = world(ON, true, 4);
    ig.seed_thread("T1", "A", "B");
    ig.seed_thread("T2", "C", "D");
    let request = JsonRpcRequest {
        id: Some(json!(1)),
        method: "tools/call".into(),
        params: json!({"name": "list_threads", "arguments": {}}),
    };

    let over_mcp = dispatch(&ig.gf.env.ctx, Some("A"), true, &request).await;
    let over_ctl = ig
        .run(&caller("A"), "crosssession.threads", json!({}))
        .await;

    let scoped = serde_json::to_string(&over_mcp).unwrap();
    assert!(scoped.contains("T1"), "{scoped}");
    assert!(
        !scoped.contains("T2"),
        "MCP listed a thread of other sessions: {scoped}"
    );
    assert!(over_ctl["result"].to_string().contains("T2"), "{over_ctl}");
}

#[tokio::test]
async fn ctl_reads_what_mcp_does_not() {
    let ig = world(ON, true, 4);
    ig.seed_thread("T-BC", "B", "C");
    let request = JsonRpcRequest {
        id: Some(json!(1)),
        method: "tools/call".into(),
        params: json!({"name": "list_threads", "arguments": {}}),
    };

    let over_mcp = dispatch(&ig.gf.env.ctx, Some("A"), true, &request).await;
    let over_ctl = ig
        .run(&caller("A"), "crosssession.threads", json!({}))
        .await;

    let scoped = serde_json::to_string(&over_mcp).unwrap();
    assert!(!scoped.contains("T-BC"), "{scoped}");
    assert!(
        over_ctl["result"].to_string().contains("T-BC"),
        "{over_ctl}"
    );
}

#[tokio::test]
async fn mark_seen_leaves_the_agent_delivery_alone() {
    let ig = world(ON, true, 4);
    ig.seed_thread("T1", "A", "B");
    seed_message(&ig, "m1", "T1", "A", "B");

    let out = ig
        .run(
            &caller("A"),
            "crosssession.mark-seen",
            json!({"thread_id": "T1"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let unread = ig
        .gf
        .env
        .ctx
        .with_db(|db| db.cross_session_human_unread_counts())
        .unwrap();
    assert_eq!(unread.get("B").copied().unwrap_or(0), 0);
    let pending = ig
        .gf
        .env
        .ctx
        .with_db(|db| db.cross_session_undelivered_for("B"))
        .unwrap();
    assert_eq!(pending.len(), 1, "the agent delivery was consumed");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn mark_seen_accepts_the_participants_of_a_conversation() {
    let ig = world(ON, true, 4);
    ig.seed_thread("T1", "A", "B");
    seed_message(&ig, "m1", "T1", "A", "B");

    let out = ig
        .run(
            &caller("A"),
            "crosssession.mark-seen",
            json!({"participants": ["A", "B"]}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let unread = ig
        .gf
        .env
        .ctx
        .with_db(|db| db.cross_session_human_unread_counts())
        .unwrap();
    assert_eq!(unread.get("B").copied().unwrap_or(0), 0);
    assert_eq!(ig.fake.app.events("crossmsg:human-seen").len(), 1);
}

#[tokio::test]
async fn clear_asks() {
    let ig = world(ON, true, 4);
    ig.seed_thread("T1", "A", "B");
    ig.gf.deny();

    let denied = ig
        .run(
            &caller("A"),
            "crosssession.clear",
            json!({"conversations": [["A", "B"]]}),
        )
        .await;

    assert_eq!(ig.gf.prompts(), 1, "{denied}");
    assert_eq!(reason(&denied), "confirmation_denied", "{denied}");
    assert_eq!(thread_ids(&ig), vec!["T1".to_string()]);

    ig.gf.allow();
    let allowed = ig
        .run(
            &caller("A"),
            "crosssession.clear",
            json!({"conversations": [["A", "B"]]}),
        )
        .await;

    assert_eq!(allowed["ok"], true, "{allowed}");
    assert!(thread_ids(&ig).is_empty());
}

#[tokio::test]
async fn clearing_through_ctl_is_announced_to_the_ui() {
    let mut ig = world(FREE, true, 4);
    let log = Arc::new(EmitLog::default());
    ig.gf.env.ctx.delivery = log.clone();
    ig.seed_thread("T1", "A", "B");

    let out = ig
        .run(
            &caller("A"),
            "crosssession.clear",
            json!({"conversations": [["A", "B"]]}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(thread_ids(&ig).is_empty());
    let mut announced: Vec<Value> = log
        .events
        .lock()
        .unwrap()
        .iter()
        .filter(|(event, _)| event == "crossmsg:threads-deleted")
        .map(|(_, payload)| payload.clone())
        .collect();
    announced.extend(ig.fake.app.events("crossmsg:threads-deleted"));
    assert_eq!(announced.len(), 1, "{announced:?}");
    assert_eq!(announced[0]["thread_ids"], json!(["T1"]), "{announced:?}");
}

#[tokio::test]
async fn external_caller_cannot_send() {
    let ig = world(ON, true, 4);
    go_live(&ig, &["B"]);

    let out = ig
        .run(
            &external_caller(),
            "crosssession.send",
            json!({"to": "B", "text": "hi"}),
        )
        .await;

    assert_eq!(reason(&out), "no_session", "{out}");
    assert!(thread_ids(&ig).is_empty());
}

#[tokio::test]
async fn send_respects_the_switch() {
    let ig = world(ON, false, 4);
    go_live(&ig, &["A", "B"]);

    let out = send(&ig, "A", "B", None).await;

    assert_eq!(reason(&out), "cross_session_disabled", "{out}");
    assert!(thread_ids(&ig).is_empty());
}

#[tokio::test]
async fn send_keeps_the_hop_cap() {
    let ig = world(ON, true, 2);
    go_live(&ig, &["A", "B", "C", "D"]);
    let opened = send(&ig, "A", "B", None).await;
    assert_eq!(opened["ok"], true, "{opened}");
    let thread = opened["result"]["thread_id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let widened = send(&ig, "B", "C", Some(&thread)).await;
    assert_eq!(widened["ok"], true, "{widened}");
    let stored_before = ig
        .gf
        .env
        .ctx
        .with_db(|db| db.cross_session_messages_for_thread(&thread))
        .unwrap()
        .len();

    let over = send(&ig, "C", "D", Some(&thread)).await;

    assert_eq!(reason(&over), "hop_limit_reached", "{over}");
    let stored_after = ig
        .gf
        .env
        .ctx
        .with_db(|db| db.cross_session_messages_for_thread(&thread))
        .unwrap()
        .len();
    assert_eq!(stored_after, stored_before, "a refused send was stored");
}

#[tokio::test]
async fn send_maps_every_status() {
    let ig = world(ON, true, 4);
    go_live(&ig, &["A", "B", "C"]);
    let opened = send(&ig, "A", "B", None).await;
    let thread = opened["result"]["thread_id"]
        .as_str()
        .unwrap_or_default()
        .to_string();

    let unknown = send(&ig, "A", "B", Some("no-such-thread")).await;
    let outsider = send(&ig, "C", "A", Some(&thread)).await;
    let repeated = send(&ig, "A", "B", Some(&thread)).await;

    assert_eq!(opened["ok"], true, "{opened}");
    assert_eq!(reason(&unknown), "thread_not_found", "{unknown}");
    assert_eq!(reason(&outsider), "not_a_participant", "{outsider}");
    assert_eq!(repeated["ok"], true, "{repeated}");
    assert_eq!(
        repeated["result"]["status"], "duplicate_suppressed",
        "{repeated}"
    );
}

#[tokio::test]
async fn send_maps_the_remaining_refusals() {
    let ig = world(ON, true, 4);
    go_live(&ig, &["A", "B"]);

    let to_self = send(&ig, "A", "A", None).await;
    let to_idle = send(&ig, "A", "D", None).await;

    assert_eq!(reason(&to_self), "self_send", "{to_self}");
    assert_eq!(reason(&to_idle), "inactive_target", "{to_idle}");
    assert!(thread_ids(&ig).is_empty());
}
