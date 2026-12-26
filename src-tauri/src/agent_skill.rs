use std::path::{Path, PathBuf};

pub const MARKER: &str = "<!-- managed by Nergal -->";

pub const SKILL_TEXT: &str = include_str!("../resources/agent-skill/nergal/SKILL.md");

const GUIDE_TEXT: &str = include_str!("../resources/agent-skill/nergal-guide/SKILL.md");

const SKILL_DIR: &str = "nergal";
const GUIDE_DIR: &str = "nergal-guide";
const SKILL_FILE: &str = "SKILL.md";

#[derive(Debug, Clone)]
pub struct SkillTarget {
    pub dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillOutcome {
    Installed,
    Removed,
    Unchanged,
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct SkillTargets {
    pub claude: SkillTarget,
    pub codex: SkillTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillReport {
    pub claude: SkillOutcome,
    pub codex: SkillOutcome,
}

impl SkillOutcome {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Installed => "installed",
            Self::Removed => "removed",
            Self::Unchanged => "unchanged",
            Self::Failed(_) => "failed",
        }
    }
}

impl SkillReport {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "claude": self.claude.label(),
            "codex": self.codex.label(),
        })
    }
}

pub fn resolve_targets(home: &Path, claude_config_dir: Option<&Path>) -> SkillTargets {
    let claude_root = claude_config_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| home.join(".claude"));
    SkillTargets {
        claude: SkillTarget {
            dir: claude_root.join("skills"),
        },
        codex: SkillTarget {
            dir: home.join(".agents").join("skills"),
        },
    }
}

/// `None` when the home directory is unknown; the skill is skipped rather than written to a guess.
pub fn production_targets() -> Option<SkillTargets> {
    let home = dirs::home_dir()?;
    let override_dir = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty());
    Some(resolve_targets(&home, override_dir.as_deref()))
}

pub fn sync(target: &SkillTarget, enabled: bool) -> SkillOutcome {
    sync_skill(target, SKILL_DIR, SKILL_TEXT, enabled)
}

fn sync_skill(target: &SkillTarget, name: &str, skill: &str, enabled: bool) -> SkillOutcome {
    let folder = target.dir.join(name);
    let file = folder.join(SKILL_FILE);
    let existing = match std::fs::read_to_string(&file) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return SkillOutcome::Failed(format!("reading {}: {e}", file.display())),
    };

    match (enabled, existing) {
        (true, Some(text)) if text == skill => SkillOutcome::Unchanged,
        (true, Some(text)) if !text.contains(MARKER) => SkillOutcome::Failed(format!(
            "{} exists and is not managed by Nergal; it was left alone",
            file.display()
        )),
        (true, _) => match crate::atomic_write::write_atomic(&file, skill) {
            Ok(()) => SkillOutcome::Installed,
            Err(e) => SkillOutcome::Failed(format!("{e:#}")),
        },
        (false, Some(text)) if text.contains(MARKER) => {
            if let Err(e) = std::fs::remove_file(&file) {
                return SkillOutcome::Failed(format!("removing {}: {e}", file.display()));
            }
            // Fails when the user keeps other files in the folder, which is the intent.
            let _ = std::fs::remove_dir(&folder);
            SkillOutcome::Removed
        }
        (false, _) => SkillOutcome::Unchanged,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuidePaths {
    pub claude: Option<PathBuf>,
    pub codex: Option<PathBuf>,
}

/// A path is returned only when that file now holds the guide, so no prompt names another text.
pub fn install_guide(targets: &SkillTargets) -> GuidePaths {
    let install = |target: &SkillTarget| match sync_skill(target, GUIDE_DIR, GUIDE_TEXT, true) {
        SkillOutcome::Installed | SkillOutcome::Unchanged => {
            Some(target.dir.join(GUIDE_DIR).join(SKILL_FILE))
        }
        SkillOutcome::Failed(note) => {
            tracing::warn!("guide skill: {note}");
            None
        }
        SkillOutcome::Removed => None,
    };
    GuidePaths {
        claude: install(&targets.claude),
        codex: install(&targets.codex),
    }
}

pub fn sync_both(targets: &SkillTargets, enabled: bool) -> SkillReport {
    SkillReport {
        claude: sync(&targets.claude, enabled),
        codex: sync(&targets.codex, enabled),
    }
}

/// A failure never blocks the switch that triggered it.
pub fn sync_production(enabled: bool) -> Option<SkillReport> {
    let targets = production_targets()?;
    let report = sync_both(&targets, enabled);
    for (agent, outcome) in [("claude", &report.claude), ("codex", &report.codex)] {
        if let SkillOutcome::Failed(note) = outcome {
            tracing::warn!("agent skill for {agent}: {note}");
        }
    }
    Some(report)
}

#[cfg(test)]
#[path = "agent_skill_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "agent_skill_content_tests.rs"]
mod content_tests;

#[cfg(test)]
#[path = "agent_skill_guide_tests.rs"]
mod guide_tests;

#[cfg(test)]
#[path = "agent_skill_transcript_tests.rs"]
mod transcript_tests;
