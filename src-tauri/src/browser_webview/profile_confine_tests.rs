use std::path::PathBuf;

use super::profile::{profile_dir, profile_root};
use crate::ctl::confine::{ConfinementDirs, Mode, protected_roots_from, resolve_confined_with};

struct Fixture {
    _dir: tempfile::TempDir,
    dirs: ConfinementDirs,
    roots: Vec<PathBuf>,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let home = base.join("home");
    let dirs = ConfinementDirs {
        config_dir: home.join(".config/nergal"),
        data_dir: home.join(".local/share/nergal"),
        ipc_dir: base.join("run/nergal"),
        home,
    };
    for path in [&dirs.config_dir, &dirs.data_dir, &dirs.ipc_dir] {
        std::fs::create_dir_all(path).unwrap();
    }
    let roots = protected_roots_from(&dirs);
    Fixture {
        _dir: dir,
        dirs,
        roots,
    }
}

fn profile_file(fx: &Fixture) -> PathBuf {
    let profile = fx.dirs.data_dir.join("browser-profiles").join("ws-7f3a");
    std::fs::create_dir_all(&profile).unwrap();
    std::fs::write(profile.join("cookies.sqlite"), b"").unwrap();
    profile
}

#[test]
fn profile_root_is_a_protected_path() {
    let fx = fixture();

    let profile = profile_dir(&fx.dirs.data_dir, "ws-7f3a").unwrap();

    assert_eq!(
        profile,
        fx.dirs.data_dir.join("browser-profiles").join("ws-7f3a")
    );
    let root = profile_root(&fx.dirs.data_dir);
    assert_eq!(root, fx.dirs.data_dir.join("browser-profiles"));
    assert!(
        fx.roots
            .iter()
            .any(|protected| profile.starts_with(protected)),
        "profile {profile:?} sits outside every protected root"
    );
}

#[test]
fn file_tools_refuse_a_profile_file() {
    let fx = fixture();
    profile_file(&fx);
    let profile = profile_dir(&fx.dirs.data_dir, "ws-7f3a").unwrap();
    assert!(profile.join("cookies.sqlite").exists());
    let rel = ".local/share/nergal/browser-profiles/ws-7f3a/cookies.sqlite";

    for mode in [Mode::Read, Mode::Write] {
        let denied = resolve_confined_with(&fx.roots, &fx.dirs, &fx.dirs.home, rel, mode, None)
            .expect_err("a profile file must be refused");
        assert_eq!(denied.reason, "path_denied", "{mode:?}");
    }
}
