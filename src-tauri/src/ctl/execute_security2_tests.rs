use super::*;
use crate::config::AgentControlConfig;
use crate::ctl::caller::inside_tests::Sys;
use crate::ctl::cancel;
use crate::ctl::fake_host::{TestEnv, read_config, write_config};
use serde_json::json;

const ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};
const FREE: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: true,
};

fn peer_caller(pid: u32) -> CallerInfo {
    CallerInfo {
        session: None,
        label: format!("{} (pid {pid})", caller::UNATTRIBUTED_PREFIX),
        peer_pid: Some(pid),
    }
}

fn detached_sys() -> Sys {
    let mut sys = Sys::default();
    sys.parents.insert(5000, 6000);
    sys.parents.insert(6000, 1);
    sys.exes.insert(5000, "nergal".into());
    sys.exes.insert(6000, "zsh".into());
    sys.paths.insert(5000, "/opt/x/nergal".into());
    sys.starts.insert(5000, 7);
    sys.own = 1;
    sys
}

#[tokio::test]
async fn the_dialog_names_the_process_path_and_flags_an_orphan_chain() {
    let mut env = TestEnv::new(ON);
    env.ctx.ctl.proc_info = Arc::new(detached_sys());

    execute(
        &env.ctx,
        &peer_caller(5000),
        &json!({"command": "settings.set", "args": {"key": "claude_binary", "value": "/usr/bin/claude"}}),
        cancel::CancelToken::never(),
    )
    .await;

    let prompts = env.host.confirm_prompts();
    assert_eq!(prompts.len(), 1);
    let why = &prompts[0].why;
    assert!(why.contains("Caller kind: unattributed"), "{why}");
    assert!(why.contains("Process: /opt/x/nergal (pid 5000)"), "{why}");
    assert!(why.contains("Orphan chain: yes"), "{why}");
}

#[tokio::test]
async fn an_agent_control_switch_flipped_off_while_a_free_mode_create_waits_is_refused() {
    let mut env = TestEnv::new(FREE);
    env.seed_workspace("W1");
    let path = env.config_path.clone();
    env.ctx.ctl.free_disk = Arc::new(move |_| {
        let mut cfg = read_config(&path);
        cfg.agent_control.enabled = false;
        write_config(&path, &cfg);
        u64::MAX
    });

    let out = execute(
        &env.ctx,
        &peer_caller(5000),
        &json!({"command": "session.create-worktree", "args": {"prompt": "go", "workspace_id": "W1"}}),
        cancel::CancelToken::never(),
    )
    .await;

    assert_eq!(out["error"]["reason"], "agent_control_disabled", "{out}");
    assert!(env.host.build_calls().is_empty());
}

#[tokio::test]
async fn an_overlong_startup_command_is_refused_before_any_dialog() {
    let env = TestEnv::new(ON);
    env.seed_workspace("W1");

    let out = execute(
        &env.ctx,
        &peer_caller(5000),
        &json!({"command": "session.create-worktree", "args": {
            "prompt": "go", "workspace_id": "W1", "startup_command": "x".repeat(redact::EXECUTING_TEXT_MAX + 1)
        }}),
        cancel::CancelToken::never(),
    )
    .await;

    assert_eq!(out["error"]["reason"], "invalid_args", "{out}");
    assert!(env.host.confirm_prompts().is_empty());
}
