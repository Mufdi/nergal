use std::path::{Path, PathBuf};

use super::{MARKER, SkillTarget, install_guide, resolve_targets, sync_both};

fn guide_file(target: &SkillTarget) -> PathBuf {
    target.dir.join("nergal-guide").join("SKILL.md")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("reading {}: {e}", path.display()))
}

#[test]
fn the_guide_installs_while_agent_control_is_off() {
    let home = tempfile::tempdir().unwrap();
    let targets = resolve_targets(home.path(), None);

    let paths = install_guide(&targets);
    sync_both(&targets, false);

    assert_eq!(paths.claude, Some(guide_file(&targets.claude)));
    assert_eq!(paths.codex, Some(guide_file(&targets.codex)));
    for target in [&targets.claude, &targets.codex] {
        let text = read(&guide_file(target));
        assert!(text.contains(MARKER), "{text}");
        assert!(
            text.contains("Never turn on agent control or free mode"),
            "{text}"
        );
    }
}

#[test]
fn a_user_file_is_left_alone() {
    let home = tempfile::tempdir().unwrap();
    let targets = resolve_targets(home.path(), None);
    let claude = guide_file(&targets.claude);
    std::fs::create_dir_all(claude.parent().unwrap()).unwrap();
    std::fs::write(&claude, "mine").unwrap();

    let paths = install_guide(&targets);

    assert_eq!(read(&claude), "mine");
    assert_eq!(paths.claude, None);
    assert_eq!(paths.codex, Some(guide_file(&targets.codex)));
}
