use serde_json::Value;

use crate::config::AgentControlConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Executor {
    Backend,
    Frontend,
}

#[derive(Clone, Copy)]
pub enum DestructiveRule {
    Always,
    Never,
    Depends {
        when: &'static str,
        predicate: fn(&Value, &AgentControlConfig) -> bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precheck {
    CreateWorktree,
}

pub struct CommandSpec {
    pub name: &'static str,
    pub summary: &'static str,
    pub args_schema: fn() -> Value,
    pub destructive: DestructiveRule,
    pub read_only: bool,
    pub executor: Executor,
    pub timeout_secs: u64,
    pub public: bool,
    pub precheck: Option<Precheck>,
}

pub fn registry() -> &'static [CommandSpec] {
    &[]
}

pub fn find(name: &str) -> Option<&'static CommandSpec> {
    registry().iter().find(|spec| spec.name == name)
}

pub fn help_json(_status: Option<AgentControlConfig>, _app_running: bool) -> Value {
    unimplemented!(
        "agent-control-foundation 3.7: {{app_running, agent_control, commands}} from the registry"
    )
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
