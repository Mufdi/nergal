use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::obsidian::config::ResolvedObsidianConfig;

pub struct ProjectNoteOutcome {
    pub path: PathBuf,
    pub created: bool,
}

pub fn create_project_note(
    cfg: &ResolvedObsidianConfig,
    workspace_name: &str,
    workspace_path: &Path,
) -> Result<ProjectNoteOutcome> {
    let vault_root = cfg
        .vault_root
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("vault_root is not configured"))?;
    let target = Path::new(vault_root)
        .join("Projects")
        .join(slugify_for_vault(workspace_name))
        .join("index.md");
    create_project_note_in_vault(&target, workspace_name, workspace_path)
}

/// The window path: the vault may sit behind a link the user chose, so the folders that exist
/// are resolved first and only the part that is created afterwards is walked without links.
pub fn create_project_note_in_vault(
    target: &Path,
    workspace_name: &str,
    workspace_path: &Path,
) -> Result<ProjectNoteOutcome> {
    create_project_note_at(
        &resolve_existing_prefix(target),
        workspace_name,
        workspace_path,
    )
}

fn resolve_existing_prefix(target: &Path) -> PathBuf {
    let mut tail = Vec::new();
    let mut cursor = target;
    while let (Some(parent), Some(name)) = (cursor.parent(), cursor.file_name()) {
        if let Ok(mut resolved) = dunce::canonicalize(cursor) {
            resolved.extend(tail.iter().rev());
            return resolved;
        }
        tail.push(name);
        cursor = parent;
    }
    target.to_path_buf()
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

pub fn suggested_layout_paths(
    cfg: &ResolvedObsidianConfig,
    workspace_name: &str,
) -> Result<(String, String)> {
    let vault_root = cfg
        .vault_root
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("vault_root is not configured"))?;
    let slug = slugify_for_vault(workspace_name);
    let project_dir = Path::new(vault_root).join("Projects").join(&slug);
    let log = project_dir.join("log.md");
    let mocs = project_dir.join("MOCs");
    if log.to_str().is_none() || mocs.to_str().is_none() {
        bail!("non-utf8 path produced from vault_root");
    }
    Ok((log.display().to_string(), mocs.display().to_string()))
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

// File-system safe slug: keep alphanumerics, hyphens, underscores, dots; the
// vault uses these as directory names so spaces and other punctuation are
// flattened to dashes. Diacritics are stripped to avoid case-sensitivity
// headaches across rsync/dropbox/git-on-mac surfaces of the vault.
pub(crate) fn slugify_for_vault(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        let mapped = match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'Á' | 'À' | 'Ä' | 'Â' | 'Ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'Ó' | 'Ò' | 'Ö' | 'Ô' | 'Õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
            'ñ' | 'Ñ' => 'n',
            'ç' | 'Ç' => 'c',
            c => c,
        };
        if mapped.is_alphanumeric() || mapped == '-' || mapped == '_' || mapped == '.' {
            out.push(mapped);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::obsidian::config::ObsidianConfig;

    fn cfg_with_vault(root: &str) -> ResolvedObsidianConfig {
        ObsidianConfig {
            vault_root: Some(root.into()),
            ..ObsidianConfig::defaults()
        }
    }

    #[test]
    fn slug_strips_diacritics_and_spaces() {
        assert_eq!(slugify_for_vault("Niño Volador"), "Nino-Volador");
        assert_eq!(slugify_for_vault("é à ñ"), "e-a-n");
    }

    #[test]
    fn slug_trims_leading_trailing_dashes() {
        assert_eq!(slugify_for_vault(" foo bar "), "foo-bar");
        assert_eq!(slugify_for_vault("!!!hello!!!"), "hello");
    }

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

    #[test]
    fn suggested_paths_under_project_dir() {
        let cfg = cfg_with_vault("/home/user/Vault");
        let (log, mocs) = suggested_layout_paths(&cfg, "demo").unwrap();
        // Suggested paths are internal fs paths — native `\` on Windows; normalize.
        assert_eq!(
            log.replace('\\', "/"),
            "/home/user/Vault/Projects/demo/log.md"
        );
        assert_eq!(
            mocs.replace('\\', "/"),
            "/home/user/Vault/Projects/demo/MOCs"
        );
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

    #[cfg(unix)]
    #[test]
    fn the_window_path_still_works_when_the_vault_root_is_a_link() {
        let real = tempfile::tempdir().unwrap();
        let holder = tempfile::tempdir().unwrap();
        let link = holder.path().join("vault-link");
        std::os::unix::fs::symlink(real.path(), &link).unwrap();
        let cfg = cfg_with_vault(link.to_str().unwrap());

        let out = create_project_note(&cfg, "demo", Path::new("/x")).unwrap();

        assert!(out.created);
        assert!(real.path().join("Projects/demo/index.md").is_file());
    }
}
