use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::vault_notes::{
    VaultListing, content_hash, is_editable, list_notes, parse_note, refuse_if_live, write_body,
};

const CHANGED_ON_DISK: &str = "The note changed on disk. Reopen it to edit.";
const READ_ONLY: &str = "This note is read-only.";

fn frontmatter(id: &str, status: &str, status_type: &str, promoted_to: &str) -> String {
    let promoted = if promoted_to.is_empty() {
        "promoted_to:\n".to_string()
    } else {
        format!("promoted_to: \"{promoted_to}\"\n")
    };
    format!(
        "---\n\
type: \"linear-issue\"\n\
id: \"{id}\"\n\
aliases:\n\
\x20\x20- \"Skills browser integrado\"\n\
project: \"Nergal\"\n\
linear_status: \"{status}\"\n\
linear_status_type: \"{status_type}\"\n\
linear_priority: \"Low\"\n\
milestone: \"4 · Integraciones\"\n\
estimate: 5\n\
labels:\n\
\x20\x20- \"Feature\"\n\
assignee: \"mufdidev\"\n\
{promoted}\
---\n"
    )
}

fn backlog_note(id: &str, body: &str) -> String {
    format!("{}{}", frontmatter(id, "Backlog", "backlog", ""), body)
}

fn linear_dir(vault: &Path, project: &str) -> PathBuf {
    let dir = vault.join("Projects").join(project).join("Linear");
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn put_note(vault: &Path, project: &str, id: &str, text: &str) -> PathBuf {
    let path = linear_dir(vault, project).join(format!("{id}.md"));
    fs::write(&path, text).unwrap();
    path
}

fn err_text<T>(r: anyhow::Result<T>) -> String {
    match r {
        Ok(_) => panic!("expected an error"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn parse_reads_the_fri_469_fixture() {
    let text = backlog_note("FRI-469", "\nBody line one.\n\nBody line two.\n");
    let note = parse_note(&text).expect("valid note parses");
    assert_eq!(note.id, "FRI-469");
    assert_eq!(note.title, "Skills browser integrado");
    assert_eq!(note.project.as_deref(), Some("Nergal"));
    assert_eq!(note.linear_status.as_deref(), Some("Backlog"));
    assert_eq!(note.linear_status_type.as_deref(), Some("backlog"));
    assert_eq!(note.linear_priority.as_deref(), Some("Low"));
    assert_eq!(note.milestone.as_deref(), Some("4 · Integraciones"));
    assert_eq!(note.estimate, Some(5.0));
    assert_eq!(note.labels, vec!["Feature".to_string()]);
    assert_eq!(note.assignee.as_deref(), Some("mufdidev"));
    assert_eq!(note.promoted_to, None);
    assert_eq!(note.body, "\nBody line one.\n\nBody line two.\n");
    assert_eq!(
        &text[..note.frontmatter_len],
        frontmatter("FRI-469", "Backlog", "backlog", "")
    );
}

#[test]
fn parse_title_falls_back_to_the_id_without_aliases() {
    let text =
        "---\ntype: \"linear-issue\"\nid: \"FRI-7\"\nlinear_status_type: \"backlog\"\n---\nbody\n";
    let note = parse_note(text).expect("parses");
    assert_eq!(note.title, "FRI-7");
}

#[test]
fn parse_accepts_bare_scalars() {
    let text = "---\ntype: linear-issue\nid: FRI-8\nlinear_status: Backlog\nlinear_status_type: backlog\n---\nbody\n";
    let note = parse_note(text).expect("parses");
    assert_eq!(note.id, "FRI-8");
    assert_eq!(note.linear_status.as_deref(), Some("Backlog"));
}

#[test]
fn parse_rejects_a_note_without_a_closing_delimiter() {
    let text =
        "---\ntype: \"linear-issue\"\nid: \"FRI-1\"\nlinear_status_type: \"backlog\"\nbody text\n";
    assert!(parse_note(text).is_none());
}

#[test]
fn parse_rejects_a_foreign_type_or_a_bad_id() {
    let wrong_type = "---\ntype: \"record\"\nid: \"FRI-1\"\n---\nb\n";
    let bad_id = "---\ntype: \"linear-issue\"\nid: \"ABC-1\"\n---\nb\n";
    let no_digits = "---\ntype: \"linear-issue\"\nid: \"FRI-x\"\n---\nb\n";
    let no_frontmatter = "just text\n";
    assert!(parse_note(wrong_type).is_none());
    assert!(parse_note(bad_id).is_none());
    assert!(parse_note(no_digits).is_none());
    assert!(parse_note(no_frontmatter).is_none());
}

#[test]
fn editable_only_for_backlog_or_triage_without_promotion() {
    let editable = |status: &str, ty: &str, promoted: &str| {
        let text = format!("{}body\n", frontmatter("FRI-1", status, ty, promoted));
        is_editable(&parse_note(&text).unwrap())
    };
    assert!(editable("Backlog", "backlog", ""));
    assert!(editable("Triage", "triage", ""));
    assert!(!editable("Backlog", "backlog", "[[FRI-640]]"));
    assert!(!editable("Shipped", "completed", ""));
    assert!(!editable("Canceled", "canceled", ""));
    assert!(!editable("Todo", "unstarted", ""));
}

#[test]
fn promoted_to_value_is_parsed() {
    let text = format!(
        "{}b\n",
        frontmatter("FRI-2", "Backlog", "backlog", "[[FRI-640]]")
    );
    assert_eq!(
        parse_note(&text).unwrap().promoted_to.as_deref(),
        Some("[[FRI-640]]")
    );
}

#[test]
fn content_hash_is_stable_sha256_hex() {
    let a = content_hash("hello");
    assert_eq!(a, content_hash("hello"));
    assert_ne!(a, content_hash("hello!"));
    assert_eq!(
        a,
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
    );
}

#[test]
fn list_notes_returns_valid_notes_and_skips_malformed_ones() {
    let vault = TempDir::new().unwrap();
    put_note(
        vault.path(),
        "Nergal",
        "FRI-469",
        &backlog_note("FRI-469", "body\n"),
    );
    put_note(
        vault.path(),
        "Nergal",
        "FRI-1",
        "---\ntype: \"linear-issue\"\nid: \"FRI-1\"\nno closing delimiter\n",
    );
    put_note(
        vault.path(),
        "Nergal",
        "FRI-2",
        &backlog_note("FRI-2", "b\n"),
    );

    let mut ids: Vec<String> = list_notes(vault.path()).into_iter().map(|n| n.id).collect();
    ids.sort();
    assert_eq!(ids, vec!["FRI-2".to_string(), "FRI-469".to_string()]);
}

#[test]
fn list_notes_view_carries_properties_project_dir_and_hash() {
    let vault = TempDir::new().unwrap();
    let text = backlog_note("FRI-469", "body\n");
    put_note(vault.path(), "Nergal", "FRI-469", &text);

    let notes = list_notes(vault.path());
    assert_eq!(notes.len(), 1);
    let n = &notes[0];
    assert_eq!(n.id, "FRI-469");
    assert_eq!(n.title, "Skills browser integrado");
    assert_eq!(n.project_dir, "Nergal");
    assert_eq!(n.project.as_deref(), Some("Nergal"));
    assert_eq!(n.linear_status.as_deref(), Some("Backlog"));
    assert_eq!(n.linear_status_type.as_deref(), Some("backlog"));
    assert_eq!(n.labels, vec!["Feature".to_string()]);
    assert_eq!(n.hash, content_hash(&text));
}

#[test]
fn list_notes_walks_every_project_but_only_one_level_of_linear() {
    let vault = TempDir::new().unwrap();
    put_note(
        vault.path(),
        "Nergal",
        "FRI-1",
        &backlog_note("FRI-1", "b\n"),
    );
    put_note(
        vault.path(),
        "Other",
        "FRI-2",
        &backlog_note("FRI-2", "b\n"),
    );
    let assets = linear_dir(vault.path(), "Nergal").join("assets");
    fs::create_dir_all(&assets).unwrap();
    fs::write(assets.join("FRI-3.md"), backlog_note("FRI-3", "b\n")).unwrap();
    put_note(
        vault.path(),
        "Nergal",
        "notes",
        &backlog_note("FRI-4", "b\n"),
    );
    put_note(
        vault.path(),
        "Nergal",
        "FRI-x",
        &backlog_note("FRI-5", "b\n"),
    );
    let elsewhere = vault.path().join("Wiki");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::write(elsewhere.join("FRI-6.md"), backlog_note("FRI-6", "b\n")).unwrap();

    let mut ids: Vec<String> = list_notes(vault.path()).into_iter().map(|n| n.id).collect();
    ids.sort();
    assert_eq!(ids, vec!["FRI-1".to_string(), "FRI-2".to_string()]);
}

#[test]
fn list_notes_on_a_vault_without_projects_is_empty() {
    let vault = TempDir::new().unwrap();
    assert!(list_notes(vault.path()).is_empty());
}

#[test]
fn write_body_keeps_the_frontmatter_bytes_identical() {
    let vault = TempDir::new().unwrap();
    let original = backlog_note("FRI-469", "\nOld body.\n");
    let path = put_note(vault.path(), "Nergal", "FRI-469", &original);
    let fm = frontmatter("FRI-469", "Backlog", "backlog", "");

    write_body(
        vault.path(),
        "Nergal",
        "FRI-469",
        "New scope",
        &content_hash(&original),
    )
    .expect("editable note is written");

    let after = fs::read_to_string(&path).unwrap();
    assert_eq!(after, format!("{fm}New scope"));
    assert_eq!(&after.as_bytes()[..fm.len()], fm.as_bytes());
}

#[test]
fn write_body_allows_a_triage_note() {
    let vault = TempDir::new().unwrap();
    let original = format!("{}old\n", frontmatter("FRI-3", "Triage", "triage", ""));
    let path = put_note(vault.path(), "Nergal", "FRI-3", &original);
    write_body(
        vault.path(),
        "Nergal",
        "FRI-3",
        "new\n",
        &content_hash(&original),
    )
    .unwrap();
    assert!(fs::read_to_string(path).unwrap().ends_with("new\n"));
}

#[test]
fn write_body_refuses_a_promoted_backlog_note() {
    let vault = TempDir::new().unwrap();
    let original = format!(
        "{}old\n",
        frontmatter("FRI-4", "Backlog", "backlog", "[[FRI-640]]")
    );
    let path = put_note(vault.path(), "Nergal", "FRI-4", &original);
    let msg = err_text(write_body(
        vault.path(),
        "Nergal",
        "FRI-4",
        "new\n",
        &content_hash(&original),
    ));
    assert!(msg.contains(READ_ONLY), "got: {msg}");
    assert_eq!(fs::read_to_string(path).unwrap(), original);
}

#[test]
fn write_body_refuses_a_closed_note() {
    let vault = TempDir::new().unwrap();
    let original = format!("{}old\n", frontmatter("FRI-5", "Shipped", "completed", ""));
    let path = put_note(vault.path(), "Nergal", "FRI-5", &original);
    let msg = err_text(write_body(
        vault.path(),
        "Nergal",
        "FRI-5",
        "new\n",
        &content_hash(&original),
    ));
    assert!(msg.contains(READ_ONLY), "got: {msg}");
    assert_eq!(fs::read_to_string(path).unwrap(), original);
}

#[test]
fn write_body_refuses_when_the_file_changed_since_it_was_loaded() {
    let vault = TempDir::new().unwrap();
    let loaded = backlog_note("FRI-469", "loaded body\n");
    let path = put_note(vault.path(), "Nergal", "FRI-469", &loaded);
    let loaded_hash = content_hash(&loaded);

    let other_programs_edit = backlog_note("FRI-469", "edited in Obsidian\n");
    fs::write(&path, &other_programs_edit).unwrap();

    let msg = err_text(write_body(
        vault.path(),
        "Nergal",
        "FRI-469",
        "my edit",
        &loaded_hash,
    ));
    assert!(msg.contains(CHANGED_ON_DISK), "got: {msg}");
    assert_eq!(fs::read_to_string(path).unwrap(), other_programs_edit);
}

#[test]
fn write_body_refuses_traversal_in_project_dir_or_id() {
    let vault = TempDir::new().unwrap();
    let original = backlog_note("FRI-469", "keep\n");
    let note = put_note(vault.path(), "Nergal", "FRI-469", &original);
    let outside = vault.path().join("Wiki");
    fs::create_dir_all(&outside).unwrap();
    let target = outside.join("Linear.md");
    fs::write(&target, "untouched").unwrap();
    let hash = content_hash(&original);

    let abs = vault.path().to_string_lossy().to_string();
    let cases: Vec<(&str, &str)> = vec![
        ("..", "FRI-469"),
        ("../Wiki", "FRI-469"),
        ("Nergal/../Nergal", "FRI-469"),
        ("Nergal\\..", "FRI-469"),
        ("", "FRI-469"),
        (".", "FRI-469"),
        ("/", "FRI-469"),
        (abs.as_str(), "FRI-469"),
        ("Nergal", "../../Wiki/Linear"),
        ("Nergal", "../FRI-469"),
        ("Nergal", "/FRI-469"),
        ("Nergal", ""),
        ("Nergal", "FRI-469.md"),
        ("Nergal", "FRI-"),
        ("Nergal", "FRI-4x"),
        ("Nergal", "fri-469"),
    ];
    for (project_dir, id) in cases {
        let res = write_body(vault.path(), project_dir, id, "pwned", &hash);
        assert!(
            res.is_err(),
            "project_dir={project_dir:?} id={id:?} must be refused"
        );
    }
    assert_eq!(fs::read_to_string(note).unwrap(), original);
    assert_eq!(fs::read_to_string(target).unwrap(), "untouched");
}

#[test]
fn write_body_refuses_a_missing_note() {
    let vault = TempDir::new().unwrap();
    linear_dir(vault.path(), "Nergal");
    assert!(write_body(vault.path(), "Nergal", "FRI-99", "x", "hash").is_err());
}

#[cfg(unix)]
#[test]
fn write_body_refuses_a_symlinked_note_that_points_outside_the_linear_folders() {
    use std::os::unix::fs::symlink;

    let vault = TempDir::new().unwrap();
    let outside = vault.path().join("Wiki");
    fs::create_dir_all(&outside).unwrap();
    let real = outside.join("secret.md");
    let content = backlog_note("FRI-9", "outside body\n");
    fs::write(&real, &content).unwrap();
    let link = linear_dir(vault.path(), "Nergal").join("FRI-9.md");
    symlink(&real, &link).unwrap();

    let res = write_body(
        vault.path(),
        "Nergal",
        "FRI-9",
        "pwned",
        &content_hash(&content),
    );
    assert!(res.is_err());
    assert_eq!(fs::read_to_string(real).unwrap(), content);
}

#[cfg(unix)]
#[test]
fn write_body_refuses_a_symlinked_project_dir_that_points_outside_the_vault() {
    use std::os::unix::fs::symlink;

    let vault = TempDir::new().unwrap();
    let elsewhere = TempDir::new().unwrap();
    let content = backlog_note("FRI-10", "outside body\n");
    let real_note = elsewhere.path().join("Linear").join("FRI-10.md");
    fs::create_dir_all(real_note.parent().unwrap()).unwrap();
    fs::write(&real_note, &content).unwrap();
    fs::create_dir_all(vault.path().join("Projects")).unwrap();
    symlink(elsewhere.path(), vault.path().join("Projects").join("Evil")).unwrap();

    let res = write_body(
        vault.path(),
        "Evil",
        "FRI-10",
        "pwned",
        &content_hash(&content),
    );
    assert!(res.is_err());
    assert_eq!(fs::read_to_string(real_note).unwrap(), content);
}

#[cfg(unix)]
#[test]
fn write_body_through_a_symlinked_note_keeps_the_link_and_writes_the_target() {
    use std::os::unix::fs::symlink;

    let vault = TempDir::new().unwrap();
    let original = backlog_note("FRI-5", "old\n");
    let real = put_note(vault.path(), "Other", "FRI-5", &original);
    let link = linear_dir(vault.path(), "Nergal").join("FRI-5.md");
    symlink(&real, &link).unwrap();
    let fm = frontmatter("FRI-5", "Backlog", "backlog", "");

    write_body(
        vault.path(),
        "Nergal",
        "FRI-5",
        "new\n",
        &content_hash(&original),
    )
    .unwrap();

    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read_to_string(&real).unwrap(), format!("{fm}new\n"));
}

#[test]
fn live_identifier_guard_refuses_a_note_of_a_live_issue() {
    let live: HashSet<String> = ["FRI-637".to_string()].into_iter().collect();
    assert!(refuse_if_live("FRI-637", &live).is_err());
}

#[test]
fn live_identifier_guard_allows_a_note_whose_issue_left_linear() {
    // The command builds the set from `stale = 0` rows only, so a stale mirror
    // row of a swept issue never reaches the guard.
    let live: HashSet<String> = ["FRI-637".to_string()].into_iter().collect();
    assert!(refuse_if_live("FRI-469", &live).is_ok());
    assert!(refuse_if_live("FRI-469", &HashSet::new()).is_ok());
}

#[test]
fn no_vault_listing_is_typed_and_empty() {
    let listing = VaultListing::no_vault("ws-1");
    assert!(!listing.vault_configured);
    assert_eq!(listing.workspace_id, "ws-1");
    assert!(listing.issues.is_empty());
    let json = serde_json::to_value(&listing).unwrap();
    assert_eq!(json["vaultConfigured"], false);
    assert_eq!(json["workspaceId"], "ws-1");
    assert_eq!(json["issues"], serde_json::json!([]));
}

#[test]
fn listing_serializes_issue_views_in_camel_case() {
    let vault = TempDir::new().unwrap();
    put_note(
        vault.path(),
        "Nergal",
        "FRI-469",
        &backlog_note("FRI-469", "b\n"),
    );
    let issues = list_notes(vault.path());
    let listing = VaultListing {
        vault_configured: true,
        workspace_id: "ws-1".to_string(),
        issues,
    };
    let json = serde_json::to_value(&listing).unwrap();
    let first = &json["issues"][0];
    assert_eq!(first["projectDir"], "Nergal");
    assert_eq!(first["linearStatus"], "Backlog");
    assert_eq!(first["linearStatusType"], "backlog");
    assert!(first["hash"].is_string());
    assert!(
        first.get("body").is_none(),
        "listing carries properties only"
    );
}
