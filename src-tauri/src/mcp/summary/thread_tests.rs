// Target API (group 3, task 3.1), implemented in thread.rs / mod.rs:
// - Summarizer trait: summarize(instruction, label, content); summarize_transcript keeps today's values.
// - summarize_text(backend, cfg, agent_cmd, instruction, label, text) -> Result<Summary>;
//   Off is rejected with an error containing "disabled".
// - run_thread_summary(db, env, thread_id, upto) -> ThreadSummaryOutcome, the testable core.
//   Stored: summarizer succeeded and the result was written; Failed: summarizer errored, nothing
//   written; Skipped: a gate (feature off, any participant's backend Off or unresolvable) held.
// - The text handed to env.summarize is the "<name or first 8 chars of id>: <body>" lines joined
//   by "\n" for messages with summarized_at < created_at <= upto; with a previous summary it also
//   contains that summary. THREAD_INSTRUCTION asks for one sentence of at most 140 characters.
// - Success stores (summary, upto) and emits crossmsg:thread-summarized {thread_id} through env.
// - spawn_thread_summary(db, env, thread_id, upto) returns at once and is single-flight per thread.

use super::*;
use crate::config::SummaryConfig;
use crate::db::{CrossSessionMessage, CrossSessionThread, Database};
use crate::mcp::summary::summarize_text;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::Notify;

type Calls = Vec<(String, String)>;

struct FakeEnv {
    enabled: bool,
    backends: HashMap<String, Option<SummaryBackend>>,
    names: HashMap<String, String>,
    reply: Mutex<Result<String, String>>,
    calls: Mutex<Calls>,
    events: Mutex<Vec<(String, Value)>>,
    gate: Option<Arc<Notify>>,
}

impl FakeEnv {
    fn new(participants: &[&str]) -> Self {
        FakeEnv {
            enabled: true,
            backends: participants
                .iter()
                .map(|p| (p.to_string(), Some(SummaryBackend::AgentCli)))
                .collect(),
            names: HashMap::new(),
            reply: Mutex::new(Ok("the summary".to_string())),
            calls: Mutex::new(Vec::new()),
            events: Mutex::new(Vec::new()),
            gate: None,
        }
    }

    fn named(mut self, id: &str, name: &str) -> Self {
        self.names.insert(id.to_string(), name.to_string());
        self
    }

    fn backend(mut self, id: &str, b: Option<SummaryBackend>) -> Self {
        self.backends.insert(id.to_string(), b);
        self
    }

    fn failing(self) -> Self {
        *self.reply.lock().unwrap() = Err("model down".to_string());
        self
    }

    fn calls(&self) -> Calls {
        self.calls.lock().unwrap().clone()
    }

    fn events(&self) -> Vec<(String, Value)> {
        self.events.lock().unwrap().clone()
    }
}

#[async_trait]
impl ThreadSummaryEnv for FakeEnv {
    fn feature_enabled(&self) -> bool {
        self.enabled
    }

    fn summary_backend(&self, session_id: &str) -> Option<SummaryBackend> {
        self.backends.get(session_id).copied().flatten()
    }

    fn session_name(&self, session_id: &str) -> Option<String> {
        self.names.get(session_id).cloned()
    }

    async fn summarize(&self, instruction: &str, text: &str) -> Result<String> {
        self.calls
            .lock()
            .unwrap()
            .push((instruction.to_string(), text.to_string()));
        if let Some(gate) = &self.gate {
            gate.notified().await;
        }
        self.reply
            .lock()
            .unwrap()
            .clone()
            .map_err(|e| anyhow::anyhow!(e))
    }

    fn emit(&self, event: &str, payload: Value) {
        self.events
            .lock()
            .unwrap()
            .push((event.to_string(), payload));
    }
}

const A: &str = "sess-alpha-01";
const B: &str = "sess-bravo-02";

fn db_with_thread(id: &str, summary: Option<(&str, u64)>) -> SharedDb {
    let db = Database::open_in_memory().unwrap();
    let t = CrossSessionThread {
        id: id.to_string(),
        originator_session: A.to_string(),
        participants: vec![A.to_string(), B.to_string()],
        status: "closed".to_string(),
        max_hops: 4,
        msg_count: 0,
        deadline_at: Some(10_000),
        created_at: 100,
        summary: None,
        summarized_at: None,
        opened_at: None,
    };
    db.insert_cross_session_thread(&t).unwrap();
    if let Some((s, at)) = summary {
        db.set_cross_session_thread_summary(id, s, at).unwrap();
    }
    Arc::new(Mutex::new(db))
}

fn add_msg(db: &SharedDb, thread: &str, from: &str, body: &str, at: u64) {
    let to = if from == A { B } else { A };
    let m = CrossSessionMessage {
        id: format!("{thread}-{at}"),
        thread_id: thread.to_string(),
        from_session: from.to_string(),
        to_session: to.to_string(),
        body: body.to_string(),
        depth: 0,
        dedup_key: format!("{thread}-{at}-key"),
        agent_consumed_at: None,
        human_seen_at: None,
        created_at: at,
    };
    db.lock().unwrap().insert_cross_session_message(&m).unwrap();
}

fn stored(db: &SharedDb, thread: &str) -> (Option<String>, Option<u64>) {
    let t = db
        .lock()
        .unwrap()
        .get_cross_session_thread(thread)
        .unwrap()
        .unwrap();
    (t.summary, t.summarized_at)
}

async fn eventually<F: Fn() -> bool>(cond: F) -> bool {
    for _ in 0..200 {
        if cond() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    false
}

#[tokio::test]
async fn first_close_summarizes_every_message_with_no_previous_summary() {
    let db = db_with_thread("t-first", None);
    add_msg(&db, "t-first", A, "can you review the diff", 200);
    add_msg(&db, "t-first", B, "looks fine", 300);
    let env = FakeEnv::new(&[A, B]).named(A, "Alpha");

    let outcome = run_thread_summary(&db, &env, "t-first", 300).await;

    assert_eq!(outcome, ThreadSummaryOutcome::Stored);
    let calls = env.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].0.contains("140"));
    // Bravo has no name: its short id (first 8 chars) stands in.
    assert_eq!(
        calls[0].1,
        "Alpha: can you review the diff\nsess-bra: looks fine"
    );
    assert_eq!(
        stored(&db, "t-first"),
        (Some("the summary".to_string()), Some(300))
    );
    let events = env.events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].0, "crossmsg:thread-summarized");
    assert_eq!(events[0].1["thread_id"], "t-first");
}

#[tokio::test]
async fn a_reopened_thread_summarizes_only_messages_after_summarized_at() {
    let db = db_with_thread("t-reopen", Some(("S1 earlier agreement", 1000)));
    add_msg(&db, "t-reopen", A, "old question", 900);
    add_msg(&db, "t-reopen", A, "new one", 1100);
    add_msg(&db, "t-reopen", B, "new two", 1200);
    add_msg(&db, "t-reopen", A, "new three", 1300);
    let env = FakeEnv::new(&[A, B]).named(A, "Alpha").named(B, "Bravo");

    let outcome = run_thread_summary(&db, &env, "t-reopen", 1300).await;

    assert_eq!(outcome, ThreadSummaryOutcome::Stored);
    assert_eq!(env.calls().len(), 1);
    let text = env.calls()[0].1.clone();
    assert!(text.contains("S1 earlier agreement"));
    assert!(text.contains("Alpha: new one\nBravo: new two\nAlpha: new three"));
    assert!(!text.contains("old question"));
    assert_eq!(stored(&db, "t-reopen").1, Some(1300));
}

#[tokio::test]
async fn a_message_recorded_after_the_close_bound_waits_for_the_next_summary() {
    let db = db_with_thread("t-late", None);
    add_msg(&db, "t-late", A, "before close", 2000);
    add_msg(&db, "t-late", B, "reopening message", 2001);
    let env = FakeEnv::new(&[A, B]);

    run_thread_summary(&db, &env, "t-late", 2000).await;

    assert_eq!(env.calls().len(), 1);
    let text = env.calls()[0].1.clone();
    assert!(text.contains("before close"));
    assert!(!text.contains("reopening message"));
    assert_eq!(stored(&db, "t-late").1, Some(2000));
}

#[tokio::test]
async fn a_failed_summary_stores_nothing_and_keeps_the_previous_one() {
    let db = db_with_thread("t-fail", Some(("S1", 1000)));
    add_msg(&db, "t-fail", A, "after s1", 1500);
    let env = FakeEnv::new(&[A, B]).failing();

    let outcome = run_thread_summary(&db, &env, "t-fail", 1500).await;

    assert_eq!(outcome, ThreadSummaryOutcome::Failed);
    assert_eq!(stored(&db, "t-fail"), (Some("S1".to_string()), Some(1000)));
    assert!(env.events().is_empty());
}

#[tokio::test]
async fn the_summary_waits_for_the_next_close_after_a_failure_then_covers_the_gap() {
    let db = db_with_thread("t-retry", Some(("S1", 1000)));
    add_msg(&db, "t-retry", A, "missed by the failure", 1500);
    let failing = FakeEnv::new(&[A, B]).failing();
    run_thread_summary(&db, &failing, "t-retry", 1500).await;
    add_msg(&db, "t-retry", B, "after retry", 1600);
    let env = FakeEnv::new(&[A, B]);

    let outcome = run_thread_summary(&db, &env, "t-retry", 1600).await;

    assert_eq!(outcome, ThreadSummaryOutcome::Stored);
    assert_eq!(env.calls().len(), 1);
    let text = env.calls()[0].1.clone();
    assert!(text.contains("missed by the failure"));
    assert!(text.contains("after retry"));
    assert_eq!(stored(&db, "t-retry").1, Some(1600));
}

#[tokio::test]
async fn no_summary_runs_when_the_opt_in_is_off_or_unresolvable_for_any_participant() {
    let cases = [
        ("backend-off", Some(SummaryBackend::Off)),
        ("project-unresolvable", None),
    ];
    for (case, bravo) in cases {
        let id = format!("t-optin-{case}");
        let db = db_with_thread(&id, None);
        add_msg(&db, &id, A, "private body", 200);
        let env = FakeEnv::new(&[A, B]).backend(B, bravo);

        let outcome = run_thread_summary(&db, &env, &id, 200).await;

        assert_eq!(outcome, ThreadSummaryOutcome::Skipped, "{case}");
        assert!(env.calls().is_empty(), "{case}");
        assert_eq!(stored(&db, &id), (None, None), "{case}");
    }
}

#[tokio::test]
async fn no_summary_runs_while_cross_session_messaging_is_disabled() {
    let db = db_with_thread("t-feature-off", None);
    add_msg(&db, "t-feature-off", A, "hello", 200);
    let mut env = FakeEnv::new(&[A, B]);
    env.enabled = false;

    let outcome = run_thread_summary(&db, &env, "t-feature-off", 200).await;

    assert_eq!(outcome, ThreadSummaryOutcome::Skipped);
    assert!(env.calls().is_empty());
    assert_eq!(stored(&db, "t-feature-off"), (None, None));
}

#[tokio::test]
async fn the_spawn_returns_before_the_summarizer_finishes_and_runs_once_per_thread() {
    let db = db_with_thread("t-spawn", None);
    add_msg(&db, "t-spawn", A, "hello", 200);
    let gate = Arc::new(Notify::new());
    let mut env = FakeEnv::new(&[A, B]);
    env.gate = Some(gate.clone());
    let env = Arc::new(env);

    spawn_thread_summary(db.clone(), env.clone(), "t-spawn", 200);
    spawn_thread_summary(db.clone(), env.clone(), "t-spawn", 200);

    assert_eq!(stored(&db, "t-spawn"), (None, None));
    assert!(eventually(|| !env.calls().is_empty()).await);
    gate.notify_one();
    assert!(eventually(|| stored(&db, "t-spawn").1 == Some(200)).await);
    assert_eq!(env.calls().len(), 1);
}

#[tokio::test]
async fn summarize_text_rejects_the_off_backend() {
    let err = summarize_text(
        SummaryBackend::Off,
        &SummaryConfig::default(),
        None,
        "instruction",
        "LABEL",
        "text",
    )
    .await
    .unwrap_err();

    assert!(err.to_string().contains("disabled"));
}
