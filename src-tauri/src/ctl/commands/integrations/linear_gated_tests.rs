use std::sync::Arc;

use serde_json::{Value, json};

use super::linear_support::{closed_out, linear_world, pin_issue, pins_of};
use super::ports_fakes::FakeLinear;
use super::support::Ig;
use crate::config::AgentControlConfig;
use crate::ctl::commands::git_files_support::{FREE, ON, caller, external_caller, reason};
use crate::ctl::fake_host::ConfirmStep;
use crate::ctl::host::ConfirmOutcome;
use crate::linear::closure::GatedTokenStore;
use crate::mcp::CallerInfo;

const OFF: AgentControlConfig = AgentControlConfig {
    enabled: false,
    free_mode: false,
};

async fn comment(ig: &Ig, who: &CallerInfo, text: &str) -> Value {
    ig.run(
        who,
        "linear.comment",
        json!({"issue": "FRI-1", "text": text}),
    )
    .await
}

async fn close_out(ig: &Ig, who: &CallerInfo, args: Value) -> Value {
    ig.run(who, "linear.close-out", args).await
}

fn bound_world(control: AgentControlConfig) -> Ig {
    let ig = linear_world(control);
    ig.bind_issue("S1", "i1");
    ig
}

fn confirmations(ig: &Ig) -> Vec<String> {
    ig.gf
        .env
        .rows()
        .into_iter()
        .map(|row| row.confirmation)
        .collect()
}

#[tokio::test]
async fn a_comment_that_was_posted_verifies_with_the_posted_at_it_returned() {
    let ig = linear_world(FREE);

    let posted = comment(&ig, &caller("S1"), "ok").await;
    let posted_at = posted["result"]["posted_at"].clone();
    let verified = ig
        .run(
            &caller("S1"),
            "linear.verify-comment",
            json!({"issue": "FRI-1", "body": "ok", "posted_at": posted_at}),
        )
        .await;

    assert_eq!(posted["ok"], true, "{posted}");
    assert!(posted_at.is_i64(), "{posted}");
    assert_eq!(verified["ok"], true, "{verified}");
    assert_eq!(verified["result"]["landed"], true, "{verified}");
}

#[tokio::test]
async fn a_mention_does_not_defeat_the_verify() {
    let ig = linear_world(ON);
    ig.fake
        .linear
        .seed_remote_comment("i1", "thanks @\u{200b}ana", 1_765_000_000);

    let out = ig
        .run(
            &caller("S1"),
            "linear.verify-comment",
            json!({"issue": "FRI-1", "body": "thanks @ana", "posted_at": 1_765_000_000}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["landed"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0, "a verify is a read");
}

#[tokio::test]
async fn a_posted_mention_is_stored_sanitized_and_reported_as_sent() {
    let ig = linear_world(FREE);

    let out = comment(&ig, &caller("S1"), "thanks @ana").await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        out["result"]["comment_sent"], "thanks @\u{200b}ana",
        "{out}"
    );
    assert_eq!(
        ig.fake.linear.posted(),
        vec![("i1".to_string(), "thanks @\u{200b}ana".to_string())]
    );
}

#[tokio::test]
async fn a_comment_that_was_not_posted_does_not_verify() {
    let ig = linear_world(ON);

    let out = ig
        .run(
            &caller("S1"),
            "linear.verify-comment",
            json!({"issue": "FRI-1", "body": "never sent", "posted_at": 1_765_000_000}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["landed"], false, "{out}");
}

#[tokio::test]
async fn uncertain_comment_can_be_verified() {
    let ig = linear_world(FREE);
    ig.fake.linear.lose_comment_responses();

    let posted = comment(&ig, &caller("S1"), "ok").await;
    let verified = ig
        .run(
            &caller("S1"),
            "linear.verify-comment",
            json!({
                "issue": "FRI-1",
                "body": "ok",
                "posted_at": posted["result"]["posted_at"].clone(),
            }),
        )
        .await;

    assert_eq!(posted["ok"], true, "{posted}");
    assert_eq!(
        posted["result"]["comment"]["status"], "uncertain",
        "{posted}"
    );
    assert_eq!(verified["result"]["landed"], true, "{verified}");
}

#[tokio::test]
async fn a_comment_rejected_by_the_api_reports_failed_and_never_verifies_as_landed() {
    let ig = linear_world(FREE);
    ig.fake.linear.fail_with("HTTP 400 bad request");

    let posted = comment(&ig, &caller("S1"), "ok").await;

    assert_eq!(posted["result"]["comment"]["status"], "failed", "{posted}");
    assert!(ig.fake.linear.posted().is_empty());
}

#[tokio::test]
async fn comment_asks_with_free_mode_off() {
    let ig = linear_world(ON);
    let text = "a".repeat(9_000);
    let fake: Arc<FakeLinear> = ig.fake.linear.clone();
    ig.gf.script(ConfirmStep::Do(
        Box::new(move || {
            assert!(
                fake.posted().is_empty(),
                "nothing is posted while the dialog is open"
            );
        }),
        ConfirmOutcome::Allow,
    ));

    let out = comment(&ig, &caller("S1"), &text).await;

    assert_eq!(out["ok"], true, "{out}");
    let prompts = ig.gf.host().confirm_prompts();
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0].command, "linear.comment");
    let shown = prompts[0]
        .details
        .iter()
        .filter(|line| line.block)
        .map(|line| line.value.clone())
        .collect::<Vec<_>>();
    assert_eq!(
        shown,
        vec![text.clone()],
        "the whole text sits in one block line"
    );
    assert!(
        prompts[0]
            .details
            .iter()
            .any(|line| line.value.contains("FRI-1")),
        "the issue is named"
    );
    assert!(
        prompts[0].why.to_lowercase().contains("account"),
        "the sentence says the call posts under the user's account: {}",
        prompts[0].why
    );
}

#[tokio::test]
async fn allow_posts_once() {
    let ig = linear_world(ON);
    ig.gf.allow();

    let out = comment(&ig, &caller("S1"), "ok").await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["comment"]["status"], "posted", "{out}");
    assert!(out["result"]["posted_at"].is_i64(), "{out}");
    assert!(!out.to_string().contains("token"), "{out}");
    assert_eq!(ig.fake.linear.posted().len(), 1);
    assert_eq!(ig.gf.prompts(), 1);
    assert_eq!(
        confirmations(&ig).last().map(String::as_str),
        Some("confirmed")
    );
}

#[tokio::test]
async fn one_dialog_replaces_the_token() {
    let ig = linear_world(ON);
    ig.gf.allow();

    let out = comment(&ig, &caller("S1"), "ok").await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.fake.linear.posted().len(), 1);
    assert_eq!(ig.gf.prompts(), 1);
    assert!(!out.to_string().to_lowercase().contains("token"), "{out}");
}

#[tokio::test]
async fn deny_posts_nothing() {
    let ig = linear_world(ON);
    ig.gf.deny();

    let out = comment(&ig, &caller("S1"), "ok").await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert!(ig.fake.linear.posted().is_empty());
}

#[tokio::test]
async fn free_mode_runs_without_a_dialog() {
    let ig = linear_world(FREE);

    let out = comment(&ig, &caller("S1"), "ok").await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert_eq!(ig.fake.linear.posted().len(), 1);
    assert_eq!(
        confirmations(&ig).last().map(String::as_str),
        Some("free_mode")
    );
}

#[tokio::test]
async fn agent_control_off_blocks_the_write() {
    let ig = linear_world(OFF);

    let comment_out = comment(&ig, &caller("S1"), "ok").await;
    let close = close_out(
        &ig,
        &caller("S1"),
        json!({"session_id": "S1", "issue": "FRI-1"}),
    )
    .await;

    assert_eq!(
        reason(&comment_out),
        "agent_control_disabled",
        "{comment_out}"
    );
    assert_eq!(reason(&close), "agent_control_disabled", "{close}");
    assert!(ig.fake.linear.posted().is_empty());
    assert!(ig.fake.linear.order().is_empty());
}

#[tokio::test]
async fn blank_comment_never_opens_a_dialog() {
    let ig = linear_world(ON);

    let out = comment(&ig, &caller("S1"), "   ").await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn a_comment_over_ten_thousand_characters_never_opens_a_dialog() {
    let ig = linear_world(ON);

    let at_cap = comment(&ig, &caller("S1"), &"a".repeat(10_000)).await;
    let over = comment(&ig, &caller("S1"), &"a".repeat(10_001)).await;

    assert_eq!(at_cap["ok"], true, "{at_cap}");
    assert_eq!(reason(&over), "invalid_args", "{over}");
    assert_eq!(ig.gf.prompts(), 1, "only the comment at the cap asked");
    assert_eq!(ig.fake.linear.posted().len(), 1);
}

#[tokio::test]
async fn a_comment_on_an_unknown_issue_never_opens_a_dialog() {
    let ig = linear_world(ON);

    let out = ig
        .run(
            &caller("S1"),
            "linear.comment",
            json!({"issue": "FRI-999999", "text": "ok"}),
        )
        .await;

    assert_eq!(reason(&out), "unknown_issue", "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn close_out_unbinds_and_marks() {
    let ig = bound_world(FREE);
    pin_issue(&ig, "S1", "i1");
    pin_issue(&ig, "S1", "i2");

    let out = close_out(
        &ig,
        &caller("S1"),
        json!({"session_id": "S1", "issue": "FRI-1", "state": "Done", "comment": "Done"}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        ig.fake.linear.order(),
        vec!["update:i1".to_string(), "comment:i1".to_string()],
        "state first, then the comment"
    );
    assert_eq!(out["result"]["closed_out"], true, "{out}");
    assert_eq!(out["result"]["comment"]["status"], "posted", "{out}");
    assert_eq!(ig.active_issue("S1"), None);
    assert_eq!(
        pins_of(&ig, "S1"),
        vec!["i2".to_string()],
        "only the closed pin goes"
    );
    assert_eq!(closed_out(&ig), vec!["i1".to_string()]);
    assert!(!out.to_string().contains("token"), "{out}");
}

#[tokio::test]
async fn close_out_asks_once_and_runs_nothing_before_the_click() {
    let ig = bound_world(ON);
    let fake: Arc<FakeLinear> = ig.fake.linear.clone();
    ig.gf.script(ConfirmStep::Do(
        Box::new(move || {
            assert!(
                fake.order().is_empty(),
                "nothing is written while the dialog is open"
            );
        }),
        ConfirmOutcome::Allow,
    ));

    let out = close_out(
        &ig,
        &caller("S1"),
        json!({"issue": "FRI-1", "state": "Done", "comment": "wrapped up"}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 1);
    let prompts = ig.gf.host().confirm_prompts();
    assert!(
        prompts[0]
            .details
            .iter()
            .any(|line| line.block && line.value == "wrapped up"),
        "the comment is shown whole"
    );
}

#[tokio::test]
async fn a_denied_close_out_leaves_the_binding_alone() {
    let ig = bound_world(ON);
    ig.gf.deny();

    let out = close_out(
        &ig,
        &caller("S1"),
        json!({"issue": "FRI-1", "state": "Done", "comment": "x"}),
    )
    .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(ig.active_issue("S1").as_deref(), Some("i1"));
    assert!(ig.fake.linear.order().is_empty());
    assert!(closed_out(&ig).is_empty());
}

#[tokio::test]
async fn a_blank_close_out_comment_means_no_comment() {
    let ig = bound_world(FREE);

    let out = close_out(
        &ig,
        &caller("S1"),
        json!({"issue": "FRI-1", "state": "Done", "comment": "  "}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.fake.linear.order(), vec!["update:i1".to_string()]);
    assert_eq!(out["result"]["comment"]["status"], "skipped", "{out}");
    assert_eq!(out["result"]["closed_out"], true, "{out}");
}

#[tokio::test]
async fn a_close_out_with_neither_half_still_closes_out_locally() {
    let ig = bound_world(FREE);

    let out = close_out(&ig, &caller("S1"), json!({"issue": "FRI-1"})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(ig.fake.linear.order().is_empty());
    assert_eq!(out["result"]["closed_out"], true, "{out}");
    assert_eq!(ig.active_issue("S1"), None);
}

#[tokio::test]
async fn a_close_out_comment_over_ten_thousand_characters_is_refused_before_any_dialog() {
    let ig = bound_world(ON);

    let out = close_out(
        &ig,
        &caller("S1"),
        json!({"issue": "FRI-1", "comment": "a".repeat(10_001)}),
    )
    .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert_eq!(ig.active_issue("S1").as_deref(), Some("i1"));
}

#[tokio::test]
async fn a_close_out_into_a_state_the_team_does_not_have_is_refused_before_any_dialog() {
    let ig = bound_world(ON);

    let out = close_out(
        &ig,
        &caller("S1"),
        json!({"issue": "FRI-1", "state": "Nope"}),
    )
    .await;

    assert_eq!(reason(&out), "unknown_state", "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert!(ig.fake.linear.order().is_empty());
}

#[tokio::test]
async fn close_out_without_a_bound_session() {
    let ig = linear_world(ON);

    let out = close_out(
        &ig,
        &caller("S1"),
        json!({"session_id": "S1", "issue": "FRI-1"}),
    )
    .await;

    assert_eq!(reason(&out), "session_not_bound", "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert!(ig.fake.linear.order().is_empty());
    assert!(closed_out(&ig).is_empty());
}

#[tokio::test]
async fn close_out_of_a_session_bound_to_another_issue_is_not_bound() {
    let ig = linear_world(ON);
    ig.bind_issue("S1", "i2");

    let out = close_out(
        &ig,
        &caller("S1"),
        json!({"session_id": "S1", "issue": "FRI-1"}),
    )
    .await;

    assert_eq!(reason(&out), "session_not_bound", "{out}");
    assert_eq!(ig.active_issue("S1").as_deref(), Some("i2"));
}

#[tokio::test]
async fn external_caller_without_a_session() {
    let ig = bound_world(ON);

    let out = close_out(&ig, &external_caller(), json!({"issue": "FRI-1"})).await;

    assert_eq!(reason(&out), "session_required", "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn the_session_defaults_to_the_one_of_the_caller() {
    let ig = bound_world(FREE);

    let out = close_out(
        &ig,
        &caller("S1"),
        json!({"issue": "FRI-1", "state": "Done"}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.active_issue("S1"), None);
}

#[test]
fn a_token_is_still_needed_outside_ctl() {
    let store = GatedTokenStore::default();

    let refused = store.take("never-issued");

    assert!(refused.is_err());
}

#[test]
fn the_human_path_still_needs_a_token() {
    let store = GatedTokenStore::default();

    assert!(store.take("never-issued").is_err());
    let token = store.issue("i1".into(), None, Some("ok".into()), false);
    assert!(store.take(&token).is_ok());
    assert!(store.take(&token).is_err(), "a token is single use");
}

#[tokio::test]
async fn no_result_or_log_row_contains_a_token() {
    let ig = bound_world(FREE);

    let commented = comment(&ig, &caller("S1"), "ok").await;
    let closed = close_out(
        &ig,
        &caller("S1"),
        json!({"issue": "FRI-1", "state": "Done", "comment": "done"}),
    )
    .await;
    let activity = ig.run(&caller("S1"), "activity.list", json!({})).await;

    assert_eq!(commented["ok"], true, "{commented}");
    assert_eq!(closed["ok"], true, "{closed}");
    let rows = serde_json::to_string(&ig.gf.env.rows()).unwrap();
    for (name, text) in [
        ("comment result", commented.to_string()),
        ("close-out result", closed.to_string()),
        ("activity.list", activity.to_string()),
        ("activity rows", rows),
    ] {
        assert!(!text.to_lowercase().contains("token"), "{name}: {text}");
    }
}
