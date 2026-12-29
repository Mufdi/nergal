use super::*;
use crate::config::AgentControlConfig;
use crate::ctl::fake_host::{ConfirmStep, TestEnv, read_config};
use crate::ctl::host::ConfirmOutcome;
use serde_json::{Value, json};

const ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};

fn env_with_guide(auto: bool) -> TestEnv {
    let env = TestEnv::new(ON);
    env.ctx
        .ctl
        .config
        .update(|config| {
            config.pr_guide_auto = auto;
            Ok(())
        })
        .unwrap();
    env
}

async fn set_guide(env: &TestEnv, value: bool) -> Value {
    let caller = CallerInfo {
        session: None,
        label: "external: zsh (pid 4242)".into(),
        peer_pid: Some(4242),
    };
    execute(
        &env.ctx,
        &caller,
        &json!({"command": "settings.set", "args": {"key": "pr_guide_auto", "value": value}}),
        cancel::CancelToken::never(),
    )
    .await
}

#[tokio::test]
async fn an_agent_asks_before_it_turns_the_setting_on() {
    let env = env_with_guide(false);
    env.host
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Deny));

    let out = set_guide(&env, true).await;

    assert_eq!(out["error"]["reason"], "confirmation_denied", "{out}");
    let prompts = env.host.confirm_prompts();
    assert_eq!(prompts.len(), 1);
    assert!(prompts[0].args_pretty.contains("pr_guide_auto"));
    assert!(!read_config(&env.config_path).pr_guide_auto);
}

#[tokio::test]
async fn the_setting_turns_on_after_a_yes() {
    let env = env_with_guide(false);
    env.host
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Allow));

    let out = set_guide(&env, true).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(env.host.confirm_prompts().len(), 1);
    assert!(read_config(&env.config_path).pr_guide_auto);
}

#[tokio::test]
async fn an_agent_turns_the_setting_off_without_a_dialog() {
    let env = env_with_guide(true);

    let out = set_guide(&env, false).await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(env.host.confirm_prompts().is_empty());
    assert!(!read_config(&env.config_path).pr_guide_auto);
}
