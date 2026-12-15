use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::git_files_support::*;
use crate::mcp::CallerInfo;
use crate::plan_state::{PlanStateManager, SharedPlanState};

struct Setup {
    gf: Gf,
    plans: SharedPlanState,
    repo: PathBuf,
}

fn setup(control: crate::config::AgentControlConfig) -> Setup {
    let mut gf = Gf::new(control);
    let repo = gf.workspace("W1");
    gf.session("S1", "W1");
    gf.session("S2", "W1");
    let plans_dir = gf.root().join("plans");
    std::fs::create_dir_all(&plans_dir).unwrap();
    let plans: SharedPlanState = Arc::new(Mutex::new(PlanStateManager::new(plans_dir)));
    let shared = plans.clone();
    gf.runtime(|ctl| ctl.with_plans(shared));
    Setup { gf, plans, repo }
}

fn set_review(s: &Setup, session: &str, name: &str, content: &str) -> PathBuf {
    let path = s.gf.root().join("plans").join(name);
    std::fs::write(&path, content).unwrap();
    let mut mgr = s.plans.lock().unwrap();
    let runtime = mgr.get_or_create(session);
    runtime.set_plan(path.clone(), content.to_string());
    runtime.set_review_plan(path.clone(), content.to_string());
    path
}

fn register(s: &Setup, session: &str, name: &str) -> (PathBuf, std::thread::JoinHandle<Vec<u8>>) {
    let fifo = s.gf.dirs.ipc_dir.join(name);
    make_fifo(&fifo);
    s.gf.env
        .ctx
        .agents
        .claude_code
        .register_pending_plan_fifo(session, fifo.clone());
    let reader = fifo_reader(&fifo);
    (fifo, reader)
}

fn written(reader: std::thread::JoinHandle<Vec<u8>>) -> Value {
    serde_json::from_slice(&reader.join().unwrap()).unwrap_or(Value::Null)
}

fn pending(s: &Setup, session: &str) -> bool {
    s.gf.env
        .ctx
        .agents
        .claude_code
        .peek_pending_plan_fifo(session)
        .is_some()
}

fn unattributed() -> CallerInfo {
    CallerInfo {
        session: None,
        label: format!("{}: bash (pid 77)", crate::ctl::caller::UNATTRIBUTED_PREFIX),
        peer_pid: Some(77),
    }
}

#[tokio::test]
async fn reject_with_blank_feedback_is_invalid_and_writes_nothing() {
    let s = setup(ON);
    set_review(&s, "S1", "r.md", "# R\n");
    let (_fifo, _reader) = register(&s, "S1", "r1.fifo");

    let out =
        s.gf.run(&caller("S1"), "plan.reject", json!({"feedback": "  \n "}))
            .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(s.gf.prompts(), 0);
    assert!(pending(&s, "S1"), "the registration stays");
}

#[tokio::test]
async fn reject_names_each_kind_of_caller() {
    let cases: [(CallerInfo, &str); 3] = [
        (
            caller("S2"),
            "Feedback from agent session agent S2 via nergal ctl:",
        ),
        (
            external_caller(),
            "Feedback from external terminal external: zsh (pid 4242) via nergal ctl:",
        ),
        (
            unattributed(),
            "Feedback from an unattributed caller via nergal ctl:",
        ),
    ];
    for (who, expected) in cases {
        let s = setup(ON);
        set_review(&s, "S1", "r.md", "# R\n");
        let (_fifo, reader) = register(&s, "S1", "r1.fifo");

        let out =
            s.gf.run(
                &who,
                "plan.reject",
                json!({"session_id": "S1", "feedback": "split step 2"}),
            )
            .await;

        assert_eq!(out["ok"], true, "{out}");
        let message = written(reader)["message"].as_str().unwrap().to_string();
        assert!(message.contains(expected), "{message}");
        assert!(!message.contains("external terminal") || expected.contains("external"));
    }
}

#[tokio::test]
async fn reject_writes_to_the_fifo_of_the_named_session_only() {
    let s = setup(FREE);
    set_review(&s, "S1", "one.md", "# One\n");
    set_review(&s, "S2", "two.md", "# Two\n");
    let (_f1, reader1) = register(&s, "S1", "r1.fifo");
    let (_f2, _reader2) = register(&s, "S2", "r2.fifo");

    let out =
        s.gf.run(
            &caller("S1"),
            "plan.reject",
            json!({"session_id": "S1", "feedback": "redo"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(written(reader1)["approved"], false);
    assert!(!pending(&s, "S1"));
    assert!(pending(&s, "S2"), "the other review is untouched");
}

#[tokio::test]
async fn load_a_plan_from_the_directory_the_session_resolves() {
    let s = setup(ON);
    let plans = s.repo.join(".claude/plans");
    std::fs::create_dir_all(&plans).unwrap();
    std::fs::write(
        s.repo.join(".claude/settings.json"),
        r#"{"plansDirectory": ".claude/plans"}"#,
    )
    .unwrap();
    let plan = plans.join("x.md");
    std::fs::write(&plan, "# From the repo\n").unwrap();

    let listed = s.gf.run(&caller("S1"), "plan.list", json!({})).await;
    let loaded =
        s.gf.run(
            &caller("S1"),
            "plan.load",
            json!({"path": plan.to_string_lossy()}),
        )
        .await;

    assert!(listed.to_string().contains("x.md"), "{listed}");
    assert_eq!(loaded["ok"], true, "{loaded}");
    assert_eq!(loaded["result"]["content"], "# From the repo\n");
}

#[tokio::test]
async fn save_fails_when_the_plan_changed_after_the_dialog() {
    let s = setup(ON);
    set_review(&s, "S1", "r.md", "# R\n");
    let other = s.gf.root().join("plans").join("other.md");
    let plans = s.plans.clone();
    let swapped = other.clone();
    s.gf.script(crate::ctl::fake_host::ConfirmStep::Do(
        Box::new(move || {
            let mut mgr = plans.lock().unwrap();
            let runtime = mgr.get_or_create("S1");
            runtime.set_review_plan(swapped, "# Other\n".to_string());
        }),
        crate::ctl::host::ConfirmOutcome::Allow,
    ));

    let out =
        s.gf.run(&caller("S1"), "plan.save", json!({"content": "# v2\n"}))
            .await;

    assert_eq!(reason(&out), "target_changed", "{out}");
    let mgr = s.plans.lock().unwrap();
    assert_ne!(
        std::fs::read_to_string(&other).unwrap_or_default(),
        "# v2\n"
    );
    drop(mgr);
}

fn review_event(fifo: &std::path::Path, plan: &str) -> crate::hooks::events::HookEvent {
    serde_json::from_value(json!({
        "hook_event_name": "PlanReview",
        "session_id": "C1",
        "tool_name": "ExitPlanMode",
        "tool_input": {"plan": plan},
        "fifo_path": fifo.to_string_lossy(),
    }))
    .unwrap()
}

#[tokio::test]
async fn ctl_sees_the_plan_the_hook_stored_and_decides_its_review() {
    let s = setup(FREE);
    std::fs::write(
        s.gf.root().join("plans").join("hook.md"),
        "# Stored by the hook\n",
    )
    .unwrap();
    let fifo = s.gf.dirs.ipc_dir.join("hook.fifo");
    make_fifo(&fifo);
    let reader = fifo_reader(&fifo);
    let emit = |_: &str, _: Value| {};
    crate::hooks::server::handle_plan_review(
        &emit,
        &s.gf.env.ctx.db,
        &s.plans,
        &s.gf.env.ctx.agents,
        &review_event(&fifo, "# Stored by the hook\n"),
        Some("S1"),
        Some(&s.gf.dirs.ipc_dir),
    );

    let got = s.gf.run(&caller("S1"), "plan.get", json!({})).await;
    let saved =
        s.gf.run(
            &caller("S1"),
            "plan.save",
            json!({"content": "# Edited by ctl\n"}),
        )
        .await;
    let approved = s.gf.run(&caller("S1"), "plan.approve", json!({})).await;

    assert_eq!(got["result"]["content"], "# Stored by the hook\n", "{got}");
    assert_eq!(got["result"]["pending_review"], true, "{got}");
    assert_eq!(saved["ok"], true, "{saved}");
    assert_eq!(approved["ok"], true, "{approved}");
    assert_eq!(written(reader)["approved"], true);
}

#[test]
fn a_registered_fifo_always_finds_the_review_slot_filled() {
    let s = setup(FREE);
    let agents = s.gf.env.ctx.agents.clone();
    let plans = s.plans.clone();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen_without_slot = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let observer = {
        let (stop, seen) = (stop.clone(), seen_without_slot.clone());
        std::thread::spawn(move || {
            while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                let registered = (0..20).any(|n| {
                    agents
                        .claude_code
                        .peek_pending_plan_fifo(&format!("O{n}"))
                        .is_some()
                });
                if registered {
                    let missing = (0..20).any(|n| {
                        let id = format!("O{n}");
                        agents.claude_code.peek_pending_plan_fifo(&id).is_some()
                            && plans
                                .lock()
                                .map(|mut mgr| mgr.get_or_create(&id).review_plan.is_none())
                                .unwrap_or(false)
                    });
                    if missing {
                        seen.store(true, std::sync::atomic::Ordering::SeqCst);
                    }
                }
            }
        })
    };
    let emit = |_: &str, _: Value| {};
    for n in 0..20 {
        let fifo = s.gf.dirs.ipc_dir.join(format!("o{n}.fifo"));
        make_fifo(&fifo);
        crate::hooks::server::handle_plan_review(
            &emit,
            &s.gf.env.ctx.db,
            &s.plans,
            &s.gf.env.ctx.agents,
            &review_event(&fifo, "# Plan\n"),
            Some(&format!("O{n}")),
            Some(&s.gf.dirs.ipc_dir),
        );
    }
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    observer.join().unwrap();

    assert!(
        !seen_without_slot.load(std::sync::atomic::Ordering::SeqCst),
        "a registration was visible before the review slot was stored"
    );
}
