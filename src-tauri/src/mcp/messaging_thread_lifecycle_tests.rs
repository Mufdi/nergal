use super::*;
use crate::agents::state::TurnOwner;
use crate::db::{CrossSessionMessage, CrossSessionThread, Database};
use crate::mcp::delivery::{EmitHandle, SessionDelivery, SettleCallback};
use std::sync::{Arc, Barrier, Mutex};

const WINDOW: u64 = 3600;
const SEVEN_DAYS: u64 = 604_800;

#[derive(Default, Clone)]
struct Recorder {
    events: Arc<Mutex<Vec<(String, Value)>>>,
    summaries: Arc<Mutex<Vec<(String, u64)>>>,
}

impl Recorder {
    fn named(&self, event: &str) -> Vec<Value> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter(|(name, _)| name == event)
            .map(|(_, payload)| payload.clone())
            .collect()
    }

    fn summary_requests(&self) -> Vec<(String, u64)> {
        self.summaries.lock().unwrap().clone()
    }
}

impl SessionDelivery for Recorder {
    fn wake_idle(&self, _session_id: &str, _note: &str, _on_settled: SettleCallback) -> Result<()> {
        Err(anyhow::anyhow!("recorder never pastes"))
    }

    fn ready_for_wake(&self, _session_id: &str) -> Option<crate::agents::state::OwnerKey> {
        Some(crate::agents::state::OwnerKey::NoOwner)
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

    fn request_thread_summary(&self, thread_id: &str, upto: u64) {
        self.summaries
            .lock()
            .unwrap()
            .push((thread_id.to_string(), upto));
    }
}

struct World {
    ctx: DaemonContext,
    rec: Recorder,
    a: String,
    b: String,
    c: String,
}

fn world(tag: &str) -> World {
    let rec = Recorder::default();
    let ctx = DaemonContext {
        ctl: crate::ctl::CtlRuntime::headless(),
        db: Arc::new(Mutex::new(Database::open_in_memory().unwrap())),
        agents: AgentRuntimeState::bootstrap().unwrap(),
        delivery: Arc::new(rec.clone()),
        worktree_gate: Default::default(),
    };
    let w = World {
        ctx,
        rec,
        a: format!("{tag}-A"),
        b: format!("{tag}-B"),
        c: format!("{tag}-C"),
    };
    for id in [&w.a, &w.b, &w.c] {
        let pty = format!("pty-{id}");
        w.ctx.agents.mark_live(id, &pty);
        w.ctx
            .agents
            .record_turn_owner(id, &pty, TurnOwner::Group(4242));
    }
    w
}

fn cfg() -> crate::config::CrossSessionConfig {
    crate::config::CrossSessionConfig {
        enabled: true,
        max_hops: 4,
        deadline_secs: WINDOW,
    }
}

fn send(w: &World, from: &str, to: &str, body: &str, thread_id: Option<&str>) -> Value {
    send_to_session(&w.ctx, &cfg(), from, to, body, thread_id).unwrap()
}

fn seed_thread(
    w: &World,
    id: &str,
    participants: &[&str],
    status: &str,
    created_at: u64,
    deadline_at: u64,
) {
    let t = CrossSessionThread {
        id: id.to_string(),
        originator_session: participants[0].to_string(),
        participants: participants.iter().map(|p| p.to_string()).collect(),
        status: status.to_string(),
        max_hops: 4,
        msg_count: 0,
        deadline_at: Some(deadline_at),
        created_at,
        summary: None,
        summarized_at: None,
        opened_at: None,
    };
    w.ctx
        .with_db(|db| db.insert_cross_session_thread(&t))
        .unwrap();
}

fn seed_message(
    w: &World,
    thread_id: &str,
    from: &str,
    to: &str,
    body: &str,
    created_at: u64,
    consumed: bool,
) {
    let m = CrossSessionMessage {
        id: format!("{thread_id}-{from}-{created_at}-{body}"),
        thread_id: thread_id.to_string(),
        from_session: from.to_string(),
        to_session: to.to_string(),
        body: body.to_string(),
        depth: 1,
        dedup_key: router::dedup_key(from, to, body),
        agent_consumed_at: consumed.then_some(created_at),
        human_seen_at: None,
        created_at,
    };
    w.ctx
        .with_db(|db| db.insert_cross_session_message(&m))
        .unwrap();
}

fn thread(w: &World, id: &str) -> CrossSessionThread {
    w.ctx
        .with_db(|db| db.get_cross_session_thread(id))
        .unwrap()
        .unwrap()
}

fn all_threads(w: &World) -> Vec<CrossSessionThread> {
    w.ctx.with_db(|db| db.cross_session_all_threads()).unwrap()
}

fn message_count(w: &World, thread_id: &str) -> usize {
    w.ctx
        .with_db(|db| db.cross_session_messages_for_thread(thread_id))
        .unwrap()
        .len()
}

fn assert_between(actual: u64, lo: u64, hi: u64, what: &str) {
    assert!(
        (lo..=hi).contains(&actual),
        "{what}: {actual} not within {lo}..={hi}"
    );
}

#[test]
fn no_message_count_closes_a_thread() {
    let w = world("t-budget");
    let now = now_secs();
    seed_thread(&w, "T", &[&w.a, &w.b], "active", now - 7200, now + 600);
    for i in 0..40 {
        seed_message(&w, "T", &w.a, &w.b, &format!("m{i}"), now - 600 - i, true);
    }

    let before = now_secs();
    let r = send(&w, &w.a, &w.b, "forty-first", None);
    let after = now_secs();

    assert_eq!(r["thread_id"], "T");
    assert_eq!(r["thread_status"], "active");
    assert_eq!(message_count(&w, "T"), 41);
    let t = thread(&w, "T");
    assert_eq!(t.status, "active");
    assert_between(
        t.deadline_at.unwrap(),
        before + WINDOW,
        after + WINDOW,
        "deadline",
    );
}

#[test]
fn each_message_moves_the_deadline() {
    let w = world("t-slide");
    let now = now_secs();
    seed_thread(&w, "T", &[&w.a, &w.b], "active", now - 3000, now + 600);
    seed_message(&w, "T", &w.a, &w.b, "first", now - 3000, true);

    let before = now_secs();
    send(&w, &w.b, &w.a, "still here", None);
    let after = now_secs();

    let new_deadline = thread(&w, "T").deadline_at.unwrap();
    assert_between(new_deadline, before + WINDOW, after + WINDOW, "deadline");
    let swept = sweep_expired_threads(&w.ctx.db, &w.rec, now + 601).unwrap();
    assert_eq!(
        swept, 0,
        "the original deadline no longer closes the thread"
    );
    assert_eq!(thread(&w, "T").status, "active");
}

#[test]
fn the_sweep_closes_only_expired_active_threads_and_notifies() {
    let w = world("t-sweep");
    let now = now_secs();
    seed_thread(&w, "idle", &[&w.a, &w.b], "active", now - 5000, now - 5);
    seed_message(&w, "idle", &w.a, &w.b, "older", now - 200, true);
    seed_message(&w, "idle", &w.b, &w.a, "newest", now - 100, true);
    seed_thread(&w, "fresh", &[&w.a, &w.c], "active", now - 100, now + 500);
    seed_thread(&w, "done", &[&w.b, &w.c], "closed", now - 9000, now - 8000);

    let swept = sweep_expired_threads(&w.ctx.db, &w.rec, now).unwrap();

    assert_eq!(swept, 1);
    assert_eq!(thread(&w, "idle").status, "closed");
    assert_eq!(thread(&w, "fresh").status, "active");
    assert_eq!(
        w.rec.named("crossmsg:thread-closed"),
        vec![json!({ "thread_id": "idle", "reason": "deadline" })]
    );
    assert_eq!(
        w.rec.summary_requests(),
        vec![("idle".to_string(), now - 100)]
    );
}

#[test]
fn the_same_pair_reopens_its_closed_thread() {
    let w = world("t-reopen");
    let now = now_secs();
    seed_thread(&w, "T", &[&w.a, &w.b], "closed", now - 7200, now - 3600);
    seed_message(&w, "T", &w.b, &w.a, "earlier", now - 7000, true);

    let before = now_secs();
    let r = send(&w, &w.a, &w.b, "back again", None);
    let after = now_secs();

    assert_eq!(r["thread_id"], "T");
    assert_eq!(all_threads(&w).len(), 1);
    let t = thread(&w, "T");
    assert_eq!(t.status, "active");
    assert_between(
        t.deadline_at.unwrap(),
        before + WINDOW,
        after + WINDOW,
        "deadline",
    );
    assert_between(t.opened_at.unwrap(), before, after, "opened_at");
    assert_eq!(message_count(&w, "T"), 2);
}

#[test]
fn the_same_body_after_a_reopen_is_delivered() {
    let w = world("t-dedup");
    let now = now_secs();
    seed_thread(&w, "T", &[&w.a, &w.b], "closed", now - 7200, now - 3600);
    seed_message(&w, "T", &w.a, &w.b, "ok", now - 7000, true);

    let r = send(&w, &w.a, &w.b, "ok", None);

    assert_ne!(r["status"], "duplicate_suppressed");
    assert_eq!(r["thread_id"], "T");
    assert_eq!(message_count(&w, "T"), 2);
}

#[test]
fn an_active_pair_thread_is_reused_by_either_side() {
    let w = world("t-reuse");
    let now = now_secs();
    seed_thread(&w, "T", &[&w.a, &w.b], "active", now - 100, now + 3000);
    seed_message(&w, "T", &w.a, &w.b, "hi", now - 100, true);

    let r = send(&w, &w.b, &w.a, "hello back", None);

    assert_eq!(r["thread_id"], "T");
    assert_eq!(all_threads(&w).len(), 1);
    assert_eq!(message_count(&w, "T"), 2);
}

#[test]
fn a_first_message_between_a_pair_creates_a_thread() {
    let w = world("t-first");
    let now = now_secs();
    seed_thread(&w, "other", &[&w.a, &w.b], "active", now - 100, now + 3000);

    let r = send(&w, &w.a, &w.c, "hello", None);

    let id = r["thread_id"].as_str().unwrap();
    assert_ne!(id, "other");
    assert_eq!(thread(&w, id).participants, vec![w.a.clone(), w.c.clone()]);
    assert_eq!(all_threads(&w).len(), 2);
}

#[test]
fn concurrent_first_messages_create_one_thread() {
    let w = world("t-race");
    let gate = Barrier::new(2);

    std::thread::scope(|s| {
        s.spawn(|| {
            gate.wait();
            send(&w, &w.a, &w.b, "from a", None);
        });
        s.spawn(|| {
            gate.wait();
            send(&w, &w.b, &w.a, "from b", None);
        });
    });

    let threads = all_threads(&w);
    assert_eq!(threads.len(), 1, "one thread for the pair");
    assert_eq!(message_count(&w, &threads[0].id), 2);
}

#[test]
fn a_three_party_thread_is_not_reused_by_pair_lookup() {
    let w = world("t-three");
    let now = now_secs();
    seed_thread(
        &w,
        "T3",
        &[&w.a, &w.b, &w.c],
        "active",
        now - 100,
        now + 3000,
    );
    seed_message(&w, "T3", &w.a, &w.b, "group", now - 100, true);

    let r = send(&w, &w.a, &w.b, "just us", None);

    let id = r["thread_id"].as_str().unwrap();
    assert_ne!(id, "T3");
    assert_eq!(thread(&w, id).participants, vec![w.a.clone(), w.b.clone()]);
    assert_eq!(message_count(&w, "T3"), 1);
    assert_eq!(thread(&w, "T3").participants.len(), 3);
}

#[test]
fn the_send_path_closes_an_expired_thread_before_it_reopens_it() {
    let w = world("t-expired");
    let now = now_secs();
    seed_thread(&w, "T", &[&w.a, &w.b], "active", now - 5000, now - 60);
    seed_message(&w, "T", &w.a, &w.b, "last words", now - 4000, true);

    let r = send(&w, &w.a, &w.b, "are you there", None);

    assert_eq!(r["thread_id"], "T");
    assert_eq!(thread(&w, "T").status, "active");
    assert_eq!(message_count(&w, "T"), 2);
    assert_eq!(
        w.rec.named("crossmsg:thread-closed"),
        vec![json!({ "thread_id": "T", "reason": "deadline" })]
    );
    assert_eq!(
        w.rec.summary_requests(),
        vec![("T".to_string(), now - 4000)]
    );
}

fn assert_reply_by_thread_id_reopens(tag: &str, members: &[usize], from: usize, to: usize) {
    let w = world(tag);
    let ids = [w.a.clone(), w.b.clone(), w.c.clone()];
    let members: Vec<&str> = members.iter().map(|i| ids[*i].as_str()).collect();
    let now = now_secs();
    seed_thread(&w, "T", &members, "closed", now - 7200, now - 3600);
    seed_message(&w, "T", &ids[0], &ids[1], "ping", now - 7000, true);

    let r = send(&w, &ids[from], &ids[to], "pong", Some("T"));

    assert_ne!(r["status"], "thread_closed");
    assert_eq!(r["thread_id"], "T");
    assert_eq!(thread(&w, "T").status, "active");
    assert_eq!(message_count(&w, "T"), 2);
}

#[test]
fn a_reply_by_thread_id_to_a_closed_thread_reopens_it() {
    assert_reply_by_thread_id_reopens("t-reply", &[0, 1], 1, 0);
}

#[test]
fn a_three_party_thread_reopens_by_thread_id() {
    assert_reply_by_thread_id_reopens("t-reply3", &[0, 1, 2], 2, 0);
}

#[test]
fn a_pending_relay_keeps_its_thread_open() {
    let w = world("t-pending");
    let now = now_secs();
    let six_days = now + 6 * 24 * 3600;
    seed_thread(&w, "T", &[&w.a, &w.b], "active", now - 100, six_days);
    seed_message(&w, "T", &w.a, &w.b, "relayed context", now - 100, false);

    let r = send(&w, &w.b, &w.a, "normal reply", None);

    assert_eq!(r["thread_id"], "T");
    assert_eq!(thread(&w, "T").deadline_at, Some(six_days));
}

#[test]
fn a_relayed_message_reuses_the_pair_thread_and_keeps_the_seven_day_fallback() {
    let w = world("t-relay");
    let now = now_secs();
    seed_thread(&w, "T", &[&w.a, &w.b], "active", now - 100, now + 600);
    seed_message(&w, "T", &w.b, &w.a, "earlier", now - 100, true);

    let tid = w
        .ctx
        .with_db(|db| store_relayed_message(db, &cfg(), &w.a, &w.b, "revived context", now))
        .unwrap();

    assert_eq!(tid, "T");
    assert_eq!(all_threads(&w).len(), 1);
    assert_eq!(message_count(&w, "T"), 2);
    assert_eq!(thread(&w, "T").deadline_at, Some(now + SEVEN_DAYS));
}

#[test]
fn a_sweep_does_not_close_a_thread_a_send_just_extended() {
    let w = world("t-race-sweep");
    let now = now_secs();
    seed_thread(&w, "T", &[&w.a, &w.b], "active", now - 5000, now - 60);
    seed_message(&w, "T", &w.a, &w.b, "earlier", now - 4000, true);
    let listed = w
        .ctx
        .with_db(|db| db.cross_session_threads_past_deadline(now))
        .unwrap();
    assert_eq!(listed.len(), 1, "the sweeper listed T as expired");

    send(&w, &w.b, &w.a, "extends it", None);
    let sweeper_side = Recorder::default();
    let closed = close_thread(&w.ctx.db, &sweeper_side, "T", now_secs(), "deadline").unwrap();

    assert!(!closed);
    assert_eq!(thread(&w, "T").status, "active");
    assert!(thread(&w, "T").deadline_at.unwrap() > now_secs());
    assert!(sweeper_side.named("crossmsg:thread-closed").is_empty());
    assert!(sweeper_side.summary_requests().is_empty());
}

#[test]
fn list_threads_returns_the_summary_and_null_when_never_closed() {
    let w = world("t-list");
    let now = now_secs();
    seed_thread(
        &w,
        "closed",
        &[&w.a, &w.b],
        "closed",
        now - 9000,
        now - 8000,
    );
    seed_thread(&w, "live", &[&w.a, &w.c], "active", now - 100, now + 3000);
    w.ctx
        .with_db(|db| db.set_cross_session_thread_summary("closed", "agreed on the schema", now))
        .unwrap();

    let out = list_threads(&w.ctx, &w.a).unwrap();

    let by_id = |id: &str| -> Value {
        out["threads"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["thread_id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(
        by_id("closed").get("summary"),
        Some(&json!("agreed on the schema"))
    );
    assert_eq!(by_id("live").get("summary"), Some(&Value::Null));
}
