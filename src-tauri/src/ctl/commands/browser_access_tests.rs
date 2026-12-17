use serde_json::{Value, json};

use crate::browser_agent::fake_host::{Rig, rig_with};
use crate::browser_agent::host::BrowserAgentHost;
use crate::config::AgentControlConfig;
use crate::ctl::cancel;
use crate::ctl::client::exit_code;
use crate::ctl::fake_host::ConfirmStep;
use crate::ctl::host::ConfirmOutcome;
use crate::ctl::{execute, host::DetailLine};
use crate::mcp::CallerInfo;

const ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};
const OFF: AgentControlConfig = AgentControlConfig {
    enabled: false,
    free_mode: false,
};
const FREE: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: true,
};

const GRANT: &str = "Allow this agent to control the browser pages of this session (read, click, type, run scripts, upload files) with no further prompts? Pages can use logins saved for this workspace.";

fn setup(control: AgentControlConfig) -> Rig {
    let rig = rig_with(control);
    rig.env.seed_workspace("W1");
    rig.env.seed_session("api-fix-id", "W1", "api-fix");
    rig.env.seed_session("web-ui-id", "W1", "web-ui");
    rig
}

fn agent() -> CallerInfo {
    CallerInfo {
        session: Some("api-fix-id".into()),
        label: "api-fix".into(),
        peer_pid: None,
    }
}

fn external() -> CallerInfo {
    CallerInfo {
        session: None,
        label: "external: zsh (pid 4242)".into(),
        peer_pid: Some(4242),
    }
}

async fn run(rig: &Rig, caller: &CallerInfo, command: &str, args: Value) -> Value {
    execute(
        &rig.ctx,
        caller,
        &json!({"command": command, "args": args}),
        cancel::CancelToken::never(),
    )
    .await
}

async fn access_set(rig: &Rig, caller: &CallerInfo, args: Value) -> Value {
    run(rig, caller, "browser.access-set", args).await
}

fn reason(envelope: &Value) -> &str {
    envelope["error"]["reason"].as_str().unwrap_or_default()
}

fn allow(rig: &Rig) {
    rig.env
        .host
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Allow));
}

fn line<'a>(lines: &'a [DetailLine], label: &str) -> &'a DetailLine {
    lines
        .iter()
        .find(|line| line.label == label)
        .unwrap_or_else(|| panic!("no `{label}` line in {lines:?}"))
}

#[tokio::test]
async fn an_agent_asks_and_the_user_allows() {
    let rig = setup(ON);
    allow(&rig);

    let out = access_set(&rig, &agent(), json!({"enabled": true})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        out["result"],
        json!({"session_id": "api-fix-id", "enabled": true})
    );
    assert!(rig.fake.is_on("api-fix-id"));
    let row = rig.env.rows().remove(0);
    assert_eq!(row.command, "browser.access-set");
    assert_eq!(row.confirmation, "confirmed");
    assert!(row.destructive);
    assert_eq!(row.outcome, "ok");
    let events = rig.env.host.emitted("ctl:activity");
    assert_eq!(events[0]["caller_label"], "api-fix");
    assert_eq!(
        events[0]["read_only"], false,
        "the mutating-call toast rule applies"
    );
}

#[tokio::test]
async fn the_user_denies_and_a_second_request_hits_the_cooldown() {
    let rig = setup(ON);
    rig.env
        .host
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Deny));

    let denied = access_set(&rig, &agent(), json!({"enabled": true})).await;
    let again = access_set(&rig, &agent(), json!({"enabled": true})).await;

    assert_eq!(reason(&denied), "confirmation_denied");
    assert_eq!(exit_code(&denied), 4);
    assert!(!rig.fake.is_on("api-fix-id"));
    assert_eq!(reason(&again), "confirmation_cooldown");
    assert_eq!(rig.env.host.confirm_prompts().len(), 1, "no second dialog");
}

#[tokio::test]
async fn free_mode_does_not_skip_the_dialog() {
    let rig = setup(FREE);
    allow(&rig);

    let out = access_set(&rig, &agent(), json!({"enabled": true})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(rig.env.host.confirm_prompts().len(), 1);
    assert_eq!(rig.env.rows().remove(0).confirmation, "confirmed");
}

#[tokio::test]
async fn turning_it_off_never_asks() {
    let rig = setup(ON);
    rig.fake.set_on("api-fix-id", true);

    let out = access_set(&rig, &agent(), json!({"enabled": false})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        out["result"],
        json!({"session_id": "api-fix-id", "enabled": false})
    );
    assert!(rig.env.host.confirm_prompts().is_empty());
    assert!(!rig.fake.is_on("api-fix-id"));
}

#[tokio::test]
async fn already_on_needs_no_dialog() {
    let rig = setup(ON);
    rig.fake.set_on("api-fix-id", true);

    let out = access_set(&rig, &agent(), json!({"enabled": true})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        out["result"],
        json!({"session_id": "api-fix-id", "enabled": true})
    );
    assert!(rig.env.host.confirm_prompts().is_empty());
}

#[tokio::test]
async fn it_is_reachable_while_agent_control_is_off() {
    let rig = setup(OFF);
    allow(&rig);

    let out = access_set(&rig, &agent(), json!({"enabled": true})).await;
    let other = run(&rig, &agent(), "settings.get", json!({"key": "theme_mode"})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(rig.fake.is_on("api-fix-id"));
    assert_eq!(reason(&other), "agent_control_disabled");
}

#[tokio::test]
async fn an_external_terminal_must_name_a_session() {
    let rig = setup(ON);

    let missing = access_set(&rig, &external(), json!({"enabled": true})).await;
    let unknown = access_set(
        &rig,
        &external(),
        json!({"enabled": true, "session_id": "nope"}),
    )
    .await;

    assert_eq!(reason(&missing), "session_required");
    assert_eq!(reason(&unknown), "unknown_session");
    assert!(rig.env.host.confirm_prompts().is_empty());
}

#[tokio::test]
async fn the_dialog_names_the_caller_the_target_and_the_grant() {
    let rig = setup(ON);
    allow(&rig);

    access_set(
        &rig,
        &agent(),
        json!({"enabled": true, "session_id": "web-ui-id"}),
    )
    .await;

    let prompts = rig.env.host.confirm_prompts();
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0].caller_label, "api-fix");
    assert_eq!(
        line(&prompts[0].details, "Session").value,
        "web-ui (web-ui-id)"
    );
    let grant = line(&prompts[0].details, "Grant");
    assert_eq!(grant.value, GRANT);
    assert!(grant.block);
    assert!(!prompts[0].why.contains(GRANT), "{}", prompts[0].why);
    assert!(
        prompts[0]
            .why
            .contains("the Grant line says what that covers"),
        "{}",
        prompts[0].why
    );
    assert!(rig.fake.is_on("web-ui-id"));
    assert!(!rig.fake.is_on("api-fix-id"));
}

#[tokio::test]
async fn the_dialog_is_a_switch_dialog_that_shares_the_one_pending_slot() {
    let rig = setup(ON);
    rig.env.host.script_confirm(ConfirmStep::Block);

    let caller = agent();
    let first = access_set(&rig, &caller, json!({"enabled": true}));
    let second = async {
        let shown = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            rig.env.host.wait_for_confirm(),
        )
        .await;
        assert!(shown.is_ok(), "the access dialog never reached the host");
        let out = run(
            &rig,
            &external(),
            "agent-control.set",
            json!({"free_mode": true}),
        )
        .await;
        rig.env.host.release_confirm(ConfirmOutcome::Deny);
        out
    };
    let (_, refused) = tokio::join!(first, second);

    assert_eq!(reason(&refused), "confirmation_pending");
}

#[tokio::test]
async fn a_failed_precheck_asks_nothing() {
    let rig = setup(ON);

    let out = access_set(
        &rig,
        &agent(),
        json!({"enabled": true, "session_id": "nope"}),
    )
    .await;

    assert_eq!(reason(&out), "unknown_session");
    assert!(rig.env.host.confirm_prompts().is_empty());
}
