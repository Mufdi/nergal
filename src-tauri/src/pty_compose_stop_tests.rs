use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use super::stop_compose_projects;

const DIR_VAR: &str = "NERGAL_TEST_COMPOSE_DIR";

/// Only shell builtins: the child's `PATH` holds nothing but the folder of this script.
/// `other` is listed first, so a stop for it would be spawned before the one for `demo`.
fn fake_docker(dir: &Path) -> String {
    let root = dir.display();
    format!(
        "#!/bin/sh\n\
         if [ \"$2\" = ls ]; then\n\
         printf '%s' '[{{\"Name\":\"other\",\"ConfigFiles\":\"{root}/elsewhere/compose.yml\"}},\
         {{\"Name\":\"demo\",\"ConfigFiles\":\"{root}/repo/demo/compose.yml\"}}]'\n\
         else\n\
         echo \"$*\" >> \"{root}/calls.log\"\n\
         fi\n"
    )
}

/// Runs only in the child that `app_close_stops_only_the_compose_projects_of_its_folders` starts.
/// It writes the fake itself: in the parent, a sibling test's fork can hold the file open and the
/// exec then fails.
#[test]
#[ignore = "child process of the compose stop test"]
fn compose_stop_child() {
    let Some(dir) = std::env::var_os(DIR_VAR) else {
        return;
    };
    let dir = Path::new(&dir);
    let bin = dir.join("bin");
    // Never call the real docker if the parent did not restrict PATH.
    assert_eq!(std::env::var_os("PATH").as_deref(), Some(bin.as_os_str()));
    let docker = bin.join("docker");
    std::fs::write(&docker, fake_docker(dir)).unwrap();
    std::fs::set_permissions(&docker, std::fs::Permissions::from_mode(0o755)).unwrap();

    stop_compose_projects(&[dir.join("repo").to_string_lossy().into_owned()]);
}

#[test]
fn app_close_stops_only_the_compose_projects_of_its_folders() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().canonicalize().unwrap();
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    let module = module_path!().split_once("::").unwrap().1;

    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &format!("{module}::compose_stop_child"),
            "--ignored",
            "--test-threads=1",
        ])
        .env("PATH", dir.join("bin"))
        .env(DIR_VAR, &dir)
        .status()
        .unwrap();
    assert!(status.success());

    let log = dir.join("calls.log");
    let calls = || std::fs::read_to_string(&log).unwrap_or_default();
    let deadline = Instant::now() + Duration::from_secs(20);
    while !calls().contains("demo") {
        assert!(
            Instant::now() < deadline,
            "no stop for `demo`: {:?}",
            calls()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    // The stops are detached, so a second one has no completion to wait on.
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(calls(), "compose -p demo stop\n");
}
