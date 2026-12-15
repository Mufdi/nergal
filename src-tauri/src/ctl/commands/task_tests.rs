use serde_json::json;

use super::git_files_support::*;
use crate::tasks::{Task, TaskStatus};

fn task(id: &str, status: TaskStatus) -> Task {
    Task {
        id: id.to_string(),
        subject: format!("task {id}"),
        description: String::new(),
        status,
        active_form: None,
        blocked_by: vec![],
    }
}

fn setup(control: crate::config::AgentControlConfig) -> Gf {
    let gf = Gf::new(control);
    gf.workspace("W1");
    gf.session("S1", "W1");
    gf.env
        .ctx
        .with_db(|db| {
            db.upsert_task("S1", &task("T1", TaskStatus::Completed))?;
            db.upsert_task("S1", &task("T2", TaskStatus::Pending))
        })
        .unwrap();
    gf
}

fn visible(gf: &Gf) -> Vec<String> {
    gf.env
        .ctx
        .with_db(|db| db.get_visible_tasks("S1"))
        .unwrap()
        .into_iter()
        .map(|task| task.id)
        .collect()
}

#[tokio::test]
async fn clear_completed_tasks() {
    let gf = setup(FREE);

    let out = gf
        .run(&caller("S1"), "task.clear-completed", json!({}))
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(visible(&gf), ["T2"]);
    assert!(
        gf.domain_events().iter().any(|e| e["domain"] == "tasks"),
        "{:?}",
        gf.domain_events()
    );
}

#[tokio::test]
async fn delete_one_task_asks() {
    let gf = setup(ON);
    gf.deny();

    let denied = gf
        .run(&caller("S1"), "task.delete", json!({"task_id": "T1"}))
        .await;
    assert_eq!(reason(&denied), "confirmation_denied", "{denied}");
    assert_eq!(visible(&gf), ["T1", "T2"]);

    let gf = setup(ON);
    gf.allow();
    let allowed = gf
        .run(&caller("S1"), "task.delete", json!({"task_id": "T1"}))
        .await;

    assert_eq!(allowed["ok"], true, "{allowed}");
    assert_eq!(visible(&gf), ["T2"]);
}

#[tokio::test]
async fn delete_all_tasks_asks() {
    let gf = setup(ON);
    gf.deny();

    let out = gf.run(&caller("S1"), "task.delete-all", json!({})).await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(visible(&gf).len(), 2);
}

#[tokio::test]
async fn cleared_tasks_do_not_return() {
    let gf = setup(FREE);
    gf.run(&caller("S1"), "task.clear-completed", json!({}))
        .await;

    let tombstoned = gf
        .env
        .ctx
        .with_db(|db| db.get_tombstoned_task_ids("S1"))
        .unwrap();
    gf.env
        .ctx
        .with_db(|db| db.upsert_task("S1", &task("T1", TaskStatus::Completed)))
        .unwrap();

    assert_eq!(tombstoned, ["T1"]);
    assert_eq!(visible(&gf), ["T2"], "a reseed keeps the tombstone");
}

#[tokio::test]
async fn task_list_emits_no_domain_event() {
    let gf = setup(ON);

    let out = gf.run(&caller("S1"), "task.list", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["tasks"].as_array().map(Vec::len), Some(2));
    assert!(gf.domain_events().is_empty());
}
