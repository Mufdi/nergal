use std::path::{Component, Path};

use tauri::State;

use super::files::{SaveOutcome, is_gone, resolve_save_target, save_if_unchanged};
use super::shared::resolve_openspec_dir;
use crate::db::SharedDb;

// -- OpenSpec commands --

/// A single OpenSpec capability spec entry.
#[derive(Clone, serde::Serialize)]
pub struct SpecEntry {
    pub name: String,
    pub path: String,
}

/// An OpenSpec change with its artifacts.
#[derive(Clone, serde::Serialize)]
pub struct OpenSpecChange {
    pub name: String,
    pub status: String,
    pub created: String,
    pub artifacts: Vec<String>,
    pub tabs: Vec<String>,
    pub specs: Vec<SpecEntry>,
}

const SPECS_TAB: &str = "specs";

fn yaml_scalar(value: &str) -> &str {
    let value = value.trim();
    for quote in ['"', '\''] {
        if let Some(rest) = value.strip_prefix(quote) {
            return rest.split(quote).next().unwrap_or(rest);
        }
    }
    value.split(" #").next().unwrap_or(value).trim_end()
}

/// Tab keys that the schema definition declares, in its order. Empty means the default order.
fn declared_tabs(openspec_dir: &std::path::Path, change_yaml: &str) -> Vec<String> {
    let Some(schema) = change_yaml
        .lines()
        .find_map(|l| l.strip_prefix("schema:"))
        .map(yaml_scalar)
    else {
        return Vec::new();
    };
    // The name comes from a repository file and becomes part of a path.
    let safe = !schema.is_empty()
        && schema
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    // Its definition puts specs second; these changes keep the default order.
    if !safe || schema == "spec-driven-impl" {
        return Vec::new();
    }
    let definition = openspec_dir
        .join("schemas")
        .join(schema)
        .join("schema.yaml");
    let Ok(definition) = std::fs::read_to_string(definition) else {
        return Vec::new();
    };

    let generates: Vec<(usize, &str)> = definition
        .lines()
        // A top-level description block may quote a `generates:` line of its own.
        .skip_while(|line| !line.starts_with("artifacts:"))
        .filter_map(|line| {
            let key = line.trim_start();
            let key = key.strip_prefix("- ").unwrap_or(key).trim_start();
            let value = key.strip_prefix("generates:")?;
            Some((line.len() - key.len(), yaml_scalar(value)))
        })
        .collect();
    // Deeper occurrences are text inside an `instruction:` block.
    let indent = generates.iter().map(|(indent, _)| *indent).min();

    generates
        .into_iter()
        .filter(|(i, _)| Some(*i) == indent)
        .filter_map(|(_, value)| {
            if value.starts_with("specs/") {
                Some(SPECS_TAB.to_string())
            } else {
                value.strip_suffix(".md").map(str::to_string)
            }
        })
        .collect()
}

/// The files decide which tabs exist; the schema only orders them.
fn order_tabs(declared: Vec<String>, artifacts: &[String], has_specs: bool) -> Vec<String> {
    let mut available = artifacts.to_vec();
    if has_specs {
        available.push(SPECS_TAB.to_string());
    }
    let mut tabs: Vec<String> = Vec::with_capacity(available.len());
    let declared = declared.into_iter().filter(|key| available.contains(key));
    for key in declared.chain(available.iter().cloned()) {
        if !tabs.contains(&key) {
            tabs.push(key);
        }
    }
    tabs
}

fn scan_change_dir(
    dir: &std::path::Path,
    status: &str,
    openspec_dir: &std::path::Path,
) -> Option<OpenSpecChange> {
    if !dir.is_dir() {
        return None;
    }
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    if name.starts_with('.') {
        return None;
    }

    let change_yaml = std::fs::read_to_string(dir.join(".openspec.yaml")).unwrap_or_default();
    let created = change_yaml
        .lines()
        .find(|l| l.starts_with("created:"))
        .map(|l| l.trim_start_matches("created:").trim().to_string())
        .unwrap_or_default();

    // Scan all .md files in the change directory as artifacts
    let mut artifacts = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries {
            let Ok(entry) = entry else { continue };
            let path = entry.path();
            if path.is_file()
                && let Some(ext) = path.extension()
                && ext == "md"
                && let Some(name) = path.file_stem().and_then(|s| s.to_str())
            {
                artifacts.push(name.to_string());
            }
        }
    }
    // Stable ordering: proposal first, then design, implementation, tasks, rest alphabetically
    let priority = |name: &str| -> usize {
        match name {
            "proposal" => 0,
            "design" => 1,
            "implementation" => 2,
            "tasks" => 3,
            _ => 4,
        }
    };
    artifacts.sort_by(|a, b| priority(a).cmp(&priority(b)).then_with(|| a.cmp(b)));

    let mut specs = Vec::new();
    let specs_dir = dir.join("specs");
    if specs_dir.is_dir()
        && let Ok(entries) = std::fs::read_dir(&specs_dir)
    {
        for entry in entries {
            let Ok(entry) = entry else { continue };
            let path = entry.path();
            if path.is_dir() && path.join("spec.md").exists() {
                let spec_name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let spec_path = format!("specs/{spec_name}/spec.md");
                specs.push(SpecEntry {
                    name: spec_name,
                    path: spec_path,
                });
            }
        }
    }
    specs.sort_by(|a, b| a.name.cmp(&b.name));

    let tabs = order_tabs(
        declared_tabs(openspec_dir, &change_yaml),
        &artifacts,
        !specs.is_empty(),
    );

    Some(OpenSpecChange {
        name,
        status: status.to_string(),
        created,
        artifacts,
        tabs,
        specs,
    })
}

/// List all OpenSpec changes (active + archived) for a session's project.
#[tauri::command]
pub fn list_openspec_changes(
    db: State<'_, SharedDb>,
    session_id: String,
) -> Result<Vec<OpenSpecChange>, String> {
    openspec_list_core(db.inner(), &session_id)
}

pub(crate) fn openspec_list_core(
    db: &SharedDb,
    session_id: &str,
) -> Result<Vec<OpenSpecChange>, String> {
    let openspec_dir = {
        let db = db.lock().map_err(|e| e.to_string())?;
        resolve_openspec_dir(&db, session_id)?
    };
    let changes_dir = openspec_dir.join("changes");

    if !changes_dir.exists() {
        return Ok(vec![]);
    }

    let mut changes = Vec::new();

    // Scan active changes (direct children of changes/)
    if let Ok(entries) = std::fs::read_dir(&changes_dir) {
        for entry in entries {
            let Ok(entry) = entry else { continue };
            let path = entry.path();
            if path.file_name().map(|n| n == "archive").unwrap_or(false) {
                continue;
            }
            if let Some(change) = scan_change_dir(&path, "active", &openspec_dir) {
                changes.push(change);
            }
        }
    }

    // Scan archived changes
    let archive_dir = changes_dir.join("archive");
    if archive_dir.is_dir()
        && let Ok(entries) = std::fs::read_dir(&archive_dir)
    {
        for entry in entries {
            let Ok(entry) = entry else { continue };
            if let Some(change) = scan_change_dir(&entry.path(), "archived", &openspec_dir) {
                changes.push(change);
            }
        }
    }

    // Also scan master specs as a virtual "specs" entry
    let master_dir = openspec_dir.join("specs");
    if master_dir.is_dir() {
        let mut master_specs = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&master_dir) {
            for entry in entries {
                let Ok(entry) = entry else { continue };
                let path = entry.path();
                if path.is_dir() && path.join("spec.md").exists() {
                    let spec_name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    master_specs.push(SpecEntry {
                        name: spec_name.clone(),
                        path: format!("specs/{spec_name}/spec.md"),
                    });
                }
            }
        }
        master_specs.sort_by(|a, b| a.name.cmp(&b.name));
        if !master_specs.is_empty() {
            changes.push(OpenSpecChange {
                name: "_master".to_string(),
                status: "master".to_string(),
                created: String::new(),
                artifacts: Vec::new(),
                tabs: vec![SPECS_TAB.to_string()],
                specs: master_specs,
            });
        }
    }

    // Active first, then archived, then master; within each group, sort by name
    changes.sort_by(|a, b| a.status.cmp(&b.status).then(a.name.cmp(&b.name)));

    Ok(changes)
}

/// Resolve an artifact's path within an OpenSpec change: master specs live at
/// `openspec_dir/specs/`, everything else tries the active `changes/` dir
/// first and falls back to `changes/archive/` (a change moves there once
/// shipped, so the same `change_name` must keep resolving after archival).
/// Every join goes through `fs_guard::resolve_within_base` so `artifact_path`
/// (and `change_name`) can't traverse outside their base.
fn resolve_artifact_path(
    openspec_dir: &std::path::Path,
    change_name: &str,
    artifact_path: &str,
) -> Result<std::path::PathBuf, String> {
    if change_name == "_master" {
        return crate::fs_guard::resolve_within_base(openspec_dir, artifact_path);
    }
    let changes_dir = openspec_dir.join("changes");
    let active_dir = crate::fs_guard::resolve_within_base(&changes_dir, change_name)?;
    let change_dir = if active_dir.exists() {
        active_dir
    } else {
        let archive_dir = changes_dir.join("archive");
        crate::fs_guard::resolve_within_base(&archive_dir, change_name)?
    };
    crate::fs_guard::resolve_within_base(&change_dir, artifact_path)
}

/// An unreadable folder is an error, never a missing one: the panel takes "missing" as a deletion.
fn is_missing(path: &Path) -> Result<bool, String> {
    match std::fs::metadata(path) {
        Ok(_) => Ok(false),
        Err(e) if is_gone(&e) => Ok(true),
        Err(e) => Err(format!("failed to read {}: {e}", path.display())),
    }
}

/// For a change that has no folder, where there is no base to resolve the artifact against.
fn refuse_climbing(artifact_path: &str) -> Result<(), String> {
    let plain = Path::new(artifact_path)
        .components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
    if plain {
        Ok(())
    } else {
        Err("path escapes the change folder".into())
    }
}

/// `Ok(None)` only for a file or a change that is not there.
fn read_artifact_if_present(
    openspec_dir: &Path,
    change_name: &str,
    artifact_path: &str,
) -> Result<Option<String>, String> {
    if change_name != "_master" {
        let changes_dir = openspec_dir.join("changes");
        let active_dir = crate::fs_guard::resolve_within_base(&changes_dir, change_name)?;
        // Asked here because `resolve_artifact_path` fails for a change with no folder at all.
        if is_missing(&active_dir)? && is_missing(&changes_dir.join("archive").join(change_name))? {
            refuse_climbing(artifact_path)?;
            return Ok(None);
        }
    }
    let file_path = resolve_artifact_path(openspec_dir, change_name, artifact_path)?;
    match std::fs::read_to_string(&file_path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if is_gone(&e) => Ok(None),
        Err(e) => Err(format!("failed to read {}: {e}", file_path.display())),
    }
}

/// The window save: only over `expected`, only a `.md` file of an active change, no new folder.
pub(crate) fn write_artifact_guarded(
    openspec_dir: &Path,
    change_name: &str,
    artifact_path: &str,
    content: &str,
    expected: Option<&str>,
) -> Result<SaveOutcome, String> {
    let markdown = |p: &Path| p.extension().is_some_and(|e| e == "md");
    let refused = || "only Markdown artifacts can be saved".to_string();
    if change_name == "_master" {
        return Err("master specs are read-only".into());
    }
    if !markdown(Path::new(artifact_path)) {
        return Err(refused());
    }

    // Judged after resolution: a name can spell the archive, or all of `changes`, in many ways.
    let changes_dir = openspec_dir.join("changes");
    let change_dir = crate::fs_guard::resolve_within_base(&changes_dir, change_name)?;
    let changes_dir = dunce::canonicalize(&changes_dir)
        .map_err(|e| format!("failed to read the changes folder: {e}"))?;
    if change_dir.parent() != Some(changes_dir.as_path())
        || change_dir.file_name().is_none_or(|name| name == "archive")
    {
        return Err("only an active change can be edited".into());
    }

    if is_missing(&change_dir)? {
        refuse_climbing(artifact_path)?;
        return match expected {
            Some(_) => Ok(SaveOutcome::Missing),
            None => Err("the folder of the change no longer exists".into()),
        };
    }
    // The end of a link chain may carry another extension than its name.
    if let Some((_, target)) = resolve_save_target(&change_dir, artifact_path)?
        && !markdown(&target)
    {
        return Err(refused());
    }
    save_if_unchanged(&change_dir, artifact_path, content, expected, None)
}

/// Read a specific artifact file from an OpenSpec change.
#[tauri::command]
pub async fn read_openspec_artifact(
    db: State<'_, SharedDb>,
    session_id: String,
    change_name: String,
    artifact_path: String,
) -> Result<Option<String>, String> {
    let db = db.inner().clone();
    tokio::task::spawn_blocking(move || {
        let openspec_dir = openspec_dir_of(&db, &session_id)?;
        read_artifact_if_present(&openspec_dir, &change_name, &artifact_path)
    })
    .await
    .map_err(|e| e.to_string())?
}

pub(crate) fn openspec_dir_of(
    db: &SharedDb,
    session_id: &str,
) -> Result<std::path::PathBuf, String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    resolve_openspec_dir(&db, session_id)
}

/// `./archive/x` and `archive/x` name the same directory, so `.` components are dropped first.
pub(crate) fn is_archived_change(change_name: &str) -> bool {
    std::path::Path::new(change_name)
        .components()
        .find(|c| !matches!(c, std::path::Component::CurDir))
        .is_some_and(|c| c.as_os_str() == "archive")
}

pub(crate) fn writable_artifact_path(
    openspec_dir: &std::path::Path,
    change_name: &str,
    artifact_path: &str,
) -> Result<std::path::PathBuf, String> {
    if change_name == "_master" {
        return Err("master specs are read-only".into());
    }
    let changes_dir = openspec_dir.join("changes");
    let change_dir = crate::fs_guard::resolve_within_base(&changes_dir, change_name)?;

    if !change_dir.exists() {
        return Err("change not found or is archived".into());
    }

    crate::fs_guard::resolve_within_base(&change_dir, artifact_path)
}

pub(crate) fn read_artifact_path(
    openspec_dir: &std::path::Path,
    change_name: &str,
    artifact_path: &str,
) -> Result<std::path::PathBuf, String> {
    resolve_artifact_path(openspec_dir, change_name, artifact_path)
}

/// The agent write. It creates the missing folders, which a new capability spec needs, and compares
/// nothing. `no_follow` is the ctl form.
pub(crate) fn write_artifact_with(
    file_path: &std::path::Path,
    content: &str,
    no_follow: bool,
) -> Result<(), String> {
    if let Some(parent) = file_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("failed to create directory: {e}"))?;
    }

    crate::fs_guard::write_file(file_path, content.as_bytes(), no_follow)
        .map_err(|e| format!("failed to write {}: {e}", file_path.display()))
}

#[tauri::command]
pub(crate) async fn write_openspec_artifact(
    db: State<'_, SharedDb>,
    session_id: String,
    change_name: String,
    artifact_path: String,
    content: String,
    expected: Option<String>,
) -> Result<SaveOutcome, String> {
    let db = db.inner().clone();
    tokio::task::spawn_blocking(move || {
        let openspec_dir = openspec_dir_of(&db, &session_id)?;
        write_artifact_guarded(
            &openspec_dir,
            &change_name,
            &artifact_path,
            &content,
            expected.as_deref(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The OpenSpec dir override for a workspace, plus the computed default
/// (`<repo>/openspec`) so the settings field can prefill it. `configured` is
/// None when the workspace uses the default.
#[derive(serde::Serialize)]
pub struct OpenSpecDirInfo {
    pub configured: Option<String>,
    pub default_dir: String,
}

#[tauri::command]
pub fn get_workspace_openspec_dir(
    db: State<'_, SharedDb>,
    workspace_id: String,
) -> Result<OpenSpecDirInfo, String> {
    openspec_dirs_core(db.inner(), &workspace_id)
}

pub(crate) fn openspec_dirs_core(
    db: &SharedDb,
    workspace_id: &str,
) -> Result<OpenSpecDirInfo, String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    let repo_path = db
        .workspace_repo_path(workspace_id)
        .map_err(|e| e.to_string())?
        .ok_or("workspace not found")?;
    let configured = db
        .get_workspace_openspec_dir(workspace_id)
        .map_err(|e| e.to_string())?;
    Ok(OpenSpecDirInfo {
        configured,
        default_dir: repo_path.join("openspec").display().to_string(),
    })
}

/// Set (empty/whitespace → clear to default) the workspace OpenSpec override.
#[tauri::command]
pub fn set_workspace_openspec_dir(
    db: State<'_, SharedDb>,
    workspace_id: String,
    openspec_dir: Option<String>,
) -> Result<(), String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    db.set_workspace_openspec_dir(&workspace_id, openspec_dir.as_deref())
        .map_err(|e| e.to_string())
}

/// The plans-dir override for a workspace, plus the computed default
/// (auto-resolved `plansDirectory` for the workspace's repo path) so the
/// settings field can show what Nergal resolved. `configured` is None when
/// the workspace uses the auto-detected default.
#[derive(serde::Serialize)]
pub struct PlansDirInfo {
    pub configured: Option<String>,
    pub default_dir: String,
}

#[tauri::command]
pub fn get_workspace_plans_dir(
    db: State<'_, SharedDb>,
    workspace_id: String,
) -> Result<PlansDirInfo, String> {
    let (repo_path, configured) = {
        let db = db.lock().map_err(|e| e.to_string())?;
        let repo_path = db
            .workspace_repo_path(&workspace_id)
            .map_err(|e| e.to_string())?
            .ok_or("workspace not found")?;
        let configured = db
            .get_workspace_plans_dir(&workspace_id)
            .map_err(|e| e.to_string())?;
        (repo_path, configured)
    }; // guard dropped here — resolve_cc_plans_directory reads settings.json files
    Ok(PlansDirInfo {
        configured,
        default_dir: crate::agents::claude_code::resolve_cc_plans_directory(&repo_path)
            .display()
            .to_string(),
    })
}

/// Set (empty/whitespace → clear to default) the workspace plans-dir override.
#[tauri::command]
pub fn set_workspace_plans_dir(
    db: State<'_, SharedDb>,
    workspace_id: String,
    plans_dir: Option<String>,
) -> Result<(), String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    db.set_workspace_plans_dir(&workspace_id, plans_dir.as_deref())
        .map_err(|e| e.to_string())
}

/// Re-target the OpenSpec file watcher at a session's resolved openspec dir so
/// `openspec:changed` fires for external edits too. The frontend calls this
/// when the active session changes and right after the override is saved.
#[tauri::command]
pub fn watch_openspec_for_session(
    db: State<'_, SharedDb>,
    watcher: State<'_, crate::openspec::SharedOpenSpecWatcher>,
    session_id: String,
) -> Result<(), String> {
    let dir = {
        let db = db.lock().map_err(|e| e.to_string())?;
        resolve_openspec_dir(&db, &session_id)?
    };
    watcher
        .lock()
        .map_err(|e| e.to_string())?
        .retarget(&dir)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "openspec_tabs_tests.rs"]
mod tabs_tests;

#[cfg(test)]
#[path = "openspec_artifact_tests.rs"]
mod artifact_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_comments_and_top_level_text_do_not_change_the_tab_order() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("schemas/lean");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("schema.yaml"),
            "name: lean\ndescription: |\n  generates: tasks.md\nartifacts:\n  - id: plan\n    generates: plan.md # the plan\n  - id: specs\n    generates: \"specs/**/*.md\" # behaviour\n  - id: tasks\n    generates: tasks.md\n",
        )
        .unwrap();

        assert_eq!(
            declared_tabs(tmp.path(), "schema: lean # the short one\n"),
            ["plan", "specs", "tasks"]
        );
    }
    use std::fs;

    fn write_file(path: &std::path::Path, content: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    #[test]
    fn active_dir_hit() {
        let tmp = tempfile::tempdir().unwrap();
        write_file(&tmp.path().join("changes/my-change/proposal.md"), "active");

        let resolved = resolve_artifact_path(tmp.path(), "my-change", "proposal.md").unwrap();
        assert_eq!(fs::read_to_string(resolved).unwrap(), "active");
    }

    #[test]
    fn archive_fallback_when_active_missing() {
        let tmp = tempfile::tempdir().unwrap();
        write_file(
            &tmp.path().join("changes/archive/my-change/proposal.md"),
            "archived",
        );

        let resolved = resolve_artifact_path(tmp.path(), "my-change", "proposal.md").unwrap();
        assert_eq!(fs::read_to_string(resolved).unwrap(), "archived");
    }

    #[test]
    fn master_resolves_against_openspec_dir() {
        let tmp = tempfile::tempdir().unwrap();
        write_file(&tmp.path().join("specs/my-cap/spec.md"), "master");

        let resolved =
            resolve_artifact_path(tmp.path(), "_master", "specs/my-cap/spec.md").unwrap();
        assert_eq!(fs::read_to_string(resolved).unwrap(), "master");
    }

    #[test]
    fn traversal_is_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        write_file(&tmp.path().join("changes/my-change/proposal.md"), "active");

        let result = resolve_artifact_path(tmp.path(), "my-change", "../../../etc/passwd");
        assert!(result.is_err());
    }
}
