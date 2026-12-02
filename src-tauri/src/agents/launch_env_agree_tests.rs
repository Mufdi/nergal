use super::{AgentAdapter, SpawnContext};
use crate::agents::codex::CodexAdapter;
use crate::agents::opencode::OpenCodeAdapter;
use crate::agents::pi::PiAdapter;
use std::path::Path;

fn ctx() -> SpawnContext<'static> {
    SpawnContext {
        session_id: "s1",
        cwd: Path::new("/tmp"),
        resume_from: None,
        initial_prompt: None,
        injected_context: None,
        launch_options: None,
        session_name: None,
    }
}

fn assert_agree(adapter: &dyn AgentAdapter) {
    let spec = adapter.spawn(&ctx()).unwrap();
    assert_eq!(spec.env, adapter.launch_env("s1"));
    assert_eq!(
        spec.env.get("NERGAL_SESSION_ID").map(String::as_str),
        Some("s1")
    );
}

#[test]
fn codex_spawn_and_launch_env_agree() {
    if which::which("codex").is_err() {
        return;
    }
    assert_agree(&CodexAdapter::new());
}

#[test]
fn opencode_spawn_and_launch_env_agree() {
    if which::which("opencode").is_err() {
        return;
    }
    assert_agree(&OpenCodeAdapter::new());
}

#[test]
fn pi_spawn_and_launch_env_agree() {
    if which::which("pi").is_err() {
        return;
    }
    assert_agree(&PiAdapter::new());
}

#[test]
fn the_default_launch_env_carries_only_the_session_id() {
    let adapter = PiAdapter::new();
    let env = adapter.launch_env("s1");
    assert_eq!(env.len(), 1);
    assert_eq!(env.get("NERGAL_SESSION_ID").map(String::as_str), Some("s1"));
}
