use serde_json::{Value, json};

use super::{mirror, model};
use crate::ctl::commands::git_files_support::{ON, caller, reason};
use crate::ctl::commands::integrations::support::Ig;
use crate::db::Database;

fn mirror_with_issue() -> Database {
    let db = Database::open_in_memory().unwrap();
    mirror::upsert_team(db.conn(), "t1", "Team", "FRI", 1).unwrap();
    let issue: model::Issue = serde_json::from_value(json!({
        "id": "abc-1",
        "identifier": "FRI-690",
        "title": "Fixture issue",
        "priority": 2,
        "team": {"id": "t1"},
        "updatedAt": "2026-12-15T00:00:00Z",
    }))
    .unwrap();
    mirror::upsert_issue(db.conn(), &issue, false).unwrap();
    db
}

fn rows_of(result: &Value) -> usize {
    match result {
        Value::Array(rows) => rows.len(),
        other => other["issues"].as_array().map(Vec::len).unwrap_or(0),
    }
}

#[test]
fn an_identifier_resolves_whatever_its_case() {
    let db = mirror_with_issue();

    for reference in ["FRI-690", "fri-690", "Fri-690"] {
        let resolved = mirror::resolve_issue_id(db.conn(), reference).unwrap();

        assert_eq!(resolved.as_deref(), Some("abc-1"), "{reference}");
    }
}

#[test]
fn an_internal_id_resolves_to_itself() {
    let db = mirror_with_issue();

    let resolved = mirror::resolve_issue_id(db.conn(), "abc-1").unwrap();

    assert_eq!(resolved.as_deref(), Some("abc-1"));
}

#[test]
fn a_reference_the_mirror_does_not_hold_resolves_to_nothing() {
    let db = mirror_with_issue();

    for reference in ["FRI-999999", "", "   ", "abc-2"] {
        let resolved = mirror::resolve_issue_id(db.conn(), reference).unwrap();

        assert_eq!(resolved, None, "{reference:?}");
    }
}

#[test]
fn a_reference_with_sql_wildcards_matches_nothing() {
    let db = mirror_with_issue();

    for reference in ["%", "FRI-%", "_RI-690"] {
        let resolved = mirror::resolve_issue_id(db.conn(), reference).unwrap();

        assert_eq!(resolved, None, "{reference:?}");
    }
}

fn world() -> Ig {
    let ig = Ig::new(ON);
    ig.seed_team_with_states("t1", &[("s1", "Done")]);
    ig.seed_issue("t1", "abc-1", "FRI-690");
    ig.gf.workspace("W1");
    ig.gf.session("S1", "W1");
    ig
}

#[tokio::test]
async fn read_by_identifier() {
    let ig = world();

    let out = ig
        .run(&caller("S1"), "linear.issue", json!({"issue": "fri-690"}))
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["id"], "abc-1", "{out}");
    assert_eq!(out["result"]["identifier"], "FRI-690", "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn read_by_the_internal_id() {
    let ig = world();

    let out = ig
        .run(&caller("S1"), "linear.issue", json!({"issue": "abc-1"}))
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["identifier"], "FRI-690", "{out}");
}

#[tokio::test]
async fn unknown_issue() {
    let ig = world();

    let out = ig
        .run(
            &caller("S1"),
            "linear.issue",
            json!({"issue": "FRI-999999"}),
        )
        .await;

    assert_eq!(reason(&out), "unknown_issue", "{out}");
}

#[tokio::test]
async fn list_is_bounded() {
    let ig = world();
    for n in 0..300 {
        ig.seed_issue("t1", &format!("bulk-{n}"), &format!("FRI-{}", 1000 + n));
    }

    let over = ig
        .run(&caller("S1"), "linear.issues", json!({"limit": 500}))
        .await;
    let at_cap = ig
        .run(&caller("S1"), "linear.issues", json!({"limit": 200}))
        .await;
    let default = ig.run(&caller("S1"), "linear.issues", json!({})).await;

    assert_eq!(reason(&over), "invalid_args", "{over}");
    assert_eq!(at_cap["ok"], true, "{at_cap}");
    assert_eq!(rows_of(&at_cap["result"]), 200, "{at_cap}");
    assert_eq!(rows_of(&default["result"]), 50, "the default limit is 50");
}
