use super::*;
use std::fs;

fn touch(dir: &Path, rel: &str) {
    let p = dir.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, "x").unwrap();
}

#[test]
fn a_double_slash_absolute_path_is_rejected_even_when_it_points_inside_the_base() {
    let base = tempfile::tempdir().unwrap();
    touch(base.path(), "src/foo.ts");
    let canonical = fs::canonicalize(base.path()).unwrap();
    let plain = canonical.join("src/foo.ts").to_string_lossy().into_owned();
    assert!(resolve_terminal_path_in(base.path(), None, &plain).is_some());
    assert_eq!(
        resolve_terminal_path_in(base.path(), None, &format!("/{plain}")),
        None
    );
}

#[test]
fn a_backslash_unc_prefix_is_rejected() {
    let base = tempfile::tempdir().unwrap();
    assert_eq!(
        resolve_terminal_path_in(base.path(), None, "\\\\host\\share\\x.ts"),
        None
    );
}

#[test]
fn a_double_slash_cwd_hint_is_ignored() {
    let base = tempfile::tempdir().unwrap();
    touch(base.path(), "sub/foo.ts");
    let canonical = fs::canonicalize(base.path()).unwrap();
    let hint = format!("/{}", canonical.join("sub").to_string_lossy());
    assert_eq!(
        resolve_terminal_path_in(base.path(), Some(Path::new(&hint)), "foo.ts"),
        None
    );
}

#[test]
fn an_absolute_path_outside_the_base_is_rejected_lexically() {
    let base = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    touch(outside.path(), "x.ts");
    let target = outside.path().join("x.ts");
    assert_eq!(
        resolve_terminal_path_in(base.path(), None, &target.to_string_lossy()),
        None
    );
}

#[test]
fn a_hint_outside_the_base_is_never_canonicalized() {
    let base = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    touch(outside.path(), "foo.ts");
    assert_eq!(
        resolve_terminal_path_in(base.path(), Some(outside.path()), "foo.ts"),
        None
    );
}

#[test]
fn network_and_outside_paths_are_never_resolved() {
    let base = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    touch(outside.path(), "x.ts");
    let outside_abs = outside.path().join("x.ts").to_string_lossy().into_owned();
    for token in [
        "//host/share/x.ts",
        "\\\\host\\share\\x.ts",
        outside_abs.as_str(),
    ] {
        assert_eq!(
            resolve_terminal_path_in(base.path(), None, token),
            None,
            "token {token:?}"
        );
    }
}
