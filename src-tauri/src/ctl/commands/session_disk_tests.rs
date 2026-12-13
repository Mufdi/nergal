use super::*;
use crate::config::{AgentControlConfig, Config};
use crate::ctl::fake_host::TestEnv;
use serde_json::json;
use std::sync::Arc;

const GIB: u64 = 1024 * 1024 * 1024;

fn caller() -> CallerInfo {
    CallerInfo {
        session: Some("S1".into()),
        label: "caller".into(),
        peer_pid: None,
    }
}

fn env_with_free_disk(free: u64) -> (TestEnv, DaemonContext) {
    let env = TestEnv::with_config(Config {
        agent_control: AgentControlConfig {
            enabled: true,
            free_mode: false,
        },
        ..Config::default()
    });
    env.seed_workspace("W1");
    env.seed_session("S1", "W1", "caller");
    let ctx = DaemonContext {
        ctl: env.ctx.ctl.clone().with_free_disk(Arc::new(move |_| free)),
        ..env.ctx.clone()
    };
    (env, ctx)
}

#[tokio::test]
async fn one_gib_free_returns_worktree_limit_and_builds_nothing() {
    let (env, ctx) = env_with_free_disk(GIB);

    let err = create_worktree(
        &ctx,
        &caller(),
        &json!({"prompt": "go", "workspace_id": "W1"}),
    )
    .await
    .unwrap_err();

    assert_eq!(err.reason, "worktree_limit");
    assert!(env.host.build_calls().is_empty());
}

#[tokio::test]
async fn plenty_of_disk_builds() {
    let (env, ctx) = env_with_free_disk(50 * GIB);
    env.host
        .set_build(|_| Ok(crate::ctl::fake_host::session_row("N1", "W1", "new")));

    let result = create_worktree(
        &ctx,
        &caller(),
        &json!({"prompt": "go", "workspace_id": "W1"}),
    )
    .await;

    assert!(result.is_ok(), "{result:?}");
    assert_eq!(env.host.build_calls().len(), 1);
}
