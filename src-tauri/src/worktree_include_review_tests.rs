use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{LIMITS, Skipped, apply};

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn write(root: &Path, name: &str, content: &[u8]) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// A repository with one commit that tracks `.gitignore` and each file of `tracked`.
fn repository(gitignore: &str, tracked: &[&str]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap().join("repo");
    fs::create_dir(&root).unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    for (key, value) in [
        ("user.email", "t@example.invalid"),
        ("user.name", "t"),
        ("commit.gpgsign", "false"),
        ("core.excludesFile", "/dev/null"),
        ("core.hooksPath", "/dev/null"),
    ] {
        git(&root, &["config", key, value]);
    }
    write(&root, ".gitignore", gitignore.as_bytes());
    git(&root, &["add", ".gitignore"]);
    for name in tracked {
        write(&root, name, b"made-up");
        git(&root, &["add", "-f", name]);
    }
    git(&root, &["commit", "-q", "-m", "init"]);
    (tmp, root)
}

fn add_worktree(root: &Path) -> PathBuf {
    git(
        root,
        &["worktree", "add", "-q", "-b", "a", ".worktrees/nergal/a"],
    );
    root.join(".worktrees/nergal/a")
}

/// The files of `files` that a new worktree got, and what the copy reported.
fn run<'a>(
    gitignore: &str,
    files: &[&'a str],
    list: &[u8],
    before: impl FnOnce(&Path),
) -> (Vec<&'a str>, Vec<Skipped>) {
    let (_tmp, root) = repository(gitignore, &[]);
    let worktree = add_worktree(&root);
    for name in files {
        write(&root, name, b"made-up");
    }
    write(&root, ".worktreeinclude", list);
    before(&root);

    let mut skipped = Vec::new();
    let result = apply(&root, &worktree, LIMITS, &mut skipped);

    assert_eq!(result, Ok(()));
    let copied = files
        .iter()
        .copied()
        .filter(|name| fs::symlink_metadata(worktree.join(name)).is_ok())
        .collect();
    (copied, skipped)
}

fn copy_all(root: &Path, worktree: &Path, list: &str) {
    write(root, ".worktreeinclude", list.as_bytes());
    let mut skipped = Vec::new();
    assert_eq!(apply(root, worktree, LIMITS, &mut skipped), Ok(()));
    assert_eq!(skipped, Vec::new());
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// A group of this user other than its own; a test that needs one skips without it.
fn other_group() -> Option<u32> {
    let mut groups = [0 as libc::gid_t; 256];
    // SAFETY: the buffer holds as many entries as the size that is passed.
    let count = unsafe { libc::getgroups(groups.len() as libc::c_int, groups.as_mut_ptr()) };
    // SAFETY: no arguments and no failure mode.
    let own = unsafe { libc::getegid() };
    let other = groups
        .iter()
        .take(usize::try_from(count).unwrap_or(0))
        .copied()
        .find(|group| *group != own);
    if other.is_none() {
        eprintln!("skipped: this user has no second group");
    }
    other
}

fn set_group(path: &Path, group: u32) {
    std::os::unix::fs::chown(path, None, Some(group)).unwrap();
}

#[test]
fn a_linked_worktrees_folder_gets_no_copy() {
    let (tmp, root) = repository(".env\n", &[]);
    let outside = tmp.path().join("outside");
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, root.join(".worktrees")).unwrap();
    let worktree = add_worktree(&root);
    write(&root, ".env", b"made-up");
    write(&root, ".worktreeinclude", b".env\n");

    let mut skipped = Vec::new();
    let result = apply(&root, &worktree, LIMITS, &mut skipped);

    assert_eq!(result, Err("the worktree folder is not inside .worktrees"));
    assert!(fs::symlink_metadata(outside.join("nergal/a/.env")).is_err());
}

#[test]
fn a_new_folder_in_another_group_gives_it_no_more_than_others() {
    let Some(group) = other_group() else { return };
    let (_tmp, root) = repository("secrets/\n", &[]);
    let worktree = add_worktree(&root);
    write(&root, "secrets/key.txt", b"made-up");
    set_mode(&root.join("secrets"), 0o750);
    set_group(&worktree, group);
    set_mode(&worktree, 0o2775);

    copy_all(&root, &worktree, "secrets/\n");

    let folder = fs::metadata(worktree.join("secrets")).unwrap();
    assert_eq!(folder.gid(), group, "the setgid parent gave its group");
    assert_eq!(mode(&worktree.join("secrets")) & 0o077, 0);
}

#[test]
fn a_file_below_a_more_open_folder_is_closed_to_it() {
    let (_tmp, root) = repository("*.env\n", &["config/keep"]);
    let worktree = add_worktree(&root);
    write(&root, "config/local.env", b"made-up");
    set_mode(&root.join("config/local.env"), 0o644);
    set_mode(&root.join("config"), 0o700);
    set_mode(&worktree.join("config"), 0o775);

    copy_all(&root, &worktree, "config/local.env\n");

    assert_eq!(mode(&worktree.join("config/local.env")), 0o600);
}

#[test]
fn a_file_below_a_folder_of_another_group_is_closed_to_it() {
    let Some(group) = other_group() else { return };
    let (_tmp, root) = repository("*.env\n", &["config/keep"]);
    let worktree = add_worktree(&root);
    write(&root, "config/local.env", b"made-up");
    set_mode(&root.join("config/local.env"), 0o644);
    set_mode(&root.join("config"), 0o750);
    set_group(&worktree.join("config"), group);
    set_mode(&worktree.join("config"), 0o750);

    copy_all(&root, &worktree, "config/local.env\n");

    assert_eq!(mode(&worktree.join("config/local.env")), 0o604);
}

#[test]
fn an_existing_folder_is_never_taken_as_new() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().canonicalize().unwrap().join("planted");
    fs::create_dir(&folder).unwrap();
    set_mode(&folder, 0o070);

    let original = folder.parent().unwrap();

    let made = crate::fs_guard::make_folder_without_symlinks(&folder, original);

    let left = mode(&folder);
    set_mode(&folder, 0o700);
    assert_eq!(
        made.map_err(|e| e.kind()),
        Err(std::io::ErrorKind::AlreadyExists)
    );
    assert_eq!(left, 0o070);
}

/// Sets an access list with the bits of its owner, the user 65534, its group, the mask and the
/// other users. `false` when the file system takes none.
#[cfg(target_os = "linux")]
fn set_access_list(path: &Path, name: &std::ffi::CStr, bits: [u16; 5]) -> bool {
    let tags: [u16; 5] = [0x01, 0x02, 0x04, 0x10, 0x20];
    let mut list = 2u32.to_le_bytes().to_vec();
    for (tag, perm) in tags.into_iter().zip(bits) {
        let id = if tag == 0x02 { 65534 } else { u32::MAX };
        list.extend(tag.to_le_bytes());
        list.extend(perm.to_le_bytes());
        list.extend(id.to_le_bytes());
    }
    let path = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
    // SAFETY: both names are NUL-terminated and the value has the length that is passed.
    let set = unsafe {
        libc::setxattr(
            path.as_ptr(),
            name.as_ptr(),
            list.as_ptr().cast(),
            list.len(),
            0,
        )
    };
    if set != 0 {
        eprintln!("skipped: this file system takes no access list");
    }
    set == 0
}

#[cfg(target_os = "linux")]
#[test]
fn an_access_list_on_the_worktree_folder_lets_nobody_else_in() {
    let (_tmp, root) = repository("*.env\nlocal/\n", &["config/keep"]);
    let worktree = add_worktree(&root);
    for (name, mode) in [
        ("config/local.env", 0o644),
        ("own.env", 0o640),
        ("local/x", 0o640),
    ] {
        write(&root, name, b"made-up");
        set_mode(&root.join(name), mode);
    }
    set_mode(&root.join("config"), 0o700);
    set_mode(&root.join("local"), 0o750);
    let default = c"system.posix_acl_default";
    if !set_access_list(&worktree, default, [7, 5, 7, 7, 0]) {
        return;
    }
    assert!(set_access_list(
        &worktree.join("config"),
        c"system.posix_acl_access",
        [7, 5, 7, 7, 0]
    ));

    copy_all(&root, &worktree, "config/local.env\nown.env\nlocal/\n");

    assert_eq!(mode(&worktree.join("config/local.env")) & 0o077, 0o004);
    assert_eq!(mode(&worktree.join("own.env")), 0o600);
    assert_eq!(mode(&worktree.join("local")) & 0o077, 0);
    assert_eq!(mode(&worktree.join("local/x")), 0o600);
}

#[test]
fn a_class_that_never_closes_copies_nothing() {
    let (copied, skipped) = run("\\[abc\n.env\n", &["[abc", ".env"], b"[abc\n.env\n", |_| {});

    assert_eq!(copied, [".env"]);
    assert_eq!(skipped, Vec::new());
}

#[cfg(target_os = "linux")]
#[test]
fn a_file_with_an_access_list_gives_its_group_no_more_than_others() {
    let (_tmp, root) = repository(".env\n", &[]);
    let worktree = add_worktree(&root);
    write(&root, ".env", b"made-up");
    if !set_access_list(
        &root.join(".env"),
        c"system.posix_acl_access",
        [6, 4, 0, 4, 0],
    ) {
        return;
    }
    assert_eq!(
        mode(&root.join(".env")),
        0o640,
        "the group bits are the mask"
    );

    copy_all(&root, &worktree, ".env\n");

    assert_eq!(mode(&worktree.join(".env")), 0o600);
}

#[test]
fn an_unreadable_folder_that_no_line_matches_stays_silent() {
    // SAFETY: no arguments and no failure mode.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let mut locked = None;
    let (copied, skipped) = run(
        "data/\n",
        &["data/seed.json", "data/pg/base"],
        b"data/seed.json\n",
        |root| {
            set_mode(&root.join("data/pg"), 0o000);
            locked = Some(root.join("data/pg"));
        },
    );
    if let Some(folder) = locked.filter(|folder| folder.exists()) {
        set_mode(&folder, 0o700);
    }

    assert_eq!(copied, ["data/seed.json"]);
    assert_eq!(skipped, Vec::new());
}

#[test]
fn braces_in_a_line_are_part_of_the_name() {
    let local = ".env.local";
    let literal = ".env.{local,test}";
    let template = "{{cookiecutter.slug}}/.env";
    let brace = "{a}.env";
    let class = "{x.env";
    let files = [local, literal, template, brace, class];
    let rows: [(&str, &str); 5] = [
        (".env.{local,test}", literal),
        ("{{cookiecutter.slug}}/.env", template),
        ("\\{a}.env", brace),
        ("{a}.env", brace),
        ("[{]x.env", class),
    ];
    for (line, expected) in rows {
        let (copied, skipped) = run(
            ".env*\n*.env\n{{cookiecutter.slug}}/\n",
            &files,
            format!("{line}\n").as_bytes(),
            |_| {},
        );
        assert_eq!(copied, [expected], "line `{line}`");
        assert_eq!(skipped, Vec::new(), "line `{line}`");
    }
}

#[test]
fn a_list_line_that_is_not_utf_8_is_skipped() {
    let (copied, skipped) = run(
        ".env\n",
        &[".env"],
        b"\xef\xbb\xbf# caf\xe9\r\n\xe9.txt\r\n.env\r\n",
        |_| {},
    );

    assert_eq!(copied, [".env"]);
    assert_eq!(skipped, Vec::new());
}

#[test]
fn a_worktree_for_the_branch_of_a_pull_request_gets_the_listed_files() {
    let (_tmp, root) = repository(".env\n", &[]);
    write(&root, ".env", b"made-up");
    write(&root, ".worktreeinclude", b".env\n");
    git(&root, &["branch", "feature/login"]);

    let worktree = crate::worktree::local_branches::add_worktree_in_folder(
        &root,
        "feature-login-1",
        "feature/login",
    )
    .unwrap();

    assert_eq!(fs::read(worktree.join(".env")).unwrap(), b"made-up");
}
