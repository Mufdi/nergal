use super::*;
use crate::browser_agent::fake_host::FakeBrowserAgentHost;
use crate::browser_agent::host::BrowserAgentHost;
use crate::ctl::fake_host::{TestEnv, init_git_repo};
use std::sync::{Arc, Mutex};

const CONTROL_ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};
const CONTROL_FREE: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: true,
};

#[derive(Default)]
struct EmitLog {
    events: Mutex<Vec<String>>,
}

impl SessionDelivery for EmitLog {
    fn wake_idle(&self, _: &str, _: &str, _: SettleCallback) -> anyhow::Result<()> {
        Ok(())
    }
    fn ready_for_wake(&self, _: &str) -> Option<crate::agents::state::OwnerKey> {
        Some(crate::agents::state::OwnerKey::NoOwner)
    }
    fn emit(&self, event: &str, _: serde_json::Value) {
        self.events.lock().unwrap().push(event.to_string());
    }
    fn emit_handle(&self) -> crate::mcp::delivery::EmitHandle {
        Box::new(|_, _| {})
    }
}

fn world(browser_on: bool) -> (TestEnv, DaemonContext, Arc<EmitLog>) {
    let env = TestEnv::new(CONTROL_ON);
    let repo = env.dir.path().join("repo-w1");
    init_git_repo(&repo);
    env.ctx
        .with_db(|db| db.create_workspace("W1", "w1", &repo.to_string_lossy()))
        .unwrap();
    env.seed_session("T", "W1", "target");
    let browser = FakeBrowserAgentHost::new();
    browser.set_on("T", browser_on);
    let emits = Arc::new(EmitLog::default());
    let ctx = DaemonContext {
        delivery: emits.clone(),
        ctl: env.ctx.ctl.clone().with_browser(browser),
        ..env.ctx.clone()
    };
    (env, ctx, emits)
}

fn on() -> AgentWorktreesConfig {
    AgentWorktreesConfig {
        enabled: true,
        ..Default::default()
    }
}

fn gate_requested(emits: &EmitLog) -> bool {
    emits
        .events
        .lock()
        .unwrap()
        .iter()
        .any(|event| event == "worktree:request")
}

#[test]
fn a_resume_of_a_session_with_browser_control_waits_in_the_gate() {
    let (env, ctx, emits) = world(true);

    let v = request_session_resume(&ctx, &on(), &CONTROL_ON, "R", "T", None, false);

    assert_eq!(v["status"], "pending");
    assert_eq!(v["auto_approve"], false, "{v}");
    assert!(gate_requested(&emits));
    assert!(env.host.spawned_ids().is_empty());
}

#[test]
fn a_resume_of_a_session_without_browser_control_is_still_approved_at_once() {
    let (env, ctx, emits) = world(false);

    let v = request_session_resume(&ctx, &on(), &CONTROL_ON, "R", "T", None, false);

    assert_eq!(v["auto_approve"], true, "{v}");
    assert!(!gate_requested(&emits));
    assert_eq!(env.host.spawned_ids().len(), 1);
}

#[test]
fn free_mode_approves_a_resume_of_a_session_with_browser_control_at_once() {
    let (_env, ctx, _emits) = world(true);

    let v = request_session_resume(&ctx, &on(), &CONTROL_FREE, "R", "T", None, false);

    assert_eq!(v["auto_approve"], true, "{v}");
}
