use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::scratchpad::check_scratchpad_root;
use crate::ctl::commands::git_files_support::{FREE, ON, caller, reason};
use crate::ctl::confine::ConfinementDirs;
use crate::ctl::fake_host::{ConfirmStep, read_config};
use crate::ctl::host::ConfirmOutcome;

use super::support::Ig;

struct Home {
    _dir: tempfile::TempDir,
    root: PathBuf,
    dirs: ConfinementDirs,
}

fn home() -> Home {
    let dir = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(dir.path()).unwrap();
    let home = root.join("home");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    std::fs::create_dir_all(home.join(".codex")).unwrap();
    std::fs::create_dir_all(home.join("notes")).unwrap();
    let dirs = ConfinementDirs {
        home: home.clone(),
        config_dir: home.join(".config").join("nergal"),
        data_dir: home.join(".local").join("share").join("nergal"),
        ipc_dir: root.join("run"),
    };
    Home {
        _dir: dir,
        root,
        dirs,
    }
}

fn refused(result: Result<PathBuf, crate::ctl::CtlError>) -> String {
    let error = result.expect_err("the folder should be refused");
    assert_eq!(error.reason, "path_denied");
    error.message
}

#[test]
fn a_scratchpad_folder_that_does_not_exist_yet_is_accepted_as_its_canonical_path() {
    let h = home();
    let wanted = h.root.join("home").join("notes").join("new").join("deeper");

    let canonical = check_scratchpad_root(&h.dirs, &wanted).unwrap();

    assert_eq!(canonical, wanted);
}

#[test]
fn a_scratchpad_folder_inside_a_protected_root_is_refused_naming_the_field() {
    let h = home();

    for path in [
        h.root.join("home").join(".claude").join("rules"),
        h.root.join("home").join(".codex").join("prompts"),
        h.root.join("home").join(".claude"),
        h.root.join("home"),
    ] {
        let message = refused(check_scratchpad_root(&h.dirs, &path));
        assert!(message.contains("scratchpad_path"), "{path:?}: {message}");
    }
}

#[test]
fn a_scratchpad_folder_inside_a_hidden_entry_of_the_home_directory_is_refused() {
    let h = home();

    let message = refused(check_scratchpad_root(
        &h.dirs,
        &h.root.join("home").join(".private").join("notes"),
    ));

    assert!(message.contains("scratchpad_path"), "{message}");
}

#[test]
fn a_scratchpad_folder_with_an_agent_configuration_component_is_refused_anywhere() {
    let h = home();

    for component in [".claude", ".codex", ".agents"] {
        let path = h.root.join("work").join("repo").join(component).join("x");
        let message = refused(check_scratchpad_root(&h.dirs, &path));
        assert!(
            message.contains("scratchpad_path"),
            "{component}: {message}"
        );
    }
}

#[test]
fn a_scratchpad_folder_that_climbs_out_through_a_missing_folder_is_refused() {
    let h = home();
    let path = h
        .root
        .join("home")
        .join("notes")
        .join("missing")
        .join("..")
        .join("..")
        .join(".claude");

    refused(check_scratchpad_root(&h.dirs, &path));
}

#[cfg(unix)]
#[test]
fn a_scratchpad_folder_reached_through_a_symlink_is_judged_by_where_it_lands() {
    let h = home();
    let link = h.root.join("link");
    std::os::unix::fs::symlink(h.root.join("home").join(".claude"), &link).unwrap();

    refused(check_scratchpad_root(&h.dirs, &link.join("rules")));
}

fn set_path(ig: &Ig, path: &Path) -> impl std::future::Future<Output = Value> {
    let value = path.to_string_lossy().into_owned();
    let caller = caller("S1");
    async move {
        ig.run(
            &caller,
            "settings.set",
            json!({"key": "scratchpad_path", "value": value}),
        )
        .await
    }
}

#[tokio::test]
async fn setting_the_scratchpad_folder_asks_and_shows_the_canonical_path() {
    let ig = Ig::new(ON);
    ig.gf
        .host()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Deny));
    let root = dunce::canonicalize(ig.gf.env.dir.path()).unwrap();
    let wanted = root.join("scratch-notes");

    let out = set_path(&ig, &wanted).await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(ig.gf.prompts(), 1);
    let prompt = serde_json::to_value(&ig.gf.host().confirm_prompts()[0]).unwrap();
    let shown = prompt["details"]
        .as_array()
        .unwrap()
        .iter()
        .find(|line| line["label"] == "Folder")
        .map(|line| line["value"].as_str().unwrap().to_string());
    assert_eq!(shown.as_deref(), wanted.to_str());
    assert!(
        !wanted.exists(),
        "nothing is created before the user allows"
    );
}

#[tokio::test]
async fn a_scratchpad_folder_under_agent_configuration_is_refused_before_any_dialog() {
    let ig = Ig::new(ON);
    let root = dunce::canonicalize(ig.gf.env.dir.path()).unwrap();

    let out = set_path(&ig, &root.join("repo").join(".claude").join("rules")).await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert!(
        out["error"]["message"]
            .as_str()
            .unwrap()
            .contains("scratchpad_path"),
        "{out}"
    );
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn free_mode_still_refuses_a_scratchpad_folder_under_agent_configuration() {
    let ig = Ig::new(FREE);
    let root = dunce::canonicalize(ig.gf.env.dir.path()).unwrap();

    let out = set_path(&ig, &root.join("repo").join(".codex")).await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert!(
        read_config(&ig.gf.env.config_path)
            .scratchpad_path
            .is_none()
    );
}
