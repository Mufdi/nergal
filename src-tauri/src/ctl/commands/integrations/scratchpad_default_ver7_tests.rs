use std::path::PathBuf;

use super::scratchpad::check_scratchpad_root;
use crate::ctl::confine::ConfinementDirs;

fn dirs() -> (tempfile::TempDir, ConfinementDirs) {
    let dir = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(dir.path()).unwrap();
    let home = root.join("home");
    let config_dir = home.join(".config").join("nergal");
    std::fs::create_dir_all(&config_dir).unwrap();
    let dirs = ConfinementDirs {
        home,
        config_dir,
        data_dir: root.join("data"),
        ipc_dir: root.join("run"),
    };
    (dir, dirs)
}

#[test]
fn the_default_scratchpad_folder_can_be_restored_through_ctl() {
    let (_guard, dirs) = dirs();
    let default: PathBuf = dirs.config_dir.join("scratchpad");

    let accepted = check_scratchpad_root(&dirs, &default).unwrap();

    assert_eq!(accepted, default);
}

#[test]
fn anything_else_under_the_protected_config_folder_is_still_refused() {
    let (_guard, dirs) = dirs();

    for path in [
        dirs.config_dir.clone(),
        dirs.config_dir.join("scratchpad").join("sub"),
        dirs.config_dir.join("other"),
    ] {
        let error = check_scratchpad_root(&dirs, &path).expect_err("should be refused");
        assert_eq!(error.reason, "path_denied");
    }
}
