use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use super::*;

const READ_CONFIG: [&str; 4] = [
    "-c",
    "core.fsmonitor=false",
    "-c",
    "core.hooksPath=/dev/null",
];

fn leading_args(command: &Command) -> Vec<String> {
    command
        .get_args()
        .take(READ_CONFIG.len())
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

fn repo_with_fsmonitor(marker: &Path) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}");
    };
    run(&["init", "-q", "-b", "main"]);
    std::fs::write(dir.path().join("tracked.txt"), "x").unwrap();
    run(&["add", "tracked.txt"]);
    run(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.invalid",
        "commit",
        "-q",
        "-m",
        "init",
    ]);
    let hook = dir.path().join("fsmonitor-hook");
    std::fs::write(
        &hook,
        format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display()),
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    run(&["config", "core.fsmonitor", &hook.to_string_lossy()]);
    dir
}

fn status(repo: &Path) -> bool {
    crate::worktree::git()
        .args(["status", "--porcelain"])
        .current_dir(repo)
        .output()
        .unwrap()
        .status
        .success()
}

#[tokio::test]
async fn a_ctl_read_starts_git_with_the_repo_fsmonitor_and_hooks_turned_off() {
    let dir = tempfile::tempdir().unwrap();
    let pools = Pools::new(1, 1);

    let args = run_read(&pools, Pool::Local, Some(dir.path()), || {
        Ok(leading_args(&crate::worktree::git()))
    })
    .await
    .unwrap();

    assert_eq!(args, READ_CONFIG);
}

#[tokio::test]
async fn a_ctl_effect_and_the_ui_path_keep_the_repo_fsmonitor_and_hooks() {
    let dir = tempfile::tempdir().unwrap();

    let effect = run_effect(Some(dir.path()), || {
        Ok(leading_args(&crate::worktree::git()))
    })
    .await
    .unwrap();

    assert_ne!(effect, READ_CONFIG, "a commit still runs the user's hooks");
    assert_ne!(leading_args(&crate::worktree::git()), READ_CONFIG);
}

#[tokio::test]
async fn a_ctl_read_never_runs_the_fsmonitor_command_a_repo_configures() {
    let markers = tempfile::tempdir().unwrap();
    let ui_marker = markers.path().join("ui-ran");
    let read_marker = markers.path().join("read-ran");

    let ui_repo = repo_with_fsmonitor(&ui_marker);
    assert!(status(ui_repo.path()));
    assert!(
        ui_marker.exists(),
        "the repo's fsmonitor command runs on a plain status, so the vector is real"
    );

    let read_repo = repo_with_fsmonitor(&read_marker);
    let path = read_repo.path().to_path_buf();
    let pools = Pools::new(1, 1);
    let ok = run_read(&pools, Pool::Local, Some(&path), {
        let path = path.clone();
        move || Ok(status(&path))
    })
    .await
    .unwrap();

    assert!(ok);
    assert!(!read_marker.exists(), "a ctl read must not start it");
}
