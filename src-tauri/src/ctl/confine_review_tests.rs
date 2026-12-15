use std::path::{Path, PathBuf};

use super::*;

fn roots() -> (tempfile::TempDir, PathBuf, ConfinementDirs, Vec<PathBuf>) {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let home = base.join("home");
    let dirs = ConfinementDirs {
        config_dir: home.join(".config/nergal"),
        data_dir: home.join(".local/share/nergal"),
        ipc_dir: base.join("run/nergal"),
        home,
    };
    let ws = base.join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let roots = protected_roots_from(&dirs);
    (dir, ws, dirs, roots)
}

fn resolve(
    state: &(tempfile::TempDir, PathBuf, ConfinementDirs, Vec<PathBuf>),
    rel: &str,
    mode: Mode,
) -> Result<PathBuf, CtlError> {
    resolve_confined_with(&state.3, &state.2, &state.1, rel, mode, None)
}

#[test]
fn nested_agent_config_is_refused_for_writes() {
    let state = roots();
    let ws: &Path = &state.1;
    std::fs::create_dir_all(ws.join(".worktrees/nergal/x")).unwrap();

    for rel in [
        ".worktrees/nergal/x/.claude/settings.json",
        ".worktrees/nergal/x/.codex/config.toml",
        ".worktrees/nergal/x/.agents/skills/a/SKILL.md",
        ".worktrees/nergal/x/CLAUDE.md",
        ".worktrees/nergal/x/AGENTS.md",
        ".worktrees/nergal/x/.mcp.json",
        "docs/CLAUDE.md",
    ] {
        let error = resolve(&state, rel, Mode::Write).expect_err(rel);
        assert_eq!(error.reason, "path_denied", "{rel}: {}", error.message);
    }
}

#[test]
fn a_nested_plans_directory_stays_writable() {
    let state = roots();
    std::fs::create_dir_all(state.1.join(".worktrees/nergal/x/.claude/plans")).unwrap();

    let ok = resolve(
        &state,
        ".worktrees/nergal/x/.claude/plans/p.md",
        Mode::Write,
    );

    assert!(ok.is_ok(), "{ok:?}");
}

#[test]
fn nested_agent_config_stays_readable() {
    let state = roots();
    std::fs::create_dir_all(state.1.join("sub")).unwrap();
    std::fs::write(state.1.join("sub/CLAUDE.md"), "x").unwrap();

    assert!(resolve(&state, "sub/CLAUDE.md", Mode::Read).is_ok());
}

#[test]
fn auto_loaded_instruction_files_are_refused_at_any_depth() {
    let state = roots();

    for rel in [
        "CLAUDE.local.md",
        "AGENTS.override.md",
        "docs/CLAUDE.local.md",
        "packages/app/AGENTS.override.md",
    ] {
        let error = resolve(&state, rel, Mode::Write).expect_err(rel);
        assert_eq!(error.reason, "path_denied", "{rel}: {}", error.message);
        assert!(
            resolve(&state, rel, Mode::Read).is_ok(),
            "{rel} stays readable"
        );
    }
}

#[test]
fn a_similarly_named_file_is_not_an_instruction_file() {
    let state = roots();

    for rel in [
        "notes/CLAUDE.local.md.txt",
        "AGENTS.override.md.bak",
        "my-CLAUDE.local.md",
    ] {
        assert!(resolve(&state, rel, Mode::Write).is_ok(), "{rel}");
    }
}
