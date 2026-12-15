use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::json;

use super::git_files_support::*;
use crate::plan_state::{PlanStateManager, SharedPlanState};

struct Setup {
    gf: Gf,
    plans: SharedPlanState,
    plan_file: PathBuf,
}

fn setup(control: crate::config::AgentControlConfig) -> Setup {
    let mut gf = Gf::new(control);
    gf.workspace("W1");
    gf.session("S1", "W1");
    let plans_dir = gf.root().join("plans");
    std::fs::create_dir_all(&plans_dir).unwrap();
    let plans: SharedPlanState = Arc::new(Mutex::new(PlanStateManager::new(plans_dir.clone())));
    let shared = plans.clone();
    gf.runtime(|ctl| ctl.with_plans(shared));
    let plan_file = plans_dir.join("review.md");
    std::fs::write(&plan_file, "# Review plan\n\nstep 1\n").unwrap();
    {
        let mut mgr = plans.lock().unwrap();
        let runtime = mgr.get_or_create("S1");
        runtime.set_plan(plan_file.clone(), "# Review plan\n\nstep 1\n".to_string());
        runtime.set_review_plan(plan_file.clone(), "# Review plan\n\nstep 1\n".to_string());
    }
    Setup {
        gf,
        plans,
        plan_file,
    }
}

fn register(s: &Setup, name: &str) -> (PathBuf, std::thread::JoinHandle<Vec<u8>>) {
    let fifo = s.gf.dirs.ipc_dir.join(name);
    make_fifo(&fifo);
    s.gf.env
        .ctx
        .agents
        .claude_code
        .register_pending_plan_fifo("S1", fifo.clone());
    let reader = fifo_reader(&fifo);
    (fifo, reader)
}

fn written(reader: std::thread::JoinHandle<Vec<u8>>) -> serde_json::Value {
    serde_json::from_slice(&reader.join().unwrap()).unwrap_or(serde_json::Value::Null)
}

fn pending(s: &Setup) -> bool {
    s.gf.env
        .ctx
        .agents
        .claude_code
        .peek_pending_plan_fifo("S1")
        .is_some()
}

#[tokio::test]
async fn approve_a_pending_review() {
    let s = setup(FREE);
    let (_fifo, reader) = register(&s, "r1.fifo");

    let out = s.gf.run(&caller("S1"), "plan.approve", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(written(reader), json!({"approved": true}));
    assert!(!pending(&s), "the registration is consumed");
    let decided = s.gf.host().emitted("plan:decided");
    assert_eq!(decided.len(), 1, "{decided:?}");
    assert_eq!(decided[0]["approved"], true);
}

#[tokio::test]
async fn approve_asks_because_it_releases_the_human_review() {
    let s = setup(ON);
    let (_fifo, reader) = register(&s, "r1.fifo");
    s.gf.deny();

    let out = s.gf.run(&caller("S1"), "plan.approve", json!({})).await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert!(pending(&s));
    let details = format!("{:?}", s.gf.details(0));
    assert!(details.contains("review.md"), "{details}");
    assert!(details.contains("# Review plan"), "{details}");
    drop(reader);
}

#[tokio::test]
async fn a_second_review_registered_while_the_dialog_is_open() {
    let s = setup(ON);
    let (_first, _first_reader) = register(&s, "r1.fifo");
    s.gf.host().on_frontend_call(|_| {});
    let second = s.gf.dirs.ipc_dir.join("r2.fifo");
    make_fifo(&second);
    let second_reader = fifo_reader(&second);
    let agents = s.gf.env.ctx.agents.claude_code.clone();
    let plans = s.plans.clone();
    let other_plan = s.gf.root().join("plans").join("other.md");
    let second_path = second.clone();
    s.gf.script(crate::ctl::fake_host::ConfirmStep::Do(
        Box::new(move || {
            agents.register_pending_plan_fifo("S1", second_path.clone());
            let mut mgr = plans.lock().unwrap();
            let runtime = mgr.get_or_create("S1");
            runtime.set_review_plan(other_plan.clone(), "# Other\n".to_string());
        }),
        crate::ctl::host::ConfirmOutcome::Allow,
    ));

    let out = s.gf.run(&caller("S1"), "plan.approve", json!({})).await;

    assert_eq!(reason(&out), "plan_changed", "{out}");
    assert_eq!(
        s.gf.env.ctx.agents.claude_code.peek_pending_plan_fifo("S1"),
        Some(second)
    );
    drop(second_reader);
}

#[tokio::test]
async fn no_plan_was_resolved() {
    let s = setup(ON);
    {
        let mut mgr = s.plans.lock().unwrap();
        let runtime = mgr.get_or_create("S1");
        runtime.current_plan = None;
        runtime.review_plan = None;
    }
    let (_fifo, reader) = register(&s, "r1.fifo");

    let approve = s.gf.run(&caller("S1"), "plan.approve", json!({})).await;
    let reject =
        s.gf.run(&caller("S1"), "plan.reject", json!({"feedback": "no"}))
            .await;

    assert_eq!(reason(&approve), "plan_unknown", "{approve}");
    assert_eq!(s.gf.prompts(), 0);
    assert_eq!(reject["ok"], true, "{reject}");
    assert_eq!(written(reader)["approved"], false);
}

#[tokio::test]
async fn agent_feedback_is_labeled() {
    let s = setup(ON);
    let (_fifo, reader) = register(&s, "r1.fifo");

    let out =
        s.gf.run(
            &caller("S1"),
            "plan.reject",
            json!({"feedback": "split step 2"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let message = written(reader)["message"].as_str().unwrap().to_string();
    let label = "agent S1";
    let labeled = format!("Feedback from agent session {label} via nergal ctl:");
    assert!(message.contains(&labeled), "{message}");
    assert!(
        message.find(&labeled).unwrap() < message.find("split step 2").unwrap(),
        "{message}"
    );
}

#[tokio::test]
async fn external_feedback_is_labeled_as_an_external_terminal() {
    let s = setup(ON);
    let (_fifo, reader) = register(&s, "r1.fifo");

    let out =
        s.gf.run(
            &external_caller(),
            "plan.reject",
            json!({"session_id": "S1", "feedback": "split step 2"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let message = written(reader)["message"].as_str().unwrap().to_string();
    assert!(
        message
            .contains("Feedback from external terminal external: zsh (pid 4242) via nergal ctl:"),
        "{message}"
    );
}

#[tokio::test]
async fn reject_without_feedback() {
    let s = setup(ON);
    let (_fifo, _reader) = register(&s, "r1.fifo");

    let out = s.gf.run(&caller("S1"), "plan.reject", json!({})).await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert!(pending(&s));
}

#[tokio::test]
async fn reject_with_feedback() {
    let s = setup(ON);
    let (_fifo, reader) = register(&s, "r1.fifo");

    let out =
        s.gf.run(&caller("S1"), "plan.reject", json!({"feedback": "tighten"}))
            .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(s.gf.prompts(), 0);
    let message = written(reader)["message"].as_str().unwrap().to_string();
    assert!(
        message.starts_with("YOUR PLAN WAS NOT APPROVED."),
        "{message}"
    );
    assert!(message.ends_with("tighten"), "{message}");
}

#[tokio::test]
async fn no_review_pending() {
    let s = setup(ON);

    let approve = s.gf.run(&caller("S1"), "plan.approve", json!({})).await;
    let reject =
        s.gf.run(&caller("S1"), "plan.reject", json!({"feedback": "x"}))
            .await;

    assert_eq!(reason(&approve), "no_pending_review", "{approve}");
    assert_eq!(reason(&reject), "no_pending_review", "{reject}");
    assert_eq!(s.gf.prompts(), 0);
}

#[tokio::test]
async fn save_a_plan() {
    let s = setup(FREE);

    let out =
        s.gf.run(
            &caller("S1"),
            "plan.save",
            json!({"content": "# Review plan v2\n"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        std::fs::read_to_string(&s.plan_file).unwrap(),
        "# Review plan v2\n"
    );
}

#[tokio::test]
async fn save_names_its_target_and_keeps_it() {
    let s = setup(ON);
    s.gf.deny();

    let out =
        s.gf.run(&caller("S1"), "plan.save", json!({"content": "# v2\n"}))
            .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    let details = format!("{:?}", s.gf.details(0));
    assert!(details.contains("review.md"), "{details}");
    assert_eq!(
        std::fs::read_to_string(&s.plan_file).unwrap(),
        "# Review plan\n\nstep 1\n"
    );
}

#[tokio::test]
async fn save_with_both_slots_empty_is_no_plan() {
    let s = setup(FREE);
    {
        let mut mgr = s.plans.lock().unwrap();
        let runtime = mgr.get_or_create("S1");
        runtime.current_plan = None;
        runtime.review_plan = None;
    }

    let out =
        s.gf.run(&caller("S1"), "plan.save", json!({"content": "# v2\n"}))
            .await;

    assert_eq!(reason(&out), "no_plan", "{out}");
}

#[tokio::test]
async fn load_a_plan_from_outside_the_plans_directory() {
    let s = setup(ON);

    let outside =
        s.gf.run(&caller("S1"), "plan.load", json!({"path": "/etc/hostname"}))
            .await;
    let inside =
        s.gf.run(
            &caller("S1"),
            "plan.load",
            json!({"path": s.plan_file.to_string_lossy()}),
        )
        .await;

    assert_eq!(reason(&outside), "path_denied", "{outside}");
    assert_eq!(inside["ok"], true, "{inside}");
    assert!(
        s.gf.domain_events().is_empty(),
        "browsing emits no domain event"
    );
}

#[tokio::test]
async fn plan_get_reports_pending_review_then_not() {
    let s = setup(FREE);
    let (_fifo, reader) = register(&s, "r1.fifo");

    let before = s.gf.run(&caller("S1"), "plan.get", json!({})).await;
    s.gf.run(&caller("S1"), "plan.approve", json!({})).await;
    reader.join().unwrap();
    let after = s.gf.run(&caller("S1"), "plan.get", json!({})).await;

    assert_eq!(before["result"]["pending_review"], true, "{before}");
    assert_eq!(after["result"]["pending_review"], false, "{after}");
}

#[tokio::test]
async fn codex_session_has_no_plan_review() {
    let s = setup(ON);
    s.gf.env.ctx.agents.agent_id_cache.insert(
        "S1".to_string(),
        crate::agents::AgentId::new("codex").unwrap(),
    );

    let approve = s.gf.run(&caller("S1"), "plan.approve", json!({})).await;
    let list = s.gf.run(&caller("S1"), "plan.list", json!({})).await;

    assert_eq!(reason(&approve), "not_applicable", "{approve}");
    assert_eq!(list["result"]["plans"], json!([]), "{list}");
}

#[tokio::test]
async fn a_decision_emits_the_plans_domain() {
    let s = setup(FREE);
    let (_fifo, reader) = register(&s, "r1.fifo");

    s.gf.run(&caller("S1"), "plan.approve", json!({})).await;
    reader.join().unwrap();

    let events = s.gf.domain_events();
    assert!(
        events
            .iter()
            .any(|event| event["domain"] == "plans" && event["session_id"] == "S1"),
        "{events:?}"
    );
}
