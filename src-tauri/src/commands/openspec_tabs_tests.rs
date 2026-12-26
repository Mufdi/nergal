use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::*;
use crate::ctl::fake_host::session_row;
use crate::db::{Database, SharedDb};

const SPEC_LEAN: &str = "name: spec-lean
version: 1
artifacts:
  - id: proposal
    generates: proposal.md
    instruction: |
      An example that is not a declaration:
        generates: tasks.md
  - id: specs
    generates: \"specs/**/*.md\"
  - id: plan
    generates: plan.md
  - id: tasks
    generates: tasks.md
";

const SPEC_DRIVEN_IMPL: &str = "name: spec-driven-impl
artifacts:
  - id: proposal
    generates: proposal.md
  - id: specs
    generates: specs/**/*.md
  - id: design
    generates: design.md
  - id: implementation
    generates: implementation.md
  - id: tasks
    generates: tasks.md
";

const RESEARCH_FIRST: &str = "name: research-first
artifacts:
  - id: research
    generates: 'research.md'
  - id: proposal
    generates: \"proposal.md\"
  - id: tasks
    generates: tasks.md
";

struct Project {
    _tmp: tempfile::TempDir,
    openspec: PathBuf,
}

impl Project {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let openspec = tmp.path().join("openspec");
        std::fs::create_dir_all(openspec.join("changes")).unwrap();
        Self {
            _tmp: tmp,
            openspec,
        }
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.openspec.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    fn schema(&self, name: &str, definition: &str) {
        self.write(&format!("schemas/{name}/schema.yaml"), definition);
    }

    fn change(&self, dir: &str, schema_line: Option<&str>, files: &[&str]) {
        if let Some(schema) = schema_line {
            self.write(
                &format!("{dir}/.openspec.yaml"),
                &format!("schema: {schema}\ncreated: 2026-12-01\n"),
            );
        }
        for file in files {
            self.write(&format!("{dir}/{file}"), "body");
        }
    }

    fn list(&self) -> Vec<OpenSpecChange> {
        list_from(&self.openspec)
    }

    fn tabs(&self, name: &str) -> Vec<String> {
        self.list()
            .into_iter()
            .find(|c| c.name == name)
            .unwrap()
            .tabs
    }
}

fn list_from(openspec: &Path) -> Vec<OpenSpecChange> {
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    {
        let db = db.lock().unwrap();
        let repo = openspec.parent().unwrap().to_string_lossy();
        db.create_workspace("W1", "W1", &repo).unwrap();
        db.create_session(&session_row("S1", "W1", "S1")).unwrap();
        db.set_workspace_openspec_dir("W1", Some(&openspec.to_string_lossy()))
            .unwrap();
    }
    openspec_list_core(&db, "S1").unwrap()
}

#[test]
fn spec_lean_change_shows_its_tabs_in_schema_order() {
    let project = Project::new();
    project.schema("spec-lean", SPEC_LEAN);
    project.change(
        "changes/lean",
        Some("spec-lean"),
        &["proposal.md", "plan.md", "tasks.md", "specs/cap/spec.md"],
    );

    assert_eq!(project.tabs("lean"), ["proposal", "specs", "plan", "tasks"]);
}

#[test]
fn custom_schema_sets_its_own_order() {
    let project = Project::new();
    project.schema("research-first", RESEARCH_FIRST);
    project.change(
        "changes/study",
        Some("\"research-first\""),
        &["proposal.md", "research.md", "tasks.md"],
    );

    assert_eq!(project.tabs("study"), ["research", "proposal", "tasks"]);
}

#[test]
fn files_outside_the_schema_stay_reachable() {
    let project = Project::new();
    project.schema("spec-lean", SPEC_LEAN);
    project.change(
        "changes/lean",
        Some("spec-lean"),
        &[
            "proposal.md",
            "plan.md",
            "tasks.md",
            "specs/a/spec.md",
            "README.md",
            "design.md",
        ],
    );

    assert_eq!(
        project.tabs("lean"),
        ["proposal", "specs", "plan", "tasks", "design", "README"]
    );
}

#[test]
fn missing_artifact_has_no_tab() {
    let project = Project::new();
    project.schema("spec-lean", SPEC_LEAN);
    project.change(
        "changes/lean",
        Some("spec-lean"),
        &["proposal.md", "tasks.md"],
    );

    assert_eq!(project.tabs("lean"), ["proposal", "tasks"]);
}

#[test]
fn archived_change_follows_its_schema() {
    let project = Project::new();
    project.schema("spec-lean", SPEC_LEAN);
    project.change(
        "changes/archive/2026-12-01-lean",
        Some("spec-lean"),
        &["proposal.md", "plan.md", "tasks.md", "specs/a/spec.md"],
    );

    assert_eq!(
        project.tabs("2026-12-01-lean"),
        ["proposal", "specs", "plan", "tasks"]
    );
}

#[test]
fn spec_driven_impl_change_keeps_the_default_order() {
    let project = Project::new();
    project.schema("spec-driven-impl", SPEC_DRIVEN_IMPL);
    project.change(
        "changes/impl",
        Some("spec-driven-impl"),
        &[
            "proposal.md",
            "design.md",
            "implementation.md",
            "tasks.md",
            "specs/a/spec.md",
        ],
    );

    assert_eq!(
        project.tabs("impl"),
        ["proposal", "design", "implementation", "tasks", "specs"]
    );
}

#[test]
fn change_without_a_declared_schema_uses_the_default_order() {
    let project = Project::new();
    project.schema("spec-lean", SPEC_LEAN);
    project.change(
        "changes/old",
        None,
        &["proposal.md", "design.md", "tasks.md", "specs/a/spec.md"],
    );

    assert_eq!(
        project.tabs("old"),
        ["proposal", "design", "tasks", "specs"]
    );
}

#[test]
fn schema_without_a_definition_uses_the_default_order() {
    let project = Project::new();
    project.change(
        "changes/plain",
        Some("spec-driven"),
        &["proposal.md", "tasks.md", "specs/a/spec.md"],
    );

    assert_eq!(project.tabs("plain"), ["proposal", "tasks", "specs"]);
}

#[test]
fn schema_name_with_a_path_is_ignored() {
    let project = Project::new();
    // `schemas/../outside` only resolves on Linux when `schemas/` exists.
    std::fs::create_dir_all(project.openspec.join("schemas")).unwrap();
    project.write(
        "outside/schema.yaml",
        "artifacts:\n  - generates: tasks.md\n  - generates: proposal.md\n",
    );
    project.change(
        "changes/sneaky",
        Some("../outside"),
        &["proposal.md", "tasks.md"],
    );

    assert_eq!(project.tabs("sneaky"), ["proposal", "tasks"]);
}

#[test]
fn master_specs_entry_has_the_specs_tab() {
    let project = Project::new();
    project.write("specs/cap/spec.md", "body");

    assert_eq!(project.tabs("_master"), ["specs"]);
}
