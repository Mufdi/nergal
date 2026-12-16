use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::linear_support::{note_text, put_vault_note};
use super::support::Ig;
use crate::config::AgentControlConfig;
use crate::ctl::commands::git_files_support::{FREE, ON, caller, reason};
use crate::linear::vault_notes::content_hash;

const FRONTMATTER_END: &str = "---\n";

fn world(control: AgentControlConfig) -> (Ig, PathBuf) {
    let ig = Ig::new(control);
    ig.gf.workspace("W1");
    ig.gf.session("S1", "W1");
    let vault = ig.seed_vault("W1");
    (ig, vault)
}

fn archived(vault: &Path) -> (PathBuf, String) {
    let text = note_text("FRI-300", "Backlog", "backlog", "\nOld body.\n");
    let path = put_vault_note(vault, "Alpha", "FRI-300", &text);
    (path, text)
}

fn frontmatter_of(text: &str) -> &str {
    let after_open = FRONTMATTER_END.len();
    let close = text[after_open..]
        .find(FRONTMATTER_END)
        .map(|at| at + after_open + FRONTMATTER_END.len())
        .unwrap();
    &text[..close]
}

async fn read(ig: &Ig, project_dir: &str, issue: &str) -> Value {
    ig.run(
        &caller("S1"),
        "linear.vault-read",
        json!({"workspace_id": "W1", "project_dir": project_dir, "issue": issue}),
    )
    .await
}

async fn write(ig: &Ig, project_dir: &str, issue: &str, body: &str, hash: &str) -> Value {
    ig.run(
        &caller("S1"),
        "linear.vault-write",
        json!({
            "workspace_id": "W1",
            "project_dir": project_dir,
            "issue": issue,
            "body": body,
            "expected_hash": hash,
        }),
    )
    .await
}

#[tokio::test]
async fn vault_commands_do_not_consult_the_mirror() {
    let (ig, vault) = world(FREE);
    let (path, text) = archived(&vault);
    assert!(
        ig.gf
            .env
            .ctx
            .with_db(|db| crate::linear::mirror::read_issues(
                db.conn(),
                &crate::linear::mirror::IssueFilter {
                    team_id: None,
                    include_stale: true
                }
            ))
            .unwrap()
            .is_empty(),
        "the mirror lists nothing"
    );

    let listed = ig
        .run(
            &caller("S1"),
            "linear.vault-list",
            json!({"workspace_id": "W1"}),
        )
        .await;
    let opened = read(&ig, "Alpha", "FRI-300").await;
    let written = write(
        &ig,
        "Alpha",
        "FRI-300",
        "\nnew text\n",
        &content_hash(&text),
    )
    .await;

    assert_eq!(listed["ok"], true, "{listed}");
    assert_eq!(opened["ok"], true, "{opened}");
    assert_eq!(written["ok"], true, "{written}");
    assert!(
        std::fs::read_to_string(path)
            .unwrap()
            .ends_with("\nnew text\n")
    );
}

#[tokio::test]
async fn list_returns_project_dir_and_hash() {
    let (ig, vault) = world(ON);
    let (_, text) = archived(&vault);

    let out = ig
        .run(
            &caller("S1"),
            "linear.vault-list",
            json!({"workspace_id": "W1"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let issues = out["result"]["issues"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(issues.len(), 1, "{out}");
    assert_eq!(issues[0]["id"], "FRI-300", "{out}");
    assert_eq!(issues[0]["project_dir"], "Alpha", "{out}");
    assert_eq!(issues[0]["hash"], content_hash(&text), "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn read_returns_the_body_the_editable_flag_and_the_hash() {
    let (ig, vault) = world(ON);
    let (_, text) = archived(&vault);

    let out = read(&ig, "Alpha", "FRI-300").await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["body"], "\nOld body.\n", "{out}");
    assert_eq!(out["result"]["editable"], true, "{out}");
    assert_eq!(out["result"]["hash"], content_hash(&text), "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn vault_list_and_read_return_paths_inside_the_vault() {
    let (ig, vault) = world(ON);
    archived(&vault);
    let canonical_vault = std::fs::canonicalize(&vault).unwrap();

    let opened = read(&ig, "Alpha", "FRI-300").await;
    let listed = ig
        .run(
            &caller("S1"),
            "linear.vault-list",
            json!({"workspace_id": "W1"}),
        )
        .await;

    let path = opened["result"]["path"].as_str().unwrap_or_default();
    assert!(
        Path::new(path).starts_with(&canonical_vault),
        "the read path is outside the vault: {opened}"
    );
    assert!(
        path.ends_with("Projects/Alpha/Linear/FRI-300.md"),
        "{opened}"
    );
    let shown = listed["result"].to_string();
    assert!(
        !shown.contains(&*canonical_vault.to_string_lossy()),
        "the list never returns an absolute path: {listed}"
    );
}

#[tokio::test]
async fn write_the_body_of_a_vault_note() {
    let (ig, vault) = world(ON);
    let (path, text) = archived(&vault);
    let hash = read(&ig, "Alpha", "FRI-300").await["result"]["hash"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    ig.gf.allow();

    let out = write(&ig, "Alpha", "FRI-300", "new text", &hash).await;

    assert_eq!(out["ok"], true, "{out}");
    let after = std::fs::read_to_string(&path).unwrap();
    assert_eq!(frontmatter_of(&after), frontmatter_of(&text));
    assert_eq!(after, format!("{}new text", frontmatter_of(&text)));
    assert_eq!(ig.gf.prompts(), 1);
    let prompts = ig.gf.host().confirm_prompts();
    assert_eq!(prompts[0].command, "linear.vault-write");
    assert!(
        prompts[0]
            .details
            .iter()
            .any(|line| line.block && line.value == "new text"),
        "the dialog shows the whole body"
    );
}

#[tokio::test]
async fn a_denied_write_changes_nothing() {
    let (ig, vault) = world(ON);
    let (path, text) = archived(&vault);
    ig.gf.deny();

    let out = write(&ig, "Alpha", "FRI-300", "new text", &content_hash(&text)).await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(std::fs::read_to_string(path).unwrap(), text);
}

#[tokio::test]
async fn a_concurrent_edit_is_not_overwritten() {
    let (ig, vault) = world(ON);
    let (path, text) = archived(&vault);
    let stale_hash = content_hash(&text);
    let edited = format!("{text}\nAdded in Obsidian.\n");
    std::fs::write(&path, &edited).unwrap();

    let out = write(&ig, "Alpha", "FRI-300", "mine", &stale_hash).await;

    assert_eq!(reason(&out), "note_changed", "{out}");
    assert_eq!(std::fs::read_to_string(path).unwrap(), edited);
}

#[tokio::test]
async fn live_issues_are_not_writable_through_the_vault() {
    let (ig, vault) = world(FREE);
    ig.seed_team_with_states("t1", &[("s1", "Done")]);
    ig.seed_issue("t1", "i1", "FRI-1");
    let text = note_text("FRI-1", "Backlog", "backlog", "\nLive body.\n");
    let path = put_vault_note(&vault, "Alpha", "FRI-1", &text);

    let out = write(&ig, "Alpha", "FRI-1", "x", &content_hash(&text)).await;
    let opened = read(&ig, "Alpha", "FRI-1").await;

    assert_eq!(reason(&out), "failed", "{out}");
    assert_eq!(std::fs::read_to_string(path).unwrap(), text);
    assert_eq!(opened["result"]["editable"], false, "{opened}");
}

#[tokio::test]
async fn a_project_directory_that_escapes_the_vault() {
    let (ig, vault) = world(FREE);
    archived(&vault);

    for dir in ["../../etc", "..", "Alpha/..", "a/b", "/etc"] {
        let opened = read(&ig, dir, "FRI-300").await;
        let written = write(&ig, dir, "FRI-300", "x", "h").await;

        assert_eq!(reason(&opened), "path_denied", "{dir}: {opened}");
        assert_eq!(reason(&written), "path_denied", "{dir}: {written}");
    }
}

#[tokio::test]
async fn a_project_directory_that_is_a_link_out_of_the_vault() {
    let (ig, vault) = world(FREE);
    let outside = ig.gf.root().join("outside");
    let text = note_text("FRI-9", "Backlog", "backlog", "\nOutside.\n");
    let linear = outside.join("Linear");
    std::fs::create_dir_all(&linear).unwrap();
    let target = linear.join("FRI-9.md");
    std::fs::write(&target, &text).unwrap();
    std::fs::create_dir_all(vault.join("Projects")).unwrap();
    std::os::unix::fs::symlink(&outside, vault.join("Projects").join("Evil")).unwrap();

    let opened = read(&ig, "Evil", "FRI-9").await;
    let written = write(&ig, "Evil", "FRI-9", "x", &content_hash(&text)).await;

    assert_eq!(reason(&opened), "path_denied", "{opened}");
    assert_eq!(reason(&written), "path_denied", "{written}");
    assert_eq!(std::fs::read_to_string(target).unwrap(), text);
}

#[tokio::test]
async fn a_workspace_without_a_vault_has_no_notes_to_reach() {
    let (ig, _vault) = world(ON);
    ig.gf.workspace("W2");

    let out = ig
        .run(
            &caller("S1"),
            "linear.vault-read",
            json!({"workspace_id": "W2", "project_dir": "Alpha", "issue": "FRI-300"}),
        )
        .await;

    assert_eq!(reason(&out), "no_vault", "{out}");
}

#[tokio::test]
async fn free_mode_writes_the_body_without_a_dialog() {
    let (ig, vault) = world(FREE);
    let (path, text) = archived(&vault);

    let out = write(&ig, "Alpha", "FRI-300", "free text", &content_hash(&text)).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert!(
        std::fs::read_to_string(path)
            .unwrap()
            .ends_with("free text")
    );
}
