//! `.worktreeinclude`: the ignored files that each new session worktree gets.

use std::collections::{BTreeMap, HashSet};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, PoisonError, RwLock};

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use walkdir::WalkDir;

use super::git;
use crate::fs_guard;

const LIST: &str = ".worktreeinclude";
const WORKTREES: &str = ".worktrees";
const SHOWN: usize = 5;
const LIMITS: Limits = Limits {
    files: 1_000,
    bytes: 256 * 1024 * 1024,
};

const SYMLINK: &str = "symbolic link";
const EXISTS: &str = "already in the worktree";
const NOT_IGNORED: &str = "not ignored on this branch";
const OTHER_REPO: &str = "another repository or worktree";
const OVER_LIMIT: &str = "over the limit of 1,000 files or 256 MiB";
const NOT_REGULAR: &str = "not a regular file";
const DENIED: &str = "permission denied";
const NOT_COPIED: &str = "could not be copied";

const LIST_IS_LINK: &str = ".worktreeinclude is a symbolic link";
const LIST_UNREADABLE: &str = ".worktreeinclude could not be read";
const CANNOT_LIST: &str = "git could not list the ignored files";
const CANNOT_CHECK: &str = "git could not check the new worktree";
const OUTSIDE: &str = "the worktree folder is not inside .worktrees";

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Skipped {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Notice {
    pub worktree: String,
    pub skipped: Vec<Skipped>,
    pub total: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

/// Runs on the thread that creates the worktree, before the creation returns.
pub type IncludeNotifier = Arc<dyn Fn(&Notice) + Send + Sync>;

static LISTENER: RwLock<Option<IncludeNotifier>> = RwLock::new(None);

pub fn set_include_listener(listener: Option<IncludeNotifier>) {
    *LISTENER.write().unwrap_or_else(PoisonError::into_inner) = listener;
}

/// Never fails: a copy problem must not cost the user the worktree.
pub(super) fn copy_into_new_worktree(repo: &Path, worktree: &Path) {
    let mut skipped = Vec::new();
    let problem = apply(repo, worktree, LIMITS, &mut skipped).err();
    if problem.is_some() {
        skipped.clear();
    }
    if problem.is_none() && skipped.is_empty() {
        return;
    }
    skipped.sort_by(|a, b| a.path.cmp(&b.path));
    let total = skipped.len();
    skipped.truncate(SHOWN);
    let notice = Notice {
        worktree: worktree
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        skipped,
        total,
        problem: problem.map(str::to_string),
    };
    tracing::warn!(
        worktree = %notice.worktree,
        total,
        skipped = ?notice.skipped,
        problem,
        "not everything in .worktreeinclude was copied"
    );
    let listener = LISTENER
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if let Some(listener) = listener {
        listener(&notice);
    }
}

#[derive(Debug, Clone, Copy)]
struct Limits {
    files: usize,
    bytes: u64,
}

/// Paths that the list matches through the same topmost file or folder, charged as one.
struct Match {
    key: PathBuf,
    key_is_dir: bool,
    sources: Vec<PathBuf>,
}

type Matches = BTreeMap<Vec<u8>, Match>;

/// `Err` is a problem with the whole list; a problem with one path goes into `skipped`.
fn apply(
    repo: &Path,
    worktree: &Path,
    limits: Limits,
    skipped: &mut Vec<Skipped>,
) -> Result<(), &'static str> {
    // The no-follow walk of the copy refuses a linked ancestor.
    let repo = dunce::canonicalize(repo).map_err(|_| LIST_UNREADABLE)?;
    let Some(list) = read_list(&repo)? else {
        return Ok(());
    };
    let worktree = dunce::canonicalize(worktree).map_err(|_| CANNOT_CHECK)?;
    // A branch can commit `.worktrees` as a link, which would take the secrets out of the
    // repository before the no-follow walk starts.
    if !worktree.starts_with(repo.join(WORKTREES)) {
        return Err(OUTSIDE);
    }
    // git reads a list with a stray byte, so only the line that holds it is dropped.
    let lines: Vec<&str> = list
        .strip_prefix(b"\xef\xbb\xbf")
        .unwrap_or(&list)
        .split(|byte| *byte == b'\n')
        .filter_map(|line| std::str::from_utf8(line.strip_suffix(b"\r").unwrap_or(line)).ok())
        .collect();
    let matches = find_matches(&repo, &lines, skipped)?;
    let (files, mut spare) = within_limits(&repo, &matches, limits, skipped);

    let mut candidates = Vec::new();
    for (rel, size) in files {
        match blocker(&worktree, &rel) {
            Some(reason) => skip(skipped, &rel, false, reason),
            None => candidates.push((rel, size)),
        }
    }
    if candidates.is_empty() {
        return Ok(());
    }
    let ignored = check_ignored(&worktree, &candidates)?;
    for (rel, size) in candidates {
        if !ignored.contains(&git_path(&rel)) {
            skip(skipped, &rel, false, NOT_IGNORED);
            continue;
        }
        // A file that grew since it was measured may only use what no other match took.
        let copied = make_folders(&repo, &worktree, &rel).and_then(|denied| {
            fs_guard::copy_file_without_symlinks(
                &repo.join(&rel),
                &worktree.join(&rel),
                size.saturating_add(spare),
                denied,
            )
        });
        match copied {
            Ok(written) => spare = spare.saturating_sub(written.saturating_sub(size)),
            Err(error) => skip(skipped, &rel, false, reason_for(error.kind())),
        }
    }
    Ok(())
}

fn read_list(repo: &Path) -> Result<Option<Vec<u8>>, &'static str> {
    let path = repo.join(LIST);
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(LIST_UNREADABLE),
    };
    if meta.file_type().is_symlink() {
        return Err(LIST_IS_LINK);
    }
    fs_guard::read_without_symlinks(&path)
        .map(Some)
        .map_err(|_| LIST_UNREADABLE)
}

fn matcher<'a>(root: &Path, lines: impl IntoIterator<Item = &'a str>) -> Gitignore {
    let mut builder = GitignoreBuilder::new(root);
    // git matches nothing with a class that never closes.
    builder.allow_unclosed_class(false);
    for line in lines {
        // git skips a line it cannot parse.
        let _ = builder.add_line(None, &literal_braces(line));
    }
    builder.build().unwrap_or_else(|_| Gitignore::empty())
}

/// The crate reads `{a,b}` as alternatives, which gitignore syntax does not have: a list would
/// copy files that git says it does not name.
fn literal_braces(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => {
                out.push(c);
                out.extend(chars.next().map(|(_, escaped)| escaped));
            }
            '[' => {
                out.push(c);
                if let Some(end) = class_end(&line[at..]) {
                    for (i, inside) in chars.by_ref() {
                        out.push(inside);
                        if i == at + end {
                            break;
                        }
                    }
                }
            }
            '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

/// Where the class that opens `text` closes. A `]` right after the opening belongs to it.
fn class_end(text: &str) -> Option<usize> {
    let body = text[1..].strip_prefix(['!', '^']).unwrap_or(&text[1..]);
    let skipped = text.len() - body.len() + usize::from(body.starts_with(']'));
    text[skipped..].find(']').map(|i| skipped + i)
}

/// The topmost part of `rel` that the list matches, and whether that part is a folder.
fn key_of(list: &Gitignore, rel: &Path, is_dir: bool) -> Option<(PathBuf, bool)> {
    let mut prefix = PathBuf::new();
    let mut names = rel.components().peekable();
    while let Some(name) = names.next() {
        prefix.push(name);
        let prefix_is_dir = is_dir || names.peek().is_some();
        if list.matched(&prefix, prefix_is_dir).is_ignore() {
            return Some((prefix, prefix_is_dir));
        }
    }
    None
}

/// Whether `line` writes the name of the ignored folder, so it may search inside it. Without
/// this a bare `.env` would read all of `node_modules/`.
fn reaches(root: &Path, line: &str, folder: &Path) -> bool {
    if line.starts_with('!') || line.starts_with('#') {
        return false;
    }
    let names: Vec<&str> = line
        .trim_end()
        .split('/')
        .filter(|name| !name.is_empty())
        .collect();
    let Some((_, parents)) = names.split_last() else {
        return false;
    };
    parents.iter().enumerate().any(|(i, name)| {
        !name.contains(['*', '?', '[', '\\'])
            && folder.file_name() == Some(std::ffi::OsStr::new(name))
            && matcher(root, [format!("/{}", names[..=i].join("/")).as_str()])
                .matched(folder, true)
                .is_ignore()
    })
}

/// Git's ignored and untracked paths, an ignored folder as one entry that it does not enter.
fn ignored_entries(repo: &Path) -> Result<Vec<(PathBuf, bool)>, &'static str> {
    let output = git()
        .args([
            "ls-files",
            "-z",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--directory",
        ])
        .current_dir(repo)
        .output()
        .map_err(|_| CANNOT_LIST)?;
    if !output.status.success() {
        return Err(CANNOT_LIST);
    }
    let mut entries: Vec<(PathBuf, bool)> = output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty())
        .map(|name| match name.strip_suffix(b"/") {
            Some(folder) => (path_from_git(folder), true),
            None => (path_from_git(name), false),
        })
        .collect();
    // Git also prints a folder that only holds ignored files, next to those files.
    let parents: HashSet<PathBuf> = entries
        .iter()
        .flat_map(|(path, _)| path.ancestors().skip(1).map(Path::to_path_buf))
        .collect();
    entries.retain(|(path, is_dir)| !(*is_dir && parents.contains(path)));
    Ok(entries)
}

fn find_matches(
    repo: &Path,
    lines: &[&str],
    skipped: &mut Vec<Skipped>,
) -> Result<Matches, &'static str> {
    let list = matcher(repo, lines.iter().copied());
    let mut matches = Matches::new();
    for (entry, is_dir) in ignored_entries(repo)? {
        match key_of(&list, &entry, is_dir) {
            Some(key) => add(&mut matches, key, entry),
            None if is_dir
                && !entry.starts_with(WORKTREES)
                && !is_repository(&repo.join(&entry)) =>
            {
                search(repo, lines, &entry, &mut matches, skipped)
            }
            None => {}
        }
    }
    Ok(matches)
}

fn add(matches: &mut Matches, (key, key_is_dir): (PathBuf, bool), source: PathBuf) {
    matches
        .entry(git_path(&key))
        .or_insert_with(|| Match {
            key,
            key_is_dir,
            sources: Vec::new(),
        })
        .sources
        .push(source);
}

fn search(
    repo: &Path,
    lines: &[&str],
    folder: &Path,
    matches: &mut Matches,
    skipped: &mut Vec<Skipped>,
) {
    let reaching: Vec<bool> = lines
        .iter()
        .map(|line| reaches(repo, line, folder))
        .collect();
    if !reaching.contains(&true) {
        return;
    }
    let list = matcher(
        repo,
        lines
            .iter()
            .zip(reaching)
            .filter(|(line, reaches)| *reaches || line.starts_with('!'))
            .map(|(line, _)| *line),
    );
    let mut walk = WalkDir::new(repo.join(folder)).min_depth(1).into_iter();
    while let Some(item) = walk.next() {
        let item = match item {
            Ok(item) => item,
            Err(error) => {
                // A folder that no line names, such as a container's data, holds nothing to report.
                let named = error
                    .path()
                    .and_then(|path| path.strip_prefix(repo).ok())
                    .is_some_and(|rel| key_of(&list, rel, true).is_some());
                if named {
                    skip_walk_error(skipped, repo, folder, &error);
                }
                continue;
            }
        };
        let Ok(rel) = item.path().strip_prefix(repo) else {
            continue;
        };
        let is_dir = item.file_type().is_dir();
        match key_of(&list, rel, is_dir) {
            Some(key) => {
                add(matches, key, rel.to_path_buf());
                if is_dir {
                    walk.skip_current_dir();
                }
            }
            None if is_dir && is_repository(item.path()) => walk.skip_current_dir(),
            None => {}
        }
    }
}

fn is_repository(folder: &Path) -> bool {
    std::fs::symlink_metadata(folder.join(".git")).is_ok()
}

/// The files to copy with their sizes, and the bytes of the limit that nothing took.
fn within_limits(
    repo: &Path,
    matches: &Matches,
    mut left: Limits,
    skipped: &mut Vec<Skipped>,
) -> (Vec<(PathBuf, u64)>, u64) {
    let mut planned = Vec::new();
    for found in matches.values() {
        let mut files = Vec::new();
        let mut notes = Vec::new();
        match measure(repo, &found.sources, left, &mut files, &mut notes) {
            Some(bytes) => {
                left.files -= files.len();
                left.bytes -= bytes;
                planned.append(&mut files);
                skipped.append(&mut notes);
            }
            None => skip(skipped, &found.key, found.key_is_dir, OVER_LIMIT),
        }
    }
    (planned, left.bytes)
}

/// The size of one match, or `None` as soon as it does not fit in what is left.
fn measure(
    repo: &Path,
    sources: &[PathBuf],
    left: Limits,
    files: &mut Vec<(PathBuf, u64)>,
    notes: &mut Vec<Skipped>,
) -> Option<u64> {
    let mut bytes = 0u64;
    for source in sources {
        let mut walk = WalkDir::new(repo.join(source))
            .follow_root_links(false)
            .sort_by_file_name()
            .into_iter();
        while let Some(item) = walk.next() {
            let item = match item {
                Ok(item) => item,
                Err(error) => {
                    skip_walk_error(notes, repo, source, &error);
                    continue;
                }
            };
            let Ok(rel) = item.path().strip_prefix(repo) else {
                continue;
            };
            let kind = item.file_type();
            if rel.starts_with(WORKTREES) || (kind.is_dir() && is_repository(item.path())) {
                skip(notes, rel, kind.is_dir(), OTHER_REPO);
                if kind.is_dir() {
                    walk.skip_current_dir();
                }
            } else if kind.is_symlink() {
                skip(notes, rel, false, SYMLINK);
            } else if kind.is_file() {
                match item.metadata() {
                    Ok(meta) => {
                        bytes = bytes.saturating_add(meta.len());
                        files.push((rel.to_path_buf(), meta.len()));
                        if files.len() > left.files || bytes > left.bytes {
                            return None;
                        }
                    }
                    Err(error) => skip_walk_error(notes, repo, source, &error),
                }
            } else if !kind.is_dir() {
                skip(notes, rel, false, NOT_REGULAR);
            }
        }
    }
    Some(bytes)
}

/// Why the new worktree cannot take `rel`. Checked before git, which fails for the whole batch
/// on a path beyond a link.
fn blocker(worktree: &Path, rel: &Path) -> Option<&'static str> {
    let mut parents: Vec<&Path> = rel.ancestors().skip(1).collect();
    parents.reverse();
    for parent in parents.into_iter().filter(|p| !p.as_os_str().is_empty()) {
        match std::fs::symlink_metadata(worktree.join(parent)) {
            Ok(meta) if meta.file_type().is_symlink() => return Some(SYMLINK),
            Ok(meta) if !meta.is_dir() => return Some(EXISTS),
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => return None,
            Err(error) => return Some(reason_for(error.kind())),
        }
    }
    match std::fs::symlink_metadata(worktree.join(rel)) {
        Ok(_) => Some(EXISTS),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => Some(reason_for(error.kind())),
    }
}

fn check_ignored(
    worktree: &Path,
    candidates: &[(PathBuf, u64)],
) -> Result<HashSet<Vec<u8>>, &'static str> {
    let mut input = Vec::new();
    for (rel, _) in candidates {
        // `./` keeps a name that starts with `:` from being read as pathspec magic.
        input.extend_from_slice(b"./");
        input.extend(git_path(rel));
        input.push(0);
    }
    let mut child = git()
        .args(["check-ignore", "-z", "--stdin"])
        .current_dir(worktree)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| CANNOT_CHECK)?;
    let stdin = child.stdin.take();
    // Git answers while it reads, so writing on this thread could fill both pipes and block.
    let output = std::thread::scope(|scope| {
        scope.spawn(move || {
            if let Some(mut stdin) = stdin {
                // A git that stopped early shows in its exit status.
                let _ = stdin.write_all(&input);
            }
        });
        child.wait_with_output()
    })
    .map_err(|_| CANNOT_CHECK)?;
    // 1 means that no path is ignored.
    if !matches!(output.status.code(), Some(0 | 1)) {
        return Err(CANNOT_CHECK);
    }
    Ok(output
        .stdout
        .split(|byte| *byte == 0)
        .filter_map(|name| name.strip_prefix(b"./"))
        .map(<[u8]>::to_vec)
        .collect())
}

fn make_folders(repo: &Path, worktree: &Path, rel: &Path) -> std::io::Result<u32> {
    let mut folders: Vec<&Path> = rel.ancestors().skip(1).collect();
    folders.reverse();
    // Git does not keep folder modes, so a folder of the branch may be more open than the
    // original; the file below it then gives up what the folder let in.
    let mut denied = 0;
    for folder in folders.into_iter().filter(|p| !p.as_os_str().is_empty()) {
        let original = repo.join(folder);
        let target = worktree.join(folder);
        if std::fs::symlink_metadata(&target).is_err() {
            fs_guard::make_folder_without_symlinks(&target, &original)?;
        }
        denied |= fs_guard::classes_let_in(&original, &target)?;
    }
    Ok(denied)
}

fn reason_for(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::PermissionDenied => DENIED,
        _ => NOT_COPIED,
    }
}

fn skip(skipped: &mut Vec<Skipped>, rel: &Path, is_dir: bool, reason: &str) {
    let mut path = String::from_utf8_lossy(&git_path(rel)).into_owned();
    if is_dir {
        path.push('/');
    }
    skipped.push(Skipped {
        path,
        reason: reason.to_string(),
    });
}

fn skip_walk_error(skipped: &mut Vec<Skipped>, repo: &Path, folder: &Path, error: &walkdir::Error) {
    let rel = error
        .path()
        .and_then(|path| path.strip_prefix(repo).ok())
        .unwrap_or(folder);
    let kind = error
        .io_error()
        .map_or(ErrorKind::Other, std::io::Error::kind);
    skip(skipped, rel, false, reason_for(kind));
}

/// `rel` with `/` between its names, as git reads and prints it.
fn git_path(rel: &Path) -> Vec<u8> {
    rel.components()
        .map(|name| name.as_os_str().as_encoded_bytes())
        .collect::<Vec<_>>()
        .join(&b'/')
}

#[cfg(unix)]
fn path_from_git(name: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(std::ffi::OsStr::from_bytes(name))
}

#[cfg(not(unix))]
fn path_from_git(name: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(name).into_owned())
}

// A child of this module, because a second include listener would silence the tests that
// installed the first one.
#[cfg(all(test, unix))]
#[path = "../worktree_include_review_tests.rs"]
mod review_tests;
