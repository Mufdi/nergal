use super::{apply_codex_plan, codex_plan_applies, plan_tasks_from_input};
use crate::db::Database;
use crate::models::{Session, SessionStatus};
use crate::tasks::{Task, TaskStatus};
use serde_json::{Value, json};

const ID_READ_CODE: &str = "d31fd10d";
const ID_RUN_TESTS: &str = "3f6d6baf";

fn plan(steps: &[(&str, &str)]) -> Value {
    let items: Vec<Value> = steps
        .iter()
        .map(|(step, status)| json!({"step": step, "status": status}))
        .collect();
    json!({"plan": items})
}

fn map(session: &str, steps: &[(&str, &str)]) -> Vec<Task> {
    plan_tasks_from_input(session, &plan(steps)).unwrap()
}

fn subjects(tasks: &[Task]) -> Vec<&str> {
    tasks.iter().map(|t| t.subject.as_str()).collect()
}

fn statuses(tasks: &[Task]) -> Vec<TaskStatus> {
    tasks.iter().map(|t| t.status.clone()).collect()
}

fn ids(tasks: &[Task]) -> Vec<String> {
    tasks.iter().map(|t| t.id.clone()).collect()
}

fn db_with_session(session_id: &str, agent: &str) -> Database {
    let db = Database::open_in_memory().unwrap();
    db.create_workspace("ws1", "ws", "/repo").unwrap();
    add_session(&db, session_id, agent);
    db
}

fn add_session(db: &Database, session_id: &str, agent: &str) {
    db.create_session(&Session {
        id: session_id.into(),
        name: session_id.into(),
        workspace_id: "ws1".into(),
        worktree_path: None,
        worktree_branch: None,
        merge_target: None,
        status: SessionStatus::Idle,
        created_at: 0,
        updated_at: 0,
        agent_id: agent.into(),
        agent_internal_session_id: None,
        agent_capabilities: Vec::new(),
        worktree_pending_delete: false,
        pinned_note_paths: Vec::new(),
        launch_options: None,
        env_shells: Vec::new(),
        active_clickup_task_id: None,
        pinned_clickup_task_ids: Vec::new(),
        active_linear_issue_id: None,
        pinned_linear_issue_ids: Vec::new(),
    })
    .unwrap();
}

fn apply(db: &Database, session: &str, steps: &[(&str, &str)]) -> Vec<Task> {
    apply_codex_plan(db, session, map(session, steps))
}

fn visible_subjects(db: &Database, session: &str) -> Vec<String> {
    db.get_visible_tasks(session)
        .unwrap()
        .into_iter()
        .map(|t| t.subject)
        .collect()
}

fn find_id(tasks: &[Task], subject: &str) -> String {
    tasks
        .iter()
        .find(|t| t.subject == subject)
        .unwrap()
        .id
        .clone()
}

fn manual_task(id: &str, subject: &str) -> Task {
    Task {
        id: id.into(),
        subject: subject.into(),
        description: String::new(),
        status: TaskStatus::Pending,
        active_form: None,
        blocked_by: Vec::new(),
    }
}

const THREE: [(&str, &str); 3] = [
    ("Read code", "completed"),
    ("Write test", "in_progress"),
    ("Fix bug", "pending"),
];

#[test]
fn plan_replaces_the_task_list() {
    let tasks = map("S", &THREE);
    assert_eq!(subjects(&tasks), vec!["Read code", "Write test", "Fix bug"]);
    assert_eq!(
        statuses(&tasks),
        vec![
            TaskStatus::Completed,
            TaskStatus::InProgress,
            TaskStatus::Pending
        ]
    );
    assert_eq!(tasks[0].id, format!("codex-plan:S:{ID_READ_CODE}:0"));
    assert_eq!(tasks[0].description, "");
    assert_eq!(tasks[0].active_form, None);
    assert!(tasks[0].blocked_by.is_empty());
}

#[test]
fn a_status_change_keeps_the_task_identity() {
    let first = map("S", &THREE);
    let second = map(
        "S",
        &[
            ("Read code", "completed"),
            ("Write test", "completed"),
            ("Fix bug", "in_progress"),
        ],
    );
    assert_eq!(ids(&first), ids(&second));
    assert_eq!(
        statuses(&second),
        vec![
            TaskStatus::Completed,
            TaskStatus::Completed,
            TaskStatus::InProgress
        ]
    );
}

#[test]
fn a_reworded_step_becomes_a_new_task() {
    let old = map("S", &[("Fix bug", "pending")]);
    let new = map("S", &[("Fix the login bug", "pending")]);
    assert_ne!(old[0].id, new[0].id);
}

#[test]
fn identical_step_text_gets_distinct_ids() {
    let tasks = map("S", &[("Run tests", "pending"), ("Run tests", "pending")]);
    assert_eq!(
        ids(&tasks),
        vec![
            format!("codex-plan:S:{ID_RUN_TESTS}:0"),
            format!("codex-plan:S:{ID_RUN_TESTS}:1"),
        ]
    );
}

#[test]
fn whitespace_around_step_text_does_not_split_identity() {
    let tasks = map("S", &[("Run tests", "pending"), (" Run tests ", "pending")]);
    assert_eq!(
        ids(&tasks),
        vec![
            format!("codex-plan:S:{ID_RUN_TESTS}:0"),
            format!("codex-plan:S:{ID_RUN_TESTS}:1"),
        ]
    );
    assert_eq!(tasks[1].subject, "Run tests");
}

#[test]
fn task_ids_do_not_collide_across_sessions() {
    let a = map("S1", &[("Read code", "pending")]);
    let b = map("S2", &[("Read code", "pending")]);
    assert_ne!(a[0].id, b[0].id);
}

#[test]
fn plan_arguments_given_as_a_json_string() {
    let input = Value::String(plan(&[("Read code", "pending")]).to_string());
    let tasks = plan_tasks_from_input("S", &input).unwrap();
    assert_eq!(subjects(&tasks), vec!["Read code"]);
}

#[test]
fn plan_arguments_nested_in_an_arguments_string() {
    let inner = plan(&[("Read code", "pending")]).to_string();
    let input = json!({"arguments": inner});
    let tasks = plan_tasks_from_input("S", &input).unwrap();
    assert_eq!(subjects(&tasks), vec!["Read code"]);
    assert_eq!(statuses(&tasks), vec![TaskStatus::Pending]);
}

#[test]
fn unusable_plan_input_yields_nothing() {
    assert!(plan_tasks_from_input("S", &json!({"explanation": "x"})).is_none());
    assert!(plan_tasks_from_input("S", &Value::Null).is_none());
    assert!(plan_tasks_from_input("S", &Value::String("not json".into())).is_none());
}

#[test]
fn unknown_status_falls_back_to_pending() {
    let tasks = map("S", &[("Fix bug", "blocked")]);
    assert_eq!(statuses(&tasks), vec![TaskStatus::Pending]);
}

#[test]
fn a_plan_with_no_valid_step_yields_nothing() {
    let input = json!({"plan": [{"status": "pending"}]});
    assert!(plan_tasks_from_input("S", &input).is_none());
}

#[test]
fn an_empty_plan_clears_the_list() {
    let tasks = plan_tasks_from_input("S", &json!({"plan": []})).unwrap();
    assert!(tasks.is_empty());
}

#[test]
fn a_dropped_step_is_removed() {
    let db = db_with_session("S", "codex");
    apply(&db, "S", &THREE);
    let shown = apply(
        &db,
        "S",
        &[("Read code", "completed"), ("Write test", "in_progress")],
    );
    assert_eq!(subjects(&shown), vec!["Read code", "Write test"]);
    assert_eq!(
        visible_subjects(&db, "S"),
        vec!["Read code".to_string(), "Write test".to_string()]
    );
    assert_eq!(db.get_tombstoned_task_ids("S").unwrap().len(), 0);
}

#[test]
fn an_applied_plan_is_returned_in_plan_order_and_persisted() {
    let db = db_with_session("S", "codex");
    let shown = apply(&db, "S", &THREE);
    assert_eq!(subjects(&shown), vec!["Read code", "Write test", "Fix bug"]);
    let mut stored = visible_subjects(&db, "S");
    stored.sort();
    assert_eq!(stored, vec!["Fix bug", "Read code", "Write test"]);
}

#[test]
fn a_step_deleted_by_the_user_stays_hidden() {
    let db = db_with_session("S", "codex");
    let shown = apply(&db, "S", &THREE);
    db.mark_task_deleted("S", &find_id(&shown, "Fix bug"))
        .unwrap();
    let shown = apply(&db, "S", &THREE);
    assert_eq!(subjects(&shown), vec!["Read code", "Write test"]);
    assert!(!visible_subjects(&db, "S").contains(&"Fix bug".to_string()));
}

#[test]
fn a_deleted_step_that_the_plan_drops_can_return() {
    let db = db_with_session("S", "codex");
    let shown = apply(&db, "S", &THREE);
    db.mark_task_deleted("S", &find_id(&shown, "Fix bug"))
        .unwrap();
    apply(
        &db,
        "S",
        &[("Read code", "completed"), ("Write test", "in_progress")],
    );
    let shown = apply(&db, "S", &THREE);
    assert_eq!(subjects(&shown), vec!["Read code", "Write test", "Fix bug"]);
    assert!(visible_subjects(&db, "S").contains(&"Fix bug".to_string()));
}

#[test]
fn other_tasks_of_the_session_are_untouched() {
    let db = db_with_session("S", "codex");
    db.upsert_task("S", &manual_task("1-1700", "Manual live"))
        .unwrap();
    db.upsert_task("S", &manual_task("2-1700", "Manual deleted"))
        .unwrap();
    db.mark_task_deleted("S", "2-1700").unwrap();
    apply(&db, "S", &[("Read code", "pending")]);
    apply(&db, "S", &[("Write test", "pending")]);
    assert!(visible_subjects(&db, "S").contains(&"Manual live".to_string()));
    assert_eq!(
        db.get_tombstoned_task_ids("S").unwrap(),
        vec!["2-1700".to_string()]
    );
}

#[test]
fn an_empty_plan_removes_every_plan_task() {
    let db = db_with_session("S", "codex");
    apply(&db, "S", &THREE);
    let shown = apply_codex_plan(&db, "S", Vec::new());
    assert!(shown.is_empty());
    assert!(visible_subjects(&db, "S").is_empty());
}

#[test]
fn plans_of_two_sessions_stay_separate() {
    let db = db_with_session("S1", "codex");
    add_session(&db, "S2", "codex");
    apply(&db, "S1", &[("Read code", "pending")]);
    apply(&db, "S2", &[("Read code", "pending")]);
    apply(&db, "S1", &[("Write test", "pending")]);
    assert_eq!(visible_subjects(&db, "S1"), vec!["Write test".to_string()]);
    assert_eq!(visible_subjects(&db, "S2"), vec!["Read code".to_string()]);
}

#[test]
fn delete_task_rows_hard_deletes_only_the_given_ids_of_the_session() {
    let db = db_with_session("S", "codex");
    add_session(&db, "S2", "codex");
    db.upsert_task("S", &manual_task("a", "A")).unwrap();
    db.upsert_task("S", &manual_task("b", "B")).unwrap();
    db.upsert_task("S", &manual_task("c", "C")).unwrap();
    db.mark_task_deleted("S", "c").unwrap();
    db.upsert_task("S2", &manual_task("d", "D")).unwrap();
    db.delete_task_rows("S", &["a".to_string(), "c".to_string(), "d".to_string()])
        .unwrap();
    assert_eq!(visible_subjects(&db, "S"), vec!["B".to_string()]);
    assert!(db.get_tombstoned_task_ids("S").unwrap().is_empty());
    assert_eq!(visible_subjects(&db, "S2"), vec!["D".to_string()]);
}

#[test]
fn a_claude_code_session_is_not_affected() {
    assert!(!codex_plan_applies("claude-code", None, "update_plan"));
}

#[test]
fn a_sub_agent_event_is_ignored() {
    assert!(!codex_plan_applies(
        "codex",
        Some("worker-1"),
        "update_plan"
    ));
}

#[test]
fn the_gate_opens_only_for_a_codex_main_thread_update_plan() {
    assert!(codex_plan_applies("codex", None, "update_plan"));
    assert!(!codex_plan_applies("codex", None, "TodoWrite"));
}
