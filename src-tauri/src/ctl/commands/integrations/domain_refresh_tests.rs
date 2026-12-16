use serde_json::{Value, json};

use super::support::Ig;
use crate::config::AgentControlConfig;
use crate::ctl::commands::git_files_support::{FREE, ON, caller};

fn world(control: AgentControlConfig) -> Ig {
    let ig = Ig::new(control);
    ig.seed_team_with_states("t1", &[("s1", "Done"), ("s2", "In Progress")]);
    ig.seed_issue("t1", "i1", "FRI-1");
    ig.gf.workspace("W1");
    ig.gf.session("S1", "W1");
    ig.gf.session("S2", "W1");
    ig
}

fn domains(ig: &Ig) -> Vec<String> {
    ig.gf
        .domain_events()
        .iter()
        .filter_map(|event| event["domain"].as_str().map(str::to_string))
        .collect()
}

async fn run_ok(ig: &Ig, command: &str, args: Value) -> Value {
    let out = ig.run(&caller("S1"), command, args).await;
    assert_eq!(out["ok"], true, "{command}: {out}");
    out
}

#[tokio::test]
async fn pinning_shows_in_the_panel() {
    let ig = world(ON);
    ig.seed_vault("W1");

    run_ok(
        &ig,
        "obsidian.pin",
        json!({"session_id": "S1", "path": "note.md"}),
    )
    .await;

    let events = ig.gf.domain_events();
    assert!(
        events
            .iter()
            .any(|e| e["domain"] == "vault-pins" && e["session_id"] == "S1"),
        "{events:?}"
    );
    run_ok(
        &ig,
        "obsidian.unpin",
        json!({"session_id": "S1", "path": "note.md"}),
    )
    .await;
    assert_eq!(
        domains(&ig).iter().filter(|d| *d == "vault-pins").count(),
        2
    );
}

#[tokio::test]
async fn linear_session_binding_commands_emit_the_linear_domain() {
    let ig = world(ON);

    for (command, args) in [
        ("linear.bind", json!({"session_id": "S1", "issue": "FRI-1"})),
        ("linear.pin", json!({"session_id": "S1", "issue": "FRI-1"})),
        (
            "linear.unpin",
            json!({"session_id": "S1", "issue": "FRI-1"}),
        ),
        (
            "linear.unbind",
            json!({"session_id": "S1", "issue": "FRI-1"}),
        ),
    ] {
        let before = domains(&ig).iter().filter(|d| *d == "linear").count();

        run_ok(&ig, command, args).await;

        let after = domains(&ig).iter().filter(|d| *d == "linear").count();
        assert_eq!(after, before + 1, "{command} emitted nothing");
    }
}

#[tokio::test]
async fn linear_field_writes_and_the_closed_out_markers_emit_the_linear_domain() {
    let ig = world(ON);

    for (command, args) in [
        (
            "linear.set-state",
            json!({"issue": "FRI-1", "state": "Done"}),
        ),
        (
            "linear.set-assignee",
            json!({"issue": "FRI-1", "assignee": null}),
        ),
        ("linear.set-cycle", json!({"issue": "FRI-1", "cycle": null})),
        ("linear.mark-closed-out", json!({"issue": "FRI-1"})),
        ("linear.unmark-closed-out", json!({"issue": "FRI-1"})),
    ] {
        let before = domains(&ig).iter().filter(|d| *d == "linear").count();

        run_ok(&ig, command, args).await;

        let after = domains(&ig).iter().filter(|d| *d == "linear").count();
        assert_eq!(after, before + 1, "{command} emitted nothing");
    }
}

#[tokio::test]
async fn a_posted_comment_and_a_close_out_emit_the_linear_domain() {
    let ig = world(FREE);
    ig.bind_issue("S1", "i1");

    run_ok(
        &ig,
        "linear.comment",
        json!({"issue": "FRI-1", "text": "hello"}),
    )
    .await;
    run_ok(
        &ig,
        "linear.close-out",
        json!({"session_id": "S1", "issue": "FRI-1", "comment": "Done"}),
    )
    .await;

    assert_eq!(domains(&ig).iter().filter(|d| *d == "linear").count(), 2);
}

#[tokio::test]
async fn scratchpad_create_close_and_restore_emit_the_scratchpad_domain() {
    let ig = world(ON);

    let created = run_ok(&ig, "scratchpad.create", json!({})).await;
    let tab = created["result"]["tab_id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(!tab.is_empty(), "{created}");
    run_ok(&ig, "scratchpad.close", json!({"tab_id": tab})).await;
    run_ok(&ig, "scratchpad.restore", json!({"tab_id": tab})).await;

    assert_eq!(
        domains(&ig).iter().filter(|d| *d == "scratchpad").count(),
        3
    );
}

#[tokio::test]
async fn marking_a_thread_seen_emits_the_human_seen_event_through_the_app_port() {
    let ig = world(ON);
    ig.seed_thread("T1", "S1", "S2");

    run_ok(&ig, "crosssession.mark-seen", json!({"thread_id": "T1"})).await;

    assert_eq!(ig.fake.app.events("crossmsg:human-seen").len(), 1);
}

#[tokio::test]
async fn a_failure_emits_nothing() {
    let ig = world(ON);

    let out = ig
        .run(
            &caller("S1"),
            "linear.unbind",
            json!({"session_id": "missing", "issue": "FRI-1"}),
        )
        .await;

    assert_eq!(out["ok"], false, "{out}");
    assert_eq!(out["error"]["reason"], "unknown_session", "{out}");
    assert!(ig.gf.domain_events().is_empty());
}

#[tokio::test]
async fn a_read_emits_nothing() {
    let ig = world(ON);

    run_ok(&ig, "linear.issues", json!({})).await;

    assert!(ig.gf.domain_events().is_empty());
}
