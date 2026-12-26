use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

pub struct ProjectNoteOutcome {
    pub path: PathBuf,
    pub created: bool,
}

/// For a path that was vetted just before: no component may be a link, so one swapped in after
/// the check fails with a symlink refusal instead of redirecting the write.
pub fn create_project_note_at(
    target: &Path,
    workspace_name: &str,
    workspace_path: &Path,
) -> Result<ProjectNoteOutcome> {
    let body = render_template(workspace_name, workspace_path);
    match crate::fs_guard::create_new_without_symlinks(target, body.as_bytes()) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Ok(ProjectNoteOutcome {
                path: target.to_path_buf(),
                created: false,
            });
        }
        Err(error) => {
            return Err(error).with_context(|| format!("writing {}", target.display()));
        }
    }
    Ok(ProjectNoteOutcome {
        path: target.to_path_buf(),
        created: true,
    })
}

fn render_template(name: &str, workspace_path: &Path) -> String {
    let abs = workspace_path.display().to_string();
    let encoded = encode_uri_component(&abs);
    let link = format!("nergal://open-workspace?path={encoded}");
    format!(
        "# {name}\n\n## Workspace\n\n[Open in Nergal]({link})\n\n`{abs}`\n\n## Decisions\n\n## Log\n"
    )
}

pub(crate) fn encode_uri_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn create_writes_template_when_absent() {
        let dir = tempfile::tempdir().unwrap();
        let target = dunce::canonicalize(dir.path())
            .unwrap()
            .join("Projects/demo/index.md");
        let out = create_project_note_at(&target, "demo", Path::new("/home/user/demo")).unwrap();
        assert!(out.created);
        assert!(out.path.exists());
        let body = std::fs::read_to_string(&out.path).unwrap();
        assert!(body.contains("# demo"));
        assert!(body.contains("`/home/user/demo`"));
        assert!(body.contains("nergal://open-workspace?path=%2Fhome%2Fuser%2Fdemo"));
        assert!(body.contains("[Open in Nergal]"));
        assert!(body.contains("## Workspace"));
        assert!(body.contains("## Decisions"));
        assert!(body.contains("## Log"));
    }

    #[test]
    fn encode_uri_component_preserves_unreserved() {
        assert_eq!(encode_uri_component("abc-DEF_123.~"), "abc-DEF_123.~");
    }

    #[test]
    fn encode_uri_component_percent_encodes_slashes_and_spaces() {
        assert_eq!(
            encode_uri_component("/home/user/my project"),
            "%2Fhome%2Fuser%2Fmy%20project"
        );
    }

    #[test]
    fn create_skips_overwrite_when_present() {
        let dir = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap();
        let project_dir = root.join("Projects").join("demo");
        std::fs::create_dir_all(&project_dir).unwrap();
        let target = project_dir.join("index.md");
        std::fs::write(&target, "pre-existing").unwrap();
        let out = create_project_note_at(&target, "demo", Path::new("/x")).unwrap();
        assert!(!out.created);
        assert_eq!(std::fs::read_to_string(&out.path).unwrap(), "pre-existing");
    }

    #[cfg(unix)]
    #[test]
    fn create_never_follows_or_truncates_what_appears_at_the_target() {
        let dir = tempfile::tempdir().unwrap();
        let aimed_at = dir.path().join("elsewhere.md");
        let target = dir.path().join("index.md");
        std::os::unix::fs::symlink(&aimed_at, &target).unwrap();

        let out = create_project_note_at(&target, "demo", Path::new("/x")).unwrap();

        assert!(!out.created);
        assert!(!aimed_at.exists(), "the link was followed");
    }

    #[cfg(unix)]
    #[test]
    fn create_refuses_a_parent_swapped_for_a_link_after_the_check() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.join("Projects")).unwrap();
        let target = root.join("Projects").join("demo").join("index.md");

        let Err(error) = create_project_note_at(&target, "demo", Path::new("/x")) else {
            panic!("the swapped parent was followed");
        };

        let refused = error.chain().any(|cause| {
            cause
                .downcast_ref::<std::io::Error>()
                .is_some_and(crate::fs_guard::is_symlink_refusal)
        });
        assert!(refused, "{error:#}");
        assert!(std::fs::read_dir(outside.path()).unwrap().next().is_none());
    }

    #[cfg(unix)]
    #[test]
    fn create_creates_missing_parents_without_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let target = dunce::canonicalize(dir.path())
            .unwrap()
            .join("Projects")
            .join("demo")
            .join("index.md");

        let out = create_project_note_at(&target, "demo", Path::new("/x")).unwrap();

        assert!(out.created);
        assert!(target.is_file());
    }
}
