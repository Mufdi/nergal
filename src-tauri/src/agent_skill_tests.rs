use std::path::Path;

use super::{
    MARKER, SKILL_TEXT, SkillOutcome, SkillReport, SkillTarget, SkillTargets, resolve_targets,
    sync, sync_both,
};

fn target(root: &Path, name: &str) -> SkillTarget {
    SkillTarget {
        dir: root.join(name),
    }
}

fn targets(root: &Path) -> SkillTargets {
    SkillTargets {
        claude: target(root, "claude-skills"),
        codex: target(root, "codex-skills"),
    }
}

fn skill_file(target: &SkillTarget) -> std::path::PathBuf {
    target.dir.join("nergal").join("SKILL.md")
}

#[test]
fn install_on_enable() {
    let tmp = tempfile::tempdir().unwrap();
    let t = targets(tmp.path());

    let report = sync_both(&t, true);

    assert_eq!(
        report,
        SkillReport {
            claude: SkillOutcome::Installed,
            codex: SkillOutcome::Installed
        }
    );
    for target in [&t.claude, &t.codex] {
        let text = std::fs::read_to_string(skill_file(target)).unwrap();
        assert!(text.starts_with("---\n"), "{text}");
        let front = text.split("---").nth(1).unwrap();
        assert!(
            front.contains("name:") && front.contains("description:"),
            "{front}"
        );
        let after_front = text.splitn(3, "---").nth(2).unwrap();
        assert_eq!(
            after_front.lines().find(|l| !l.trim().is_empty()),
            Some(MARKER)
        );
    }
}

#[test]
fn a_second_enable_writes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let t = target(tmp.path(), "skills");
    sync(&t, true);

    assert_eq!(sync(&t, true), SkillOutcome::Unchanged);
}

#[test]
fn a_stale_marked_file_is_rewritten() {
    let tmp = tempfile::tempdir().unwrap();
    let t = target(tmp.path(), "skills");
    std::fs::create_dir_all(t.dir.join("nergal")).unwrap();
    std::fs::write(
        skill_file(&t),
        format!("---\nname: nergal\n---\n{MARKER}\nold text\n"),
    )
    .unwrap();

    let outcome = sync(&t, true);

    assert_eq!(outcome, SkillOutcome::Installed);
    assert_eq!(std::fs::read_to_string(skill_file(&t)).unwrap(), SKILL_TEXT);
}

#[test]
fn remove_on_disable() {
    let tmp = tempfile::tempdir().unwrap();
    let t = targets(tmp.path());
    sync_both(&t, true);

    let report = sync_both(&t, false);

    assert_eq!(report.claude, SkillOutcome::Removed);
    assert_eq!(report.codex, SkillOutcome::Removed);
    for target in [&t.claude, &t.codex] {
        assert!(!skill_file(target).exists());
        assert!(
            !target.dir.join("nergal").exists(),
            "empty folder left behind"
        );
    }
}

#[test]
fn disabling_when_nothing_is_installed_is_unchanged() {
    let tmp = tempfile::tempdir().unwrap();

    assert_eq!(
        sync(&target(tmp.path(), "skills"), false),
        SkillOutcome::Unchanged
    );
}

#[test]
fn a_file_the_user_wrote_is_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let t = target(tmp.path(), "skills");
    std::fs::create_dir_all(t.dir.join("nergal")).unwrap();
    let mine = "---\nname: nergal\ndescription: mine\n---\nwritten by the user\n";
    std::fs::write(skill_file(&t), mine).unwrap();

    let off = sync(&t, false);
    let on = sync(&t, true);

    assert!(
        matches!(on, SkillOutcome::Failed(ref note) if !note.is_empty()),
        "{on:?}"
    );
    assert!(
        matches!(off, SkillOutcome::Unchanged | SkillOutcome::Failed(_)),
        "{off:?}"
    );
    assert_eq!(std::fs::read_to_string(skill_file(&t)).unwrap(), mine);
}

#[test]
fn removal_leaves_other_files_of_the_folder_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let t = target(tmp.path(), "skills");
    sync(&t, true);
    std::fs::write(t.dir.join("nergal").join("notes.md"), "keep").unwrap();

    sync(&t, false);

    assert!(!skill_file(&t).exists());
    assert_eq!(
        std::fs::read_to_string(t.dir.join("nergal").join("notes.md")).unwrap(),
        "keep"
    );
}

#[test]
fn one_directory_fails() {
    let tmp = tempfile::tempdir().unwrap();
    let blocker = tmp.path().join("codex-skills");
    std::fs::write(&blocker, "a file where the directory should be").unwrap();
    let t = targets(tmp.path());

    let report = sync_both(&t, true);

    assert_eq!(report.claude, SkillOutcome::Installed);
    assert!(
        matches!(report.codex, SkillOutcome::Failed(_)),
        "{:?}",
        report.codex
    );
    assert!(skill_file(&t.claude).exists());
}

#[test]
fn codex_gets_the_skill_too() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let t = resolve_targets(&home, None);

    sync_both(&t, true);

    assert_eq!(
        std::fs::read_to_string(home.join(".agents/skills/nergal/SKILL.md")).unwrap(),
        SKILL_TEXT
    );
    assert_eq!(
        std::fs::read_to_string(home.join(".claude/skills/nergal/SKILL.md")).unwrap(),
        SKILL_TEXT
    );
}

#[test]
fn the_claude_directory_follows_the_config_dir_override() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let override_dir = tmp.path().join("claude-alt");

    let default = resolve_targets(&home, None);
    let overridden = resolve_targets(&home, Some(&override_dir));

    assert_eq!(default.claude.dir, home.join(".claude").join("skills"));
    assert_eq!(overridden.claude.dir, override_dir.join("skills"));
    assert_eq!(default.codex.dir, home.join(".agents").join("skills"));
    assert_eq!(overridden.codex.dir, home.join(".agents").join("skills"));
}

#[test]
fn startup_removes_a_stale_skill() {
    let tmp = tempfile::tempdir().unwrap();
    let t = targets(tmp.path());
    std::fs::create_dir_all(t.claude.dir.join("nergal")).unwrap();
    std::fs::write(
        skill_file(&t.claude),
        format!("---\nname: nergal\n---\n{MARKER}\nold\n"),
    )
    .unwrap();

    let report = sync_both(&t, false);

    assert_eq!(report.claude, SkillOutcome::Removed);
    assert!(!skill_file(&t.claude).exists());
}

#[test]
fn startup_reconcile_installs_when_on_and_removes_a_stale_marked_file_when_off() {
    let tmp = tempfile::tempdir().unwrap();
    let t = targets(tmp.path());

    let installed = sync_both(&t, true);
    let removed = sync_both(&t, false);

    assert_eq!(installed.claude, SkillOutcome::Installed);
    assert_eq!(removed.claude, SkillOutcome::Removed);
    assert!(!skill_file(&t.claude).exists());
}

#[test]
fn skill_text_is_current() {
    assert!(SKILL_TEXT.starts_with("---\n"));
    assert!(SKILL_TEXT.contains(MARKER));
    assert!(SKILL_TEXT.contains("nergal ctl help --json"));
    for tool in ["`ctl`", "`ctl_help`"] {
        assert!(SKILL_TEXT.contains(tool), "{tool}");
    }
    for code in ["0", "1", "2", "3", "4"] {
        assert!(
            SKILL_TEXT.contains(&format!("{code} ")) || SKILL_TEXT.contains(&format!("`{code}`")),
            "exit code {code}"
        );
    }
    let lower = SKILL_TEXT.to_lowercase();
    assert!(lower.contains("codex") && lower.contains("sandbox"));
    assert!(lower.contains("--timeout"));
    assert!(
        !SKILL_TEXT.contains(&format!("/{}/", "home")),
        "no absolute home path"
    );
}

#[test]
fn the_skill_does_not_copy_the_command_list() {
    let named = crate::ctl::registry::registry()
        .iter()
        .filter(|spec| SKILL_TEXT.contains(&format!("`{}`", spec.name)))
        .count();

    assert!(
        named <= 12,
        "{named} registry commands are named; the list belongs to `nergal ctl help --json`"
    );
}
