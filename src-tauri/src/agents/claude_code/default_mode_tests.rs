use super::*;
use std::ffi::OsStr;
use std::path::Path;

struct Layers {
    _root: tempfile::TempDir,
    managed: PathBuf,
    local: PathBuf,
    project: PathBuf,
    user: PathBuf,
}

impl Layers {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let path = |name: &str| root.path().join(name);
        Self {
            managed: path("managed.json"),
            local: path("local.json"),
            project: path("project.json"),
            user: path("user.json"),
            _root: root,
        }
    }

    fn ordered(&self) -> Vec<PathBuf> {
        vec![
            self.managed.clone(),
            self.local.clone(),
            self.project.clone(),
            self.user.clone(),
        ]
    }

    fn mode(&self) -> ConfiguredMode {
        first_default_mode(&self.ordered())
    }
}

fn write(path: &Path, body: &str) {
    std::fs::write(path, body).unwrap();
}

fn with_mode(mode: &str) -> String {
    format!(r#"{{"permissions":{{"defaultMode":"{mode}"}}}}"#)
}

#[test]
fn no_layer_that_sets_the_mode_leaves_it_unset() {
    let layers = Layers::new();
    write(&layers.user, r#"{"permissions":{"allow":["Bash(ls)"]}}"#);

    assert_eq!(layers.mode(), ConfiguredMode::Unset);
}

#[test]
fn the_user_layer_alone_decides_when_nothing_overrides_it() {
    let layers = Layers::new();
    write(&layers.user, &with_mode("auto"));

    assert_eq!(layers.mode(), ConfiguredMode::Set("auto".into()));
}

#[test]
fn a_more_specific_layer_wins_over_the_user_layer() {
    let layers = Layers::new();
    write(&layers.user, &with_mode("auto"));
    write(&layers.project, &with_mode("acceptEdits"));
    write(&layers.local, &with_mode("plan"));

    assert_eq!(layers.mode(), ConfiguredMode::Set("plan".into()));
}

#[test]
fn managed_settings_win_over_every_other_layer() {
    let layers = Layers::new();
    write(&layers.local, &with_mode("bypassPermissions"));
    write(&layers.managed, &with_mode("default"));

    assert_eq!(layers.mode(), ConfiguredMode::Set("default".into()));
}

#[test]
fn a_layer_that_does_not_parse_ahead_of_the_mode_is_unreadable() {
    let layers = Layers::new();
    write(&layers.user, &with_mode("default"));
    write(&layers.project, "{ not json");

    assert_eq!(layers.mode(), ConfiguredMode::Unreadable);
}

#[test]
fn a_broken_layer_behind_the_deciding_one_does_not_matter() {
    let layers = Layers::new();
    write(&layers.local, &with_mode("acceptEdits"));
    write(&layers.user, "{ not json");

    assert_eq!(layers.mode(), ConfiguredMode::Set("acceptEdits".into()));
}

#[test]
fn a_mode_that_is_not_a_string_is_unreadable() {
    let layers = Layers::new();
    write(&layers.user, r#"{"permissions":{"defaultMode":true}}"#);

    assert_eq!(layers.mode(), ConfiguredMode::Unreadable);
}

#[test]
fn only_the_modes_without_prompts_and_the_unknown_skip_approval() {
    for mode in ["auto", "bypassPermissions"] {
        assert!(ConfiguredMode::Set(mode.into()).skips_approval(), "{mode}");
    }
    for mode in ["default", "plan", "acceptEdits", "dontAsk"] {
        assert!(!ConfiguredMode::Set(mode.into()).skips_approval(), "{mode}");
    }
    assert!(!ConfiguredMode::Unset.skips_approval());
    assert!(ConfiguredMode::Unreadable.skips_approval());
}

#[test]
fn the_layers_go_from_managed_to_the_user_file() {
    let home = Path::new("/h");
    let cwd = Path::new("/p");
    let managed = Path::new("/m/managed-settings.json");

    assert_eq!(
        settings_layers(cwd, Some(home), Some(managed)),
        vec![
            managed.to_path_buf(),
            cwd.join(".claude/settings.local.json"),
            cwd.join(".claude/settings.json"),
            home.join(".claude/settings.json"),
        ]
    );
    assert_eq!(settings_layers(cwd, None, None).len(), 2);
}

fn settings_dir(parent: &Path, name: &str, body: &str) -> PathBuf {
    let dir = parent.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    write(&dir.join("settings.json"), body);
    dir
}

fn local_layer(cwd: &Path, body: &str) {
    let claude = cwd.join(".claude");
    std::fs::create_dir_all(&claude).unwrap();
    write(&claude.join("settings.local.json"), body);
}

#[test]
fn claude_config_directory_holds_the_user_layer() {
    let home = Path::new("/h");

    assert_eq!(
        user_config_dir(Some(OsStr::new("/cfg")), Some(home)),
        Some(PathBuf::from("/cfg"))
    );
    for unset in [None, Some(OsStr::new(""))] {
        assert_eq!(
            user_config_dir(unset, Some(home)),
            Some(home.join(".claude"))
        );
    }
    assert_eq!(user_config_dir(None, None), None);
}

#[test]
fn the_user_layer_comes_from_the_config_directory_not_the_home_one() {
    let root = tempfile::tempdir().unwrap();
    let cwd = root.path().join("repo");
    std::fs::create_dir_all(&cwd).unwrap();
    let config = settings_dir(root.path(), "cfg", &with_mode("auto"));

    assert_eq!(
        default_mode_without_local_at(&cwd, Some(&config), None),
        ConfiguredMode::Set("auto".into())
    );
}

#[test]
fn the_reader_for_a_new_worktree_skips_the_local_layer() {
    let root = tempfile::tempdir().unwrap();
    let cwd = root.path().join("repo");
    local_layer(&cwd, &with_mode("plan"));
    let config = settings_dir(root.path(), "cfg", &with_mode("acceptEdits"));

    assert_eq!(
        default_mode_without_local_at(&cwd, Some(&config), None),
        ConfiguredMode::Set("acceptEdits".into())
    );
}
