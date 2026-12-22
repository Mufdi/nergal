use std::path::{Path, PathBuf};

use super::*;

struct Fixture {
    _dir: tempfile::TempDir,
    base: PathBuf,
    dirs: ConfinementDirs,
    roots: Vec<PathBuf>,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let home = base.join("home");
    let dirs = ConfinementDirs {
        config_dir: home.join(".config/nergal"),
        data_dir: home.join(".local/share/nergal"),
        ipc_dir: base.join("run/nergal"),
        home,
    };
    for path in [
        &dirs.config_dir,
        &dirs.data_dir,
        &dirs.ipc_dir,
        &dirs.home.join(".ssh"),
        &dirs.home.join(".claude/plans"),
    ] {
        std::fs::create_dir_all(path).unwrap();
    }
    let roots = protected_roots_from(&dirs);
    Fixture {
        _dir: dir,
        base,
        dirs,
        roots,
    }
}

impl Fixture {
    fn resolve(&self, root: &Path, rel: &str, mode: Mode) -> Result<PathBuf, CtlError> {
        resolve_confined_with(&self.roots, &self.dirs, root, rel, mode, None)
    }

    fn workspace(&self) -> PathBuf {
        let ws = self.base.join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        ws
    }
}

fn denied(result: Result<PathBuf, CtlError>, what: &str) {
    let error = result.expect_err(what);
    assert_eq!(error.reason, "path_denied", "{what}: {}", error.message);
}

fn touch(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "x").unwrap();
}

#[test]
fn a_relative_path_inside_the_root_resolves() {
    let fx = fixture();
    let ws = fx.workspace();
    touch(&ws.join("src/a.rs"));

    let resolved = fx.resolve(&ws, "src/a.rs", Mode::Read).unwrap();

    assert_eq!(resolved, ws.join("src/a.rs"));
}

#[test]
fn a_parent_component_is_denied() {
    let fx = fixture();
    let ws = fx.workspace();

    denied(fx.resolve(&ws, "../outside.txt", Mode::Read), "..");
}

#[test]
fn absolute_path_outside_the_root() {
    let fx = fixture();
    let ws = fx.workspace();
    let outside = fx.base.join("elsewhere.txt");
    touch(&outside);

    denied(
        fx.resolve(&ws, &outside.to_string_lossy(), Mode::Read),
        "outside",
    );
}

#[test]
fn absolute_path_inside_the_root() {
    let fx = fixture();
    let ws = fx.workspace();
    touch(&ws.join("a.txt"));

    let resolved = fx
        .resolve(&ws, &ws.join("a.txt").to_string_lossy(), Mode::Read)
        .unwrap();

    assert_eq!(resolved, ws.join("a.txt"));
}

#[test]
fn symlink_to_the_nergal_config_directory() {
    let fx = fixture();
    let ws = fx.workspace();
    touch(&fx.dirs.config_dir.join("config.json"));
    std::os::unix::fs::symlink(&fx.dirs.config_dir, ws.join("cfg")).unwrap();

    denied(fx.resolve(&ws, "cfg/config.json", Mode::Read), "read");
    denied(fx.resolve(&ws, "cfg/config.json", Mode::Write), "write");
}

#[test]
fn every_protected_root_is_denied() {
    let fx = fixture();
    let home = fx.dirs.home.clone();
    let cases = [
        (".config/nergal/config.json", "config dir"),
        (".local/share/nergal/nergal.db", "data dir"),
        (".claude/settings.json", ".claude"),
        (".codex/config.toml", ".codex"),
        (".config/gh/hosts.yml", ".config"),
        (".ssh/id_ed25519", ".ssh"),
        (".gnupg/pubring.kbx", ".gnupg"),
        (".nergal-active", "sentinel file"),
    ];
    for (rel, what) in cases {
        denied(fx.resolve(&home, rel, Mode::Read), what);
    }
    let ipc_rel = fx
        .dirs
        .ipc_dir
        .strip_prefix(&fx.base)
        .unwrap()
        .join("hook.sock");
    denied(
        fx.resolve(&fx.base, &ipc_rel.to_string_lossy(), Mode::Read),
        "ipc dir",
    );
}

#[test]
fn workspace_is_the_home_directory() {
    let fx = fixture();
    let home = fx.dirs.home.clone();

    denied(
        fx.resolve(&home, ".ssh/authorized_keys", Mode::Write),
        "authorized_keys",
    );
}

#[test]
fn home_rooted_workspace_cannot_plant_a_shell_or_skill_file() {
    let fx = fixture();
    let home = fx.dirs.home.clone();
    for rel in [".bashrc", ".local/bin/git", ".agents/skills/x/SKILL.md"] {
        denied(fx.resolve(&home, rel, Mode::Write), rel);
    }

    let allowed = fx.resolve(&home, "notes/a.md", Mode::Write).unwrap();

    assert_eq!(allowed, home.join("notes/a.md"));
}

#[test]
fn a_root_above_the_home_directory_is_covered() {
    let fx = fixture();

    denied(fx.resolve(&fx.base, "home/.bashrc", Mode::Write), ".bashrc");
}

#[test]
fn a_dot_directory_workspace_is_not_blocked() {
    let fx = fixture();
    let repo = fx.dirs.home.join(".dotfiles/repo");
    std::fs::create_dir_all(&repo).unwrap();

    let resolved = fx.resolve(&repo, "a.txt", Mode::Write).unwrap();

    assert_eq!(resolved, repo.join("a.txt"));
}

#[test]
fn write_inside_git_is_refused() {
    let fx = fixture();
    let ws = fx.workspace();
    std::fs::create_dir_all(ws.join(".git/hooks")).unwrap();
    std::fs::create_dir_all(ws.join("sub/.git")).unwrap();

    for rel in [".git/hooks/pre-commit", ".git/config", "sub/.git/x"] {
        denied(fx.resolve(&ws, rel, Mode::Write), rel);
    }
}

#[test]
fn a_symlink_into_git_is_a_git_write() {
    let fx = fixture();
    let ws = fx.workspace();
    std::fs::create_dir_all(ws.join(".git/hooks")).unwrap();
    std::os::unix::fs::symlink(ws.join(".git/hooks"), ws.join("hooks")).unwrap();

    denied(fx.resolve(&ws, "hooks/pre-commit", Mode::Write), "symlink");
}

#[test]
fn a_workspace_below_a_git_directory_is_not_denied_by_the_git_rule() {
    let fx = fixture();
    let ws = fx.base.join("holder/.git/ws");
    std::fs::create_dir_all(&ws).unwrap();

    let resolved = fx.resolve(&ws, "a.txt", Mode::Write).unwrap();

    assert_eq!(resolved, ws.canonicalize().unwrap().join("a.txt"));
}

#[test]
fn reading_a_file_next_to_git_is_allowed() {
    let fx = fixture();
    let ws = fx.workspace();
    touch(&ws.join(".gitignore"));
    touch(&ws.join(".github/x"));

    fx.resolve(&ws, ".gitignore", Mode::Read).unwrap();
    fx.resolve(&ws, ".github/x", Mode::Read).unwrap();
}

#[test]
fn non_protected_sibling_of_a_protected_name() {
    let fx = fixture();
    let home = fx.dirs.home.clone();
    touch(&home.join(".config-backup/a.txt"));

    let resolved = fx
        .resolve(&home, ".config-backup/a.txt", Mode::Read)
        .unwrap();

    assert_eq!(resolved, home.join(".config-backup/a.txt"));
}

#[test]
fn protected_root_reached_through_a_relative_symlink() {
    let fx = fixture();
    let ws = fx.dirs.home.join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    touch(&fx.dirs.home.join(".ssh/id_ed25519"));
    std::os::unix::fs::symlink("../.ssh", ws.join("link")).unwrap();

    denied(
        fx.resolve(&ws, "link/id_ed25519", Mode::Read),
        "relative symlink",
    );
}

#[test]
fn a_not_yet_existing_file_in_an_existing_directory_resolves() {
    let fx = fixture();
    let ws = fx.workspace();
    std::fs::create_dir_all(ws.join("docs")).unwrap();

    let resolved = fx.resolve(&ws, "docs/new.md", Mode::Write).unwrap();

    assert_eq!(resolved, ws.join("docs/new.md"));
}

#[test]
fn project_local_agent_config_is_refused_for_writes() {
    let fx = fixture();
    let ws = fx.workspace();
    for rel in [
        ".claude/settings.json",
        ".claude/settings.local.json",
        ".mcp.json",
        ".codex/config.toml",
        ".agents/skills/x/SKILL.md",
        "AGENTS.md",
        "CLAUDE.md",
    ] {
        denied(fx.resolve(&ws, rel, Mode::Write), rel);
    }
    touch(&ws.join("CLAUDE.md"));

    fx.resolve(&ws, ".claude/plans/p.md", Mode::Write).unwrap();
    fx.resolve(&ws, "CLAUDE.md", Mode::Read).unwrap();
}

#[test]
fn a_home_global_plans_directory_loads() {
    let fx = fixture();
    let plans = fx.dirs.home.join(".claude/plans");
    touch(&plans.join("p.md"));

    let loaded = resolve_confined_with(
        &fx.roots,
        &fx.dirs,
        &plans,
        "p.md",
        Mode::Read,
        Some(&plans),
    )
    .unwrap();
    assert_eq!(loaded, plans.join("p.md"));

    let claude = fx.dirs.home.join(".claude");
    touch(&claude.join("settings.json"));
    let sibling = resolve_confined_with(
        &fx.roots,
        &fx.dirs,
        &claude,
        "settings.json",
        Mode::Read,
        Some(&plans),
    );
    denied(sibling, "settings next to the plans directory");
}

#[test]
fn protected_roots_wrapper_covers_the_real_directories() {
    let from_process = protected_roots_from(&ConfinementDirs::from_process());

    let roots = protected_roots();

    assert!(!roots.is_empty());
    for root in &from_process {
        assert!(roots.contains(root), "{}", root.display());
    }
}

#[test]
fn an_unresolved_directory_does_not_deny_every_path() {
    let fx = fixture();
    let ws = fx.workspace();
    touch(&ws.join("src/a.rs"));
    let dirs = ConfinementDirs {
        ipc_dir: PathBuf::new(),
        ..fx.dirs.clone()
    };
    let roots = protected_roots_from(&dirs);

    let resolved = resolve_confined_with(&roots, &dirs, &ws, "src/a.rs", Mode::Read, None).unwrap();

    assert_eq!(resolved, ws.join("src/a.rs"));
}
