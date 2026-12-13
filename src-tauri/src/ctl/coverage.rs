#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coverage {
    Covered(&'static str),
    Pending(&'static str),
    NotAgentFacing(&'static str),
    Frozen,
}

pub const TAURI_COMMANDS: &[(&str, Coverage)] = &[];

pub const SHORTCUT_ACTIONS: &[(&str, Coverage)] = &[];

#[allow(dead_code)]
pub(crate) fn parse_handler_names(_src: &str) -> Vec<String> {
    unimplemented!("agent-control-foundation 13.2: tokenize the generate_handler block")
}

#[cfg(test)]
#[path = "coverage_tests.rs"]
mod tests;
