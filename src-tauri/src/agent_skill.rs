use std::path::{Path, PathBuf};

pub const MARKER: &str = "<!-- managed by Nergal -->";

#[allow(dead_code)]
pub const SKILL_TEXT: &str = include_str!("../resources/agent-skill/nergal/SKILL.md");

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct SkillTarget {
    pub dir: PathBuf,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillOutcome {
    Installed,
    Removed,
    Unchanged,
    Failed(String),
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct SkillTargets {
    pub claude: SkillTarget,
    pub codex: SkillTarget,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillReport {
    pub claude: SkillOutcome,
    pub codex: SkillOutcome,
}

#[allow(dead_code)]
pub fn resolve_targets(_home: &Path, _claude_config_dir: Option<&Path>) -> SkillTargets {
    unimplemented!("resolve_targets")
}

#[allow(dead_code)]
pub fn sync(_target: &SkillTarget, _enabled: bool) -> SkillOutcome {
    unimplemented!("sync")
}

#[allow(dead_code)]
pub fn sync_both(_targets: &SkillTargets, _enabled: bool) -> SkillReport {
    unimplemented!("sync_both")
}

#[cfg(test)]
#[path = "agent_skill_tests.rs"]
mod tests;
