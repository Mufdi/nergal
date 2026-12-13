use std::time::Duration;

use serde_json::json;

use super::registry::{confirm_wait, execution_allowance};
use super::sessions_layout_support::*;
use super::{CallBudget, Transport};
use crate::ctl::fake_host::ConfirmStep;
use crate::ctl::host::ConfirmOutcome;

#[test]
fn the_four_creating_commands_have_a_60_second_allowance() {
    for command in [
        "session.create",
        "session.create-worktree",
        "session.resume",
        "worktree.approve",
    ] {
        assert_eq!(
            execution_allowance(command),
            Duration::from_secs(60),
            "{command}"
        );
    }
}

#[test]
fn the_other_commands_have_their_own_shorter_allowance() {
    for command in ["theme.set", "session.list", "settings.get"] {
        assert!(
            execution_allowance(command) < Duration::from_secs(60),
            "{command}"
        );
        assert!(execution_allowance(command) > Duration::ZERO, "{command}");
    }
}

#[test]
fn the_confirmation_wait_is_the_smaller_of_the_dialog_and_the_remaining_budget() {
    let long = confirm_wait(
        CallBudget {
            total: Duration::from_secs(120),
        },
        Duration::from_secs(60),
    );
    let short = confirm_wait(
        CallBudget {
            total: Duration::from_secs(60),
        },
        Duration::from_secs(30),
    );

    assert_eq!(long, Duration::from_secs(55).min(super::CONFIRM_TIMEOUT));
    assert_eq!(short, Duration::from_secs(25));
}

#[test]
fn a_budget_smaller_than_the_allowance_leaves_no_time_to_confirm() {
    let wait = confirm_wait(
        CallBudget {
            total: Duration::from_secs(20),
        },
        Duration::from_secs(60),
    );

    assert_eq!(wait, Duration::ZERO);
}

#[test]
fn the_dialog_timeout_still_caps_a_generous_budget() {
    let wait = confirm_wait(
        CallBudget {
            total: Duration::from_secs(600),
        },
        Duration::from_secs(10),
    );

    assert_eq!(wait, super::CONFIRM_TIMEOUT);
}

fn world() -> SlEnv {
    let sl = SlEnv::new(ON);
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
    sl
}

async fn over_mcp(
    sl: &SlEnv,
    total: Duration,
    command: &str,
    args: serde_json::Value,
) -> serde_json::Value {
    super::execute_over(
        sl.ctx(),
        &session_caller("S1"),
        &json!({"command": command, "args": args}),
        super::cancel::CancelToken::never(),
        None,
        Transport::Mcp(CallBudget { total }),
    )
    .await
}

#[tokio::test(start_paused = true)]
async fn the_dialog_of_an_mcp_call_closes_before_the_client_gives_up() {
    let sl = world();
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::TimedOut));

    let out = over_mcp(
        &sl,
        Duration::from_secs(120),
        "session.create",
        json!({"workspace_id": "W1", "name": "x", "permission_preset": "bypass"}),
    )
    .await;

    let waits = sl.host.confirm_timeouts();
    assert_eq!(waits.len(), 1, "{out}");
    assert!(waits[0] <= Duration::from_secs(55), "{:?}", waits[0]);
    assert_eq!(reason(&out), "confirmation_timeout", "{out}");
    assert!(
        sl.host.created().is_empty(),
        "the command must not run after the dialog expired"
    );
}

#[tokio::test(start_paused = true)]
async fn a_budget_too_small_for_the_command_expires_before_it_starts() {
    let sl = world();
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::TimedOut));

    let out = over_mcp(
        &sl,
        Duration::from_secs(40),
        "session.create",
        json!({"workspace_id": "W1", "name": "x", "permission_preset": "bypass"}),
    )
    .await;

    assert_eq!(reason(&out), "confirmation_expired", "{out}");
    assert!(
        sl.fake().confirm_prompts().is_empty(),
        "no dialog may open without time to run"
    );
    assert!(sl.host.created().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_slow_command_returns_still_running_and_finishes_in_the_background() {
    let sl = world();
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Allow));
    sl.host.delay_builds(Duration::from_secs(80));

    let out = over_mcp(
        &sl,
        Duration::from_secs(70),
        "session.create",
        json!({"workspace_id": "W1", "name": "slow", "permission_preset": "bypass"}),
    )
    .await;

    assert_eq!(reason(&out), "still_running", "{out}");
    assert!(
        out["error"]["hint"]
            .as_str()
            .unwrap()
            .contains("session.list"),
        "{out}"
    );
    tokio::time::sleep(Duration::from_secs(30)).await;
    assert_eq!(
        *sl.host.finished_builds.lock().unwrap(),
        1,
        "the task is not cancelled"
    );
    let rows = sl.rows();
    assert_eq!(rows.last().unwrap().command, "session.create");
    assert_eq!(rows.last().unwrap().outcome, "ok");
}

#[tokio::test(start_paused = true)]
async fn the_cli_transport_keeps_the_full_dialog_timeout() {
    let sl = world();
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::TimedOut));

    let out = super::execute_over(
        sl.ctx(),
        &session_caller("S1"),
        &json!({"command": "session.create", "args": {"workspace_id": "W1", "name": "x", "permission_preset": "bypass"}}),
        super::cancel::CancelToken::never(),
        None,
        Transport::Cli,
    )
    .await;

    assert_eq!(
        sl.host.confirm_timeouts()[0],
        super::CONFIRM_TIMEOUT,
        "{out}"
    );
}

#[test]
fn claude_launch_never_sets_a_lower_mcp_tool_timeout_than_the_default() {
    use crate::agents::AgentAdapter;
    let env = crate::agents::claude_code::ClaudeCodeAdapter::new().launch_env("s1");

    match env.get("MCP_TOOL_TIMEOUT") {
        None => {}
        Some(value) => {
            let millis: u64 = value.parse().unwrap_or(0);
            assert!(
                millis >= 120_000,
                "MCP_TOOL_TIMEOUT={value} would lower the timeout of every MCP server of the session"
            );
        }
    }
}
