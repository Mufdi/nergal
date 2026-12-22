use std::collections::BTreeMap;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use super::*;

const PROTECTED: [&str; 12] = [
    ".git/hooks/pre-commit",
    ".git/config",
    "sub/.git/config",
    ".claude/settings.json",
    ".codex/config.toml",
    ".agents/skills/demo/SKILL.md",
    "AGENTS.md",
    "AGENTS.override.md",
    "CLAUDE.md",
    "CLAUDE.local.md",
    ".mcp.json",
    "sub/CLAUDE.md",
];

const ORDINARY: [&str; 4] = [
    "src/real.ts",
    ".gitignore",
    ".github/workflows/ci.yml",
    ".claude/plans/plan.md",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Relative,
    Absolute,
    Chain,
    Folder,
}

const SHAPES: [Shape; 4] = [
    Shape::Relative,
    Shape::Absolute,
    Shape::Chain,
    Shape::Folder,
];

#[derive(Debug, PartialEq, Eq)]
enum Entry {
    Folder,
    File(Vec<u8>),
    Link(PathBuf),
}

fn base() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    (dir, base)
}

fn put(root: &Path, path: &str, content: Option<&str>) {
    let file = root.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    if let Some(content) = content {
        std::fs::write(file, content).unwrap();
    }
}

/// Links `target` and returns the path to request, which never names the target itself.
fn link(root: &Path, target: &str, shape: Shape) -> String {
    match shape {
        Shape::Relative => symlink(target, root.join("tool.sh")).unwrap(),
        Shape::Absolute => symlink(root.join(target), root.join("tool.sh")).unwrap(),
        Shape::Chain => {
            symlink("hop.sh", root.join("tool.sh")).unwrap();
            symlink(target, root.join("hop.sh")).unwrap();
        }
        Shape::Folder => {
            let target = Path::new(target);
            symlink(target.parent().unwrap(), root.join("linked")).unwrap();
            let leaf = target.file_name().unwrap().to_str().unwrap();
            return format!("linked/{leaf}");
        }
    }
    "tool.sh".to_string()
}

/// A linked folder keeps the file name, so a file protected by its name alone is still requested
/// as itself through one.
fn applies(target: &str, shape: Shape) -> bool {
    let folder = Path::new(target).parent().unwrap();
    shape != Shape::Folder
        || folder.components().any(|part| {
            [".git", ".claude", ".codex", ".agents"]
                .iter()
                .any(|name| part.as_os_str() == *name)
        })
}

fn tree(root: &Path) -> BTreeMap<PathBuf, Entry> {
    let mut found = BTreeMap::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for item in std::fs::read_dir(folder).unwrap() {
            let path = item.unwrap().path();
            let kind = std::fs::symlink_metadata(&path).unwrap().file_type();
            let entry = if kind.is_symlink() {
                Entry::Link(std::fs::read_link(&path).unwrap())
            } else if kind.is_dir() {
                folders.push(path.clone());
                Entry::Folder
            } else {
                Entry::File(std::fs::read(&path).unwrap())
            };
            found.insert(path.strip_prefix(root).unwrap().to_path_buf(), entry);
        }
    }
    found
}

#[test]
fn a_link_into_git_or_agent_configuration_is_refused() {
    let mut failures = Vec::new();

    for target in PROTECTED {
        for shape in SHAPES.into_iter().filter(|shape| applies(target, *shape)) {
            for live in [true, false] {
                for expected in [Some("H"), None] {
                    let (_dir, root) = base();
                    put(&root, target, live.then_some("H"));
                    let requested = link(&root, target, shape);
                    let before = tree(&root);

                    let result = save_if_unchanged(&root, &requested, "PLANTED", expected);

                    let case = format!("{target} {shape:?} live={live} expected={expected:?}");
                    if result.is_ok() {
                        failures.push(format!("{case}: not refused, {result:?}"));
                    }
                    if tree(&root) != before {
                        failures.push(format!("{case}: the tree changed"));
                    }
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn a_protected_file_opened_as_itself_is_saved() {
    for target in PROTECTED {
        for absolute in [false, true] {
            for live in [true, false] {
                let (_dir, root) = base();
                put(&root, target, live.then_some("x"));
                let requested = if absolute {
                    root.join(target).to_string_lossy().into_owned()
                } else {
                    target.to_string()
                };

                let outcome = save_if_unchanged(&root, &requested, "new", live.then_some("x"));

                let case = format!("{target} absolute={absolute} live={live}");
                assert_eq!(outcome, Ok(SaveOutcome::Written), "{case}");
                assert_eq!(
                    std::fs::read(root.join(target)).ok(),
                    Some(b"new".to_vec()),
                    "{case}"
                );
            }
        }
    }

    let (_dir, root) = base();
    put(&root, "AGENTS.md", Some("x"));
    symlink("AGENTS.md", root.join("CLAUDE.md")).unwrap();

    let outcome = save_if_unchanged(&root, "CLAUDE.md", "new", Some("x"));

    assert_eq!(outcome, Ok(SaveOutcome::Written));
    assert_eq!(
        std::fs::read(root.join("AGENTS.md")).ok(),
        Some(b"new".to_vec())
    );
    assert_eq!(
        std::fs::read_link(root.join("CLAUDE.md")).ok(),
        Some(PathBuf::from("AGENTS.md"))
    );
}

#[test]
fn an_ordinary_link_between_two_source_files_is_saved() {
    // Worktrees live below `.claude/`: only the part of the path inside the root counts.
    for place in ["project", ".claude/worktrees/project"] {
        for target in ORDINARY {
            let nested = target.contains('/');
            for shape in SHAPES
                .into_iter()
                .filter(|shape| nested || *shape != Shape::Folder)
            {
                let (_dir, top) = base();
                let root = top.join(place);
                put(&root, target, Some("A"));
                let requested = link(&root, target, shape);

                let outcome = save_if_unchanged(&root, &requested, "new", Some("A"));

                let case = format!("{place} {target} {shape:?}");
                assert_eq!(outcome, Ok(SaveOutcome::Written), "{case}");
                assert_eq!(
                    std::fs::read(root.join(target)).ok(),
                    Some(b"new".to_vec()),
                    "{case}"
                );
            }
        }
    }
}
