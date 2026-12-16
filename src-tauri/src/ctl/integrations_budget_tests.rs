use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::cancel;
use super::commands::git_files_support::{FREE, ON, caller, reason};
use super::commands::integrations::support::{Ig, all_names, script_release};
use super::registry::{execution_allowance, find};
use super::{CallBudget, Transport, execute, execute_over, execute_with_peer};
use crate::config::AgentControlConfig;

const ASSET: &str = "Nergal_0.6.0_amd64.deb";

fn linear_world(control: AgentControlConfig) -> Ig {
    let ig = Ig::new(control);
    ig.seed_team_with_states("t1", &[("s1", "Done"), ("s2", "In Progress")]);
    ig.seed_issue("t1", "i1", "FRI-1");
    ig.gf.workspace("W1");
    ig.gf.session("S1", "W1");
    ig
}

fn over_mcp(total: Duration) -> Transport {
    Transport::Mcp(CallBudget { total })
}

async fn mcp_call(ig: &Ig, total: Duration, command: &str, args: Value) -> Value {
    execute_over(
        &ig.gf.env.ctx,
        &caller("S1"),
        &json!({"command": command, "args": args}),
        cancel::CancelToken::never(),
        None,
        over_mcp(total),
    )
    .await
}

fn activity_outcomes(ig: &Ig, command: &str) -> Vec<String> {
    ig.gf
        .env
        .rows()
        .into_iter()
        .filter(|row| row.command == command)
        .map(|row| row.outcome)
        .collect()
}

#[tokio::test(start_paused = true)]
async fn a_caller_who_leaves_during_a_network_write_does_not_stop_it() {
    let ig = linear_world(FREE);
    ig.fake.linear.slow(Duration::from_secs(2));
    let (source, token) = cancel::channel();
    let ctx = ig.gf.env.ctx.clone();
    let call = tokio::spawn(async move {
        execute_with_peer(
            &ctx,
            &caller("S1"),
            &json!({"command": "linear.set-state", "args": {"issue": "FRI-1", "state": "Done"}}),
            token,
            None,
        )
        .await
    });

    tokio::time::sleep(Duration::from_secs(1)).await;
    source.cancel();
    let out = call.await.unwrap();

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.fake.linear.updated().len(), 1);
    assert_eq!(activity_outcomes(&ig, "linear.set-state"), ["ok"]);
}

#[tokio::test(start_paused = true)]
async fn a_long_close_out_over_mcp_answers_still_running_and_settles() {
    let ig = linear_world(FREE);
    ig.bind_issue("S1", "i1");
    ig.fake.linear.slow(Duration::from_secs(90));

    let out = mcp_call(
        &ig,
        Duration::from_secs(60),
        "linear.close-out",
        json!({"session_id": "S1", "issue": "FRI-1", "state": "Done", "comment": "Done"}),
    )
    .await;

    assert_eq!(reason(&out), "still_running", "{out}");
    tokio::time::sleep(Duration::from_secs(400)).await;
    assert_eq!(ig.fake.linear.posted().len(), 1);
    assert_eq!(ig.active_issue("S1"), None);
    assert_eq!(activity_outcomes(&ig, "linear.close-out"), ["ok"]);
}

#[tokio::test(start_paused = true)]
async fn an_mcp_budget_too_short_to_confirm_expires_and_posts_nothing() {
    let ig = linear_world(ON);

    let out = mcp_call(
        &ig,
        Duration::from_secs(30),
        "linear.comment",
        json!({"issue": "FRI-1", "text": "hello"}),
    )
    .await;

    assert_eq!(reason(&out), "confirmation_expired", "{out}");
    assert!(ig.fake.linear.posted().is_empty());
}

#[tokio::test]
async fn a_slow_keyring_does_not_block_the_loop() {
    let ig = Ig::new(FREE);
    ig.fake.secrets.slow(Duration::from_millis(600));
    let ctx = ig.gf.env.ctx.clone();
    let setter = tokio::spawn(async move {
        execute(
            &ctx,
            &caller("S1"),
            &json!({"command": "summary.set-api-key", "args": {"api_key": "sk-example-123"}}),
            cancel::CancelToken::never(),
        )
        .await
    });

    let started = Instant::now();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let help = ig.run(&caller("S1"), "help", json!({})).await;
    let waited = started.elapsed();

    assert_eq!(help["ok"], true, "{help}");
    assert!(
        waited < Duration::from_millis(400),
        "the loop was held for {waited:?}"
    );
    let secrets = &ig.fake.secrets;
    assert!(
        secrets.entered.load(std::sync::atomic::Ordering::SeqCst),
        "the keyring call has not started"
    );
    assert!(
        !secrets.finished.load(std::sync::atomic::Ordering::SeqCst),
        "help answered only after the keyring returned"
    );
    let out = setter.await.unwrap();
    assert_eq!(out["ok"], true, "{out}");
    assert!(secrets.holds("sk-example-123"));
}

#[test]
fn every_backend_command_declares_an_allowance_of_20_30_or_60_seconds() {
    let frontend: Vec<&str> = super::commands::integrations::support::FRONTEND_NAMES.to_vec();
    for name in all_names().into_iter().filter(|n| !frontend.contains(n)) {
        let secs = find(name)
            .unwrap_or_else(|| panic!("{name} is registered"))
            .timeout_secs;
        assert!([20, 30, 60].contains(&secs), "{name} declares {secs} s");
        assert_eq!(
            execution_allowance(name),
            Duration::from_secs(secs),
            "{name}"
        );
    }
}

#[test]
fn the_allowance_follows_the_class_of_the_command() {
    let expected = [
        ("linear.close-out", 60),
        ("linear.spawn-worktree", 60),
        ("updater.download", 30),
        ("updater.check", 30),
        ("updater.release-notes", 30),
        ("provider.status", 30),
        ("linear.comment", 30),
        ("linear.set-state", 30),
        ("linear.add-workspace", 30),
        ("linear.validate-key", 30),
        ("summary.get", 20),
        ("session.cost", 20),
        ("hooks.status", 20),
        ("browser.ports", 20),
        ("scratchpad.read", 20),
        ("system.diagnostics", 20),
        ("obsidian.config-get", 20),
        ("browser.kill-port", 20),
    ];
    for (name, secs) in expected {
        assert_eq!(
            execution_allowance(name),
            Duration::from_secs(secs),
            "{name}"
        );
    }
}

async fn checked(ig: &Ig) {
    script_release(&ig.fake, &[ASSET]);
    let out = ig.run(&caller("S1"), "updater.check", json!({})).await;
    assert_eq!(out["ok"], true, "{out}");
}

#[tokio::test(start_paused = true)]
async fn a_download_over_mcp_reaches_the_dialog_then_answers_still_running() {
    let ig = Ig::new(ON);
    checked(&ig).await;
    ig.fake.http.slow_download(Duration::from_secs(300));
    ig.gf.allow();

    let out = mcp_call(
        &ig,
        Duration::from_secs(120),
        "updater.download",
        json!({"asset": ASSET}),
    )
    .await;

    assert_eq!(ig.gf.prompts(), 1, "{out}");
    assert_eq!(reason(&out), "still_running", "{out}");
    tokio::time::sleep(Duration::from_secs(600)).await;
    assert_eq!(ig.fake.http.downloaded().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_download_inside_the_budget_answers_with_the_result() {
    let ig = Ig::new(ON);
    checked(&ig).await;
    ig.fake.http.slow_download(Duration::from_secs(10));
    ig.gf.allow();

    let out = mcp_call(
        &ig,
        Duration::from_secs(120),
        "updater.download",
        json!({"asset": ASSET}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 1);
    assert_eq!(ig.fake.http.downloaded().len(), 1);
}
