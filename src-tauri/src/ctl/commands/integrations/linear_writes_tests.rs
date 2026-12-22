use serde_json::{Value, json};

use super::linear_support::{closed_out, linear_world, seed_cycle, seed_viewer};
use super::support::Ig;
use crate::ctl::commands::git_files_support::{FREE, ON, caller, reason};
use crate::linear::writeback::WriteField;

async fn run(ig: &Ig, command: &str, args: Value) -> Value {
    ig.run(&caller("S1"), command, args).await
}

fn assignee_of(ig: &Ig, issue_id: &str) -> Option<String> {
    ig.gf
        .env
        .ctx
        .with_db(|db| {
            Ok(db
                .conn()
                .query_row(
                    "SELECT assignee_id FROM linear_issues WHERE id = ?1",
                    [issue_id],
                    |row| row.get::<_, Option<String>>(0),
                )
                .unwrap())
        })
        .unwrap()
}

#[tokio::test]
async fn set_the_state_by_name() {
    let ig = linear_world(ON);

    let out = run(
        &ig,
        "linear.set-state",
        json!({"issue": "FRI-1", "state": "In Progress"}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert_eq!(
        ig.fake.linear.updated(),
        vec![("i1".to_string(), json!({"stateId": "s2"}))]
    );
}

#[tokio::test]
async fn a_state_matches_whatever_its_case_and_an_id_matches_too() {
    let ig = linear_world(ON);

    let by_case = run(
        &ig,
        "linear.set-state",
        json!({"issue": "fri-1", "state": "in progress"}),
    )
    .await;
    let by_id = run(
        &ig,
        "linear.set-state",
        json!({"issue": "i2", "state": "s1"}),
    )
    .await;

    assert_eq!(by_case["ok"], true, "{by_case}");
    assert_eq!(by_id["ok"], true, "{by_id}");
    assert_eq!(
        ig.fake.linear.updated(),
        vec![
            ("i1".to_string(), json!({"stateId": "s2"})),
            ("i2".to_string(), json!({"stateId": "s1"})),
        ]
    );
}

#[tokio::test]
async fn unknown_state() {
    let ig = linear_world(ON);

    let out = run(
        &ig,
        "linear.set-state",
        json!({"issue": "FRI-1", "state": "Nope"}),
    )
    .await;

    assert_eq!(reason(&out), "unknown_state", "{out}");
    let hint = out["error"]["hint"].as_str().unwrap_or_default();
    assert!(
        hint.contains("Done") && hint.contains("In Progress"),
        "the hint lists the team's states: {out}"
    );
    assert!(ig.fake.linear.updated().is_empty());
    assert!(ig.fake.linear.order().is_empty(), "no API call started");
}

#[tokio::test]
async fn a_write_on_an_unknown_issue_starts_nothing() {
    let ig = linear_world(ON);

    let out = run(
        &ig,
        "linear.set-state",
        json!({"issue": "FRI-999999", "state": "Done"}),
    )
    .await;

    assert_eq!(reason(&out), "unknown_issue", "{out}");
    assert!(ig.fake.linear.order().is_empty());
}

#[tokio::test]
async fn assign_to_me_without_a_viewer() {
    let ig = linear_world(ON);

    let out = run(
        &ig,
        "linear.set-assignee",
        json!({"issue": "FRI-1", "assignee": "me"}),
    )
    .await;

    assert_eq!(reason(&out), "viewer_unknown", "{out}");
    assert!(ig.fake.linear.updated().is_empty(), "never an unassign");
    assert_eq!(assignee_of(&ig, "i1"), None);
}

#[tokio::test]
async fn assign_to_me_uses_the_viewer_of_the_mirror() {
    let ig = linear_world(ON);
    seed_viewer(&ig, "u1");

    let out = run(
        &ig,
        "linear.set-assignee",
        json!({"issue": "FRI-1", "assignee": "me"}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        ig.fake.linear.updated(),
        vec![("i1".to_string(), json!({"assigneeId": "u1"}))]
    );
}

#[tokio::test]
async fn an_assignee_id_is_sent_as_given_and_null_unassigns() {
    let ig = linear_world(ON);

    let assigned = run(
        &ig,
        "linear.set-assignee",
        json!({"issue": "FRI-1", "assignee": "u9"}),
    )
    .await;
    let cleared = run(
        &ig,
        "linear.set-assignee",
        json!({"issue": "FRI-1", "assignee": null}),
    )
    .await;

    assert_eq!(assigned["ok"], true, "{assigned}");
    assert_eq!(cleared["ok"], true, "{cleared}");
    assert_eq!(
        ig.fake.linear.updated(),
        vec![
            ("i1".to_string(), json!({"assigneeId": "u9"})),
            ("i1".to_string(), json!({"assigneeId": null})),
        ]
    );
}

#[tokio::test]
async fn failed_write_clears_the_provisional_record() {
    let ig = linear_world(ON);
    ig.fake.linear.fail_with("HTTP 400 rejected");

    let out = run(
        &ig,
        "linear.set-state",
        json!({"issue": "FRI-1", "state": "Done"}),
    )
    .await;

    assert_eq!(reason(&out), "failed", "{out}");
    assert!(
        ig.fake.linear.registry().entries_for("i1").is_empty(),
        "the registry entry of the failed write stays behind"
    );
}

#[tokio::test]
async fn the_provisional_record_exists_before_the_api_call_and_stays_after_a_success() {
    let ig = linear_world(ON);

    let out = run(
        &ig,
        "linear.set-state",
        json!({"issue": "FRI-1", "state": "Done"}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        ig.fake.linear.entries_at_update.lock().unwrap().clone(),
        vec![1],
        "the entry is recorded before the request goes out"
    );
    let entries = ig.fake.linear.registry().entries_for("i1");
    assert_eq!(entries.len(), 1, "the poll echo clears it, not the command");
    assert_eq!(entries[0].field, WriteField::State);
    assert_eq!(entries[0].written_value, "s1");
}

#[tokio::test]
async fn failed_assignee_and_cycle_writes_clear_their_records_too() {
    let ig = linear_world(ON);
    seed_cycle(&ig, "t1", "c1");
    ig.fake.linear.fail_with("HTTP 500 boom");

    let assignee = run(
        &ig,
        "linear.set-assignee",
        json!({"issue": "FRI-1", "assignee": "u9"}),
    )
    .await;
    let cycle = run(
        &ig,
        "linear.set-cycle",
        json!({"issue": "FRI-1", "cycle": "c1"}),
    )
    .await;

    assert_eq!(reason(&assignee), "failed", "{assignee}");
    assert_eq!(reason(&cycle), "failed", "{cycle}");
    assert!(ig.fake.linear.registry().entries_for("i1").is_empty());
}

#[tokio::test]
async fn set_cycle_sends_the_id_and_null_removes_the_issue_from_its_cycle() {
    let ig = linear_world(ON);
    seed_cycle(&ig, "t1", "c1");

    let moved = run(
        &ig,
        "linear.set-cycle",
        json!({"issue": "FRI-1", "cycle": "c1"}),
    )
    .await;
    let removed = run(
        &ig,
        "linear.set-cycle",
        json!({"issue": "FRI-1", "cycle": null}),
    )
    .await;

    assert_eq!(moved["ok"], true, "{moved}");
    assert_eq!(removed["ok"], true, "{removed}");
    assert_eq!(ig.gf.prompts(), 0);
    assert_eq!(
        ig.fake.linear.updated(),
        vec![
            ("i1".to_string(), json!({"cycleId": "c1"})),
            ("i1".to_string(), json!({"cycleId": null})),
        ]
    );
}

#[tokio::test]
async fn a_duplicate_relation_is_created_before_the_state_moves() {
    let ig = linear_world(ON);

    let out = run(
        &ig,
        "linear.mark-duplicate",
        json!({"issue": "FRI-1", "canonical": "FRI-2", "state": "Done"}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert_eq!(
        ig.fake.linear.order(),
        vec![
            "relation:i1:i2:duplicate".to_string(),
            "update:i1".to_string()
        ]
    );
    assert_eq!(
        ig.fake.linear.updated(),
        vec![("i1".to_string(), json!({"stateId": "s1"}))]
    );
}

#[tokio::test]
async fn a_duplicate_whose_relation_fails_leaves_the_state_alone() {
    let ig = linear_world(ON);
    ig.fake.linear.fail_with("HTTP 422 no relation");

    let out = run(
        &ig,
        "linear.mark-duplicate",
        json!({"issue": "FRI-1", "canonical": "FRI-2", "state": "Done"}),
    )
    .await;

    assert_eq!(reason(&out), "failed", "{out}");
    assert!(ig.fake.linear.updated().is_empty());
    assert!(ig.fake.linear.registry().entries_for("i1").is_empty());
}

#[tokio::test]
async fn the_closed_out_markers_round_trip_without_asking() {
    let ig = linear_world(ON);

    let marked = run(&ig, "linear.mark-closed-out", json!({"issue": "FRI-1"})).await;
    let listed = run(&ig, "linear.closed-out", json!({})).await;
    let unmarked = run(&ig, "linear.unmark-closed-out", json!({"issue": "fri-1"})).await;

    assert_eq!(marked["ok"], true, "{marked}");
    assert_eq!(closed_out(&ig).len(), 0, "unmarked at the end");
    assert_eq!(unmarked["ok"], true, "{unmarked}");
    assert!(listed["result"].to_string().contains("i1"), "{listed}");
    assert_eq!(ig.gf.prompts(), 0);
    assert!(ig.fake.linear.order().is_empty(), "the markers are local");
}

#[tokio::test]
async fn marking_closed_out_records_the_issue_in_the_mirror() {
    let ig = linear_world(FREE);

    run(&ig, "linear.mark-closed-out", json!({"issue": "FRI-2"})).await;

    assert_eq!(closed_out(&ig), vec!["i2".to_string()]);
}
