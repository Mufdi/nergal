use std::path::{Path, PathBuf};

use super::commands::OpenOutcome;
use super::fake_host::{database_with, rig_with};
use super::profile::{
    ProfileError, profile_data_dir, profile_data_dir_with, profile_dir, profile_root,
    workspace_for_session,
};
use crate::ctl::confine::ConfinementDirs;

fn data_dir() -> PathBuf {
    Path::new("data").join("nergal")
}

#[test]
fn profile_directory_per_workspace() {
    let dir = data_dir();

    assert_eq!(
        profile_dir(&dir, "ws-7f3a"),
        Ok(dir.join("browser-profiles").join("ws-7f3a"))
    );
    assert_eq!(profile_root(&dir), dir.join("browser-profiles"));
}

#[test]
fn path_traversal_in_a_workspace_id_is_refused() {
    let dir = data_dir();
    let too_long = "a".repeat(65);

    for id in ["../../etc", "a/b", "", too_long.as_str()] {
        assert_eq!(
            profile_dir(&dir, id),
            Err(ProfileError::InvalidWorkspaceId),
            "id {id:?} must be refused"
        );
    }
    assert!(profile_dir(&dir, &"a".repeat(64)).is_ok());
}

fn contains_name(dir: &Path, name: &str) -> bool {
    std::fs::read_dir(dir).unwrap().flatten().any(|entry| {
        entry.file_name() == name || (entry.path().is_dir() && contains_name(&entry.path(), name))
    })
}

#[test]
fn open_for_a_traversal_workspace_fails_without_creating_a_directory() {
    let rig = rig_with(&[("s1", "ws-7f3a"), ("s9", "../../etc")]);
    assert_eq!(rig.open("s1", "bt-0"), Ok(OpenOutcome::Created));

    let outcome = rig.open("s9", "bt-1");

    assert!(outcome.is_err(), "open must fail, got {outcome:?}");
    assert_eq!(
        rig.host.creates().len(),
        1,
        "only the control tab was created"
    );
    assert!(
        !contains_name(rig.data_dir.path(), "etc"),
        "a refused id must not create a directory"
    );
    assert!(!rig.registry.exists("bt-1"));
}

#[test]
fn workspace_comes_from_the_session() {
    let db = database_with(&[("s1", "ws-7f3a"), ("s3", "ws-b")]);

    assert_eq!(workspace_for_session(&db, "s1").unwrap(), "ws-7f3a");
    assert_eq!(workspace_for_session(&db, "s3").unwrap(), "ws-b");
    assert!(workspace_for_session(&db, "missing").is_err());
}

#[test]
fn open_uses_the_workspace_of_the_session_for_the_profile() {
    let rig = rig_with(&[("s1", "ws-7f3a"), ("s3", "ws-b")]);

    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    assert_eq!(rig.open("s3", "bt-2"), Ok(OpenOutcome::Created));

    let creates = rig.host.creates();
    assert_eq!(creates[0].profile_dir, rig.profile_dir("ws-7f3a"));
    assert_eq!(creates[1].profile_dir, rig.profile_dir("ws-b"));
}

#[test]
fn profile_data_dir_matches_the_confinement_data_dir() {
    if dirs::data_dir().is_none() {
        return;
    }

    assert_eq!(
        profile_data_dir(),
        Ok(ConfinementDirs::from_process().data_dir)
    );
}

#[test]
fn missing_data_directory_fails_the_open() {
    let base = std::env::temp_dir();

    assert_eq!(profile_data_dir_with(None), Err(ProfileError::NoDataDir));
    assert_eq!(
        profile_data_dir_with(Some(PathBuf::new())),
        Err(ProfileError::NoDataDir)
    );
    let resolved = profile_data_dir_with(Some(base.clone())).unwrap();
    assert!(resolved.is_absolute());
    assert_eq!(resolved, base.join("nergal"));

    let rig = rig_with(&[("s1", "ws-7f3a")]);
    let outcome = super::commands::open_tab(
        &rig.env,
        &rig.db,
        None,
        rig.request("s1", "bt-1", "https://a.test/"),
    );
    assert!(outcome.is_err());
    assert!(rig.host.creates().is_empty());
}
