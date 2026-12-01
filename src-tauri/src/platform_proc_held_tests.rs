use super::*;

#[cfg(target_os = "linux")]
#[test]
fn a_file_the_process_holds_open_is_listed() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let canonical = std::fs::canonicalize(file.path()).unwrap();

    match held_files(&[std::process::id()]) {
        HeldFiles::Held(paths) => assert!(
            paths.contains(&canonical),
            "{canonical:?} missing from {paths:?}"
        ),
        other => panic!("expected Held, got {other:?}"),
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_file_closed_again_is_no_longer_listed() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let canonical = std::fs::canonicalize(file.path()).unwrap();
    drop(file);

    match held_files(&[std::process::id()]) {
        HeldFiles::Held(paths) => assert!(!paths.contains(&canonical)),
        other => panic!("expected Held, got {other:?}"),
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_process_that_exited_is_skipped_not_an_error() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let canonical = std::fs::canonicalize(file.path()).unwrap();

    match held_files(&[4_294_000_000, std::process::id()]) {
        HeldFiles::Held(paths) => assert!(paths.contains(&canonical)),
        other => panic!("expected Held, got {other:?}"),
    }
}

#[cfg(not(target_os = "linux"))]
#[test]
fn without_proc_the_open_files_are_unsupported() {
    assert_eq!(held_files(&[std::process::id()]), HeldFiles::Unsupported);
}
