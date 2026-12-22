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

fn save_case(
    root: &Path,
    requested: &str,
    expected: Option<&str>,
    loaded: Option<&Path>,
    case: &str,
    failures: &mut Vec<String>,
) {
    let before = tree(root);

    let result = save_if_unchanged(root, requested, "PLANTED", expected, loaded);

    if result.is_ok() {
        failures.push(format!("{case}: not refused, {result:?}"));
    }
    if tree(root) != before {
        failures.push(format!("{case}: the tree changed"));
    }
}

fn report(failures: Vec<String>) {
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

fn loaded_target(root: &Path, requested: &str) -> PathBuf {
    let loaded = save_target(root, requested);
    assert!(loaded.is_ok(), "{requested}: {loaded:?}");
    loaded.unwrap_or_default()
}

#[test]
fn a_plain_file_replaced_by_a_link_into_git_or_agent_configuration_is_refused() {
    let mut failures = Vec::new();

    for target in PROTECTED {
        let nested = target.contains('/');
        for shape in SHAPES
            .into_iter()
            .filter(|shape| nested || *shape != Shape::Folder)
        {
            for live in [true, false] {
                for expected in [Some("H"), None] {
                    for remembered in [true, false] {
                        let (_dir, root) = base();
                        put(&root, target, live.then_some("H"));
                        let requested = link(&root, target, shape);
                        let plain = root.join(&requested);
                        let loaded = remembered.then_some(plain.as_path());

                        let case = format!(
                            "{target} {shape:?} live={live} expected={expected:?} remembered={remembered}"
                        );
                        save_case(&root, &requested, expected, loaded, &case, &mut failures);
                    }
                }
            }
        }
    }

    report(failures);
}

#[test]
fn a_change_from_one_protected_file_to_another_is_refused() {
    let cases = [
        ("AGENTS.md", "AGENTS.md"),
        ("CLAUDE.md", "AGENTS.md"),
        ("CLAUDE.md", "CLAUDE.md"),
    ];
    let mut failures = Vec::new();

    for (requested, loaded) in cases {
        for live in [true, false] {
            let (_dir, root) = base();
            put(&root, ".codex/config.toml", live.then_some("H"));
            symlink(".codex/config.toml", root.join(requested)).unwrap();

            let case = format!("{requested} loaded={loaded} live={live}");
            let loaded = root.join(loaded);
            save_case(
                &root,
                requested,
                Some("H"),
                Some(&loaded),
                &case,
                &mut failures,
            );
        }
    }

    report(failures);
}

#[test]
fn a_link_that_was_there_when_the_tab_read_it_is_saved() {
    let cases = [
        ("CLAUDE.md", "AGENTS.md", "AGENTS.md", "CLAUDE.md"),
        ("GEMINI.md", "AGENTS.md", "AGENTS.md", "GEMINI.md"),
        (
            ".windsurf/skills/x/SKILL.md",
            "../../../.claude/skills/x/SKILL.md",
            ".claude/skills/x/SKILL.md",
            ".windsurf/skills/x/SKILL.md",
        ),
        (
            ".windsurf/skills",
            "../.claude/skills",
            ".claude/skills/x/SKILL.md",
            ".windsurf/skills/x/SKILL.md",
        ),
    ];

    for (link_at, points_to, real, requested) in cases {
        let (_dir, root) = base();
        put(&root, real, Some("x"));
        put(&root, link_at, None);
        symlink(points_to, root.join(link_at)).unwrap();
        let loaded = loaded_target(&root, requested);
        assert_eq!(loaded, root.join(real), "{link_at}");

        let outcome = save_if_unchanged(&root, requested, "new", Some("x"), Some(&loaded));

        assert_eq!(outcome, Ok(SaveOutcome::Written), "{link_at}");
        assert_eq!(
            std::fs::read(root.join(real)).ok(),
            Some(b"new".to_vec()),
            "{link_at}"
        );
        assert_eq!(
            std::fs::read_link(root.join(link_at)).ok(),
            Some(PathBuf::from(points_to)),
            "{link_at}"
        );
    }
}

#[test]
fn a_link_replaced_by_a_plain_file_at_the_same_path_is_saved() {
    let (_dir, root) = base();
    put(&root, "AGENTS.md", Some("x"));
    symlink("AGENTS.md", root.join("CLAUDE.md")).unwrap();
    let loaded = loaded_target(&root, "CLAUDE.md");
    assert_eq!(loaded, root.join("AGENTS.md"));
    std::fs::remove_file(root.join("CLAUDE.md")).unwrap();
    put(&root, "CLAUDE.md", Some("x"));

    let outcome = save_if_unchanged(&root, "CLAUDE.md", "new", Some("x"), Some(&loaded));

    assert_eq!(outcome, Ok(SaveOutcome::Written));
    assert_eq!(
        std::fs::read(root.join("CLAUDE.md")).ok(),
        Some(b"new".to_vec())
    );
    assert_eq!(
        std::fs::read(root.join("AGENTS.md")).ok(),
        Some(b"x".to_vec())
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

                let outcome =
                    save_if_unchanged(&root, &requested, "new", live.then_some("x"), None);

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
}

#[test]
fn a_session_root_reached_through_a_link_is_not_a_change_of_file() {
    let (_dir, top) = base();
    put(&top, "real/AGENTS.md", Some("x"));
    symlink("real", top.join("project")).unwrap();

    let outcome = save_if_unchanged(&top.join("project"), "AGENTS.md", "new", Some("x"), None);

    assert_eq!(outcome, Ok(SaveOutcome::Written));
    assert_eq!(
        std::fs::read(top.join("real/AGENTS.md")).ok(),
        Some(b"new".to_vec())
    );
}

#[test]
fn an_ordinary_link_that_changed_to_another_source_file_is_saved() {
    let (_dir, root) = base();
    put(&root, "src/real.ts", Some("A"));
    put(&root, "src/other.ts", Some("A"));
    symlink("src/real.ts", root.join("tool.sh")).unwrap();
    let loaded = loaded_target(&root, "tool.sh");
    std::fs::remove_file(root.join("tool.sh")).unwrap();
    symlink("src/other.ts", root.join("tool.sh")).unwrap();

    let outcome = save_if_unchanged(&root, "tool.sh", "new", Some("A"), Some(&loaded));

    assert_eq!(outcome, Ok(SaveOutcome::Written));
    assert_eq!(
        std::fs::read(root.join("src/other.ts")).ok(),
        Some(b"new".to_vec())
    );
    assert_eq!(
        std::fs::read(root.join("src/real.ts")).ok(),
        Some(b"A".to_vec())
    );
}

#[test]
fn the_save_target_is_the_file_a_save_would_write() {
    let (_dir, top) = base();
    let root = top.join("project");
    put(&root, "src/real.ts", Some("A"));
    put(&top, "outside.ts", Some("A"));
    symlink("src/real.ts", root.join("link.ts")).unwrap();
    symlink("hop.ts", root.join("chain.ts")).unwrap();
    symlink("src/real.ts", root.join("hop.ts")).unwrap();
    symlink("src/later.ts", root.join("dangling.ts")).unwrap();
    symlink("../outside.ts", root.join("escape.ts")).unwrap();
    let before = tree(&top);

    let cases = [
        ("plain file", "src/real.ts", Some("src/real.ts")),
        ("link", "link.ts", Some("src/real.ts")),
        ("chain", "chain.ts", Some("src/real.ts")),
        ("dangling link inside", "dangling.ts", Some("src/later.ts")),
        ("deleted file", "src/gone.ts", Some("src/gone.ts")),
        ("path outside", "../outside.ts", None),
        ("link to outside", "escape.ts", None),
    ];
    let mut failures = Vec::new();
    for (case, requested, expected) in cases {
        let answer = save_target(&root, requested);
        let right = match expected {
            Some(path) => answer == Ok(root.join(path)),
            None => answer.is_err(),
        };
        if !right {
            failures.push(format!("{case}: {answer:?}"));
        }
    }
    if tree(&top) != before {
        failures.push("the tree changed".to_string());
    }

    report(failures);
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

                let outcome = save_if_unchanged(&root, &requested, "new", Some("A"), None);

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
