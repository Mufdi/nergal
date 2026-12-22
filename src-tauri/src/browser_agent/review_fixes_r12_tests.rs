use std::time::Duration;

use serde_json::json;

use super::fake_host::{ScriptedCall, rig_on};
use super::host::HostError;
use super::staged_host::{StagedHost, rig_with_host};

const ENGINE_MESSAGE: &str = "Unsupported result type";

#[tokio::test(start_paused = true)]
async fn a_crash_counts_whatever_error_the_engine_reports() {
    let rig = rig_on();
    let host = StagedHost::new(rig.fake.clone());
    let rig = rig_with_host(rig, host.clone());
    rig.fake
        .script(ScriptedCall::fail(HostError::Engine(ENGINE_MESSAGE.into())));
    let late = host.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        late.set_crash("bt-1", 1);
    });

    let reply = rig
        .tool("browser_evaluate", json!({"code": "return 1"}))
        .await;

    assert_eq!(reply.reason(), "page_unresponsive");
    assert!(
        reply.message().contains("the page crashed"),
        "{}",
        reply.message()
    );
}

#[tokio::test(start_paused = true)]
async fn an_engine_failure_without_a_crash_stays_a_script_error() {
    let rig = rig_on();
    rig.fake
        .script(ScriptedCall::fail(HostError::Engine(ENGINE_MESSAGE.into())));

    let reply = rig
        .tool("browser_evaluate", json!({"code": "return 1"}))
        .await;

    assert_eq!(reply.reason(), "script_error");
    assert!(
        reply.message().contains(ENGINE_MESSAGE),
        "{}",
        reply.message()
    );
}
