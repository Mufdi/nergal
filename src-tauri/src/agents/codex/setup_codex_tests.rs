use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};

use super::*;

const COMMANDS: [(&str, &str); 6] = [
    (
        "SessionStart",
        "nergal hook send session-start --agent codex",
    ),
    ("SessionEnd", "nergal hook send session-end --agent codex"),
    ("PreToolUse", "nergal hook send pre-tool --agent codex"),
    ("PostToolUse", "nergal hook send post-tool --agent codex"),
    ("Stop", "nergal hook send stop --agent codex"),
    (
        "UserPromptSubmit",
        "nergal hook send user-prompt --agent codex",
    ),
];

fn hooks_file(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join(".codex").join("hooks.json")
}

fn write_file(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn backup_of(path: &Path) -> PathBuf {
    path.with_file_name("hooks.json.bak")
}

fn user_entry(command: &str) -> Value {
    json!({ "matcher": "Bash", "hooks": [{ "type": "command", "command": command }] })
}

fn nergal_entry(command: &str) -> Value {
    json!({
        "matcher": "*",
        "hooks": [{ "type": "command", "command": command, "async": true }]
    })
}

fn installed_file(dir: &tempfile::TempDir) -> PathBuf {
    let path = hooks_file(dir);
    run_codex_setup_at(&path).unwrap();
    path
}

fn error_text(result: Result<()>) -> String {
    format!("{:#}", result.unwrap_err())
}

#[test]
fn a_fresh_install_creates_the_six_events_without_a_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = hooks_file(&dir);

    run_codex_setup_at(&path).unwrap();

    let file = read_json(&path);
    for (event, command) in COMMANDS {
        assert_eq!(
            file["hooks"][event],
            json!([nergal_entry(command)]),
            "event {event}"
        );
    }
    assert!(!backup_of(&path).exists());
}

#[test]
fn no_entry_uses_inject_edits() {
    let dir = tempfile::tempdir().unwrap();
    let path = installed_file(&dir);

    assert!(!fs::read_to_string(&path).unwrap().contains("inject-edits"));
}

#[test]
fn a_user_entry_stays_first_and_the_old_bytes_are_backed_up() {
    let dir = tempfile::tempdir().unwrap();
    let path = hooks_file(&dir);
    let before = serde_json::to_string_pretty(
        &json!({ "hooks": { "PostToolUse": [user_entry("echo bash")] } }),
    )
    .unwrap();
    write_file(&path, &before);

    run_codex_setup_at(&path).unwrap();

    let entries = read_json(&path)["hooks"]["PostToolUse"].clone();
    assert_eq!(
        entries,
        json!([
            user_entry("echo bash"),
            nergal_entry("nergal hook send post-tool --agent codex")
        ])
    );
    assert_eq!(fs::read_to_string(backup_of(&path)).unwrap(), before);
}

#[test]
fn an_obsolete_nergal_entry_is_removed() {
    let dir = tempfile::tempdir().unwrap();
    let path = hooks_file(&dir);
    let obsolete = nergal_entry("nergal hook send obsolete-event");
    write_file(
        &path,
        &json!({ "hooks": { "PreToolUse": [obsolete] } }).to_string(),
    );

    run_codex_setup_at(&path).unwrap();

    assert_eq!(
        read_json(&path)["hooks"]["PreToolUse"],
        json!([nergal_entry("nergal hook send pre-tool --agent codex")])
    );
}

#[test]
fn the_previous_inject_edits_command_is_replaced_by_send_user_prompt() {
    let dir = tempfile::tempdir().unwrap();
    let path = hooks_file(&dir);
    let legacy = nergal_entry("nergal hook inject-edits");
    write_file(
        &path,
        &json!({ "hooks": { "UserPromptSubmit": [legacy] } }).to_string(),
    );

    run_codex_setup_at(&path).unwrap();

    assert_eq!(
        read_json(&path)["hooks"]["UserPromptSubmit"],
        json!([nergal_entry("nergal hook send user-prompt --agent codex")])
    );
}

#[test]
fn existing_nergal_entries_keep_their_position() {
    let dir = tempfile::tempdir().unwrap();
    let path = hooks_file(&dir);
    let stop = [
        user_entry("echo first"),
        nergal_entry("nergal hook send stop --agent codex"),
        user_entry("echo last"),
    ];
    write_file(
        &path,
        &json!({ "hooks": { "Stop": stop.clone() } }).to_string(),
    );

    run_codex_setup_at(&path).unwrap();

    assert_eq!(read_json(&path)["hooks"]["Stop"], json!(stop));
}

#[test]
fn rerunning_the_install_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = installed_file(&dir);
    let bytes = fs::read(&path).unwrap();
    let long_ago = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(long_ago)
        .unwrap();

    run_codex_setup_at(&path).unwrap();

    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), long_ago);
    assert!(!backup_of(&path).exists());
}

#[test]
fn invalid_json_is_never_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let path = hooks_file(&dir);
    write_file(&path, "{ not json");

    let message = error_text(run_codex_setup_at(&path));

    assert!(message.contains("hooks.json"), "{message}");
    assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    assert!(!backup_of(&path).exists());
}

#[test]
fn malformed_values_fail_the_install_naming_the_key_and_leave_the_file_alone() {
    let cases = [
        ("hooks", r#"{"hooks": []}"#),
        ("hooks", r#"{"hooks": "x"}"#),
        ("Stop", r#"{"hooks": {"Stop": {}}}"#),
        ("PreToolUse", r#"{"hooks": {"PreToolUse": "x"}}"#),
    ];
    for (key, body) in cases {
        let dir = tempfile::tempdir().unwrap();
        let path = hooks_file(&dir);
        write_file(&path, body);

        let message = error_text(run_codex_setup_at(&path));

        assert!(message.contains(key), "{body}: {message}");
        assert_eq!(fs::read_to_string(&path).unwrap(), body);
        assert!(!backup_of(&path).exists());
    }
}

#[test]
fn a_non_object_root_fails_the_install() {
    let dir = tempfile::tempdir().unwrap();
    let path = hooks_file(&dir);
    write_file(&path, "[]");

    assert!(run_codex_setup_at(&path).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "[]");
}

#[test]
fn an_unrelated_malformed_event_does_not_block_the_install() {
    let dir = tempfile::tempdir().unwrap();
    let path = hooks_file(&dir);
    write_file(&path, r#"{"hooks": {"MyEvent": null}}"#);

    run_codex_setup_at(&path).unwrap();

    let file = read_json(&path);
    assert_eq!(file["hooks"]["MyEvent"], Value::Null);
    for (event, command) in COMMANDS {
        assert_eq!(file["hooks"][event], json!([nergal_entry(command)]));
    }
}

#[test]
fn the_merge_rejects_a_malformed_hooks_value_instead_of_normalizing_it() {
    for existing in [json!({ "hooks": [] }), json!({ "hooks": "x" })] {
        let message = format!("{:#}", merge_nergal_entries(existing).unwrap_err());
        assert!(message.contains("hooks"), "{message}");
    }
}

#[test]
fn the_resolver_prefers_a_non_empty_codex_home() {
    let home = Some(PathBuf::from("/h"));
    let os = |s: &str| Some(OsString::from(s));
    assert_eq!(
        resolve_codex_hooks_path(os("/c"), home.clone()),
        Some(PathBuf::from("/c/hooks.json"))
    );
    assert_eq!(
        resolve_codex_hooks_path(os(""), home.clone()),
        Some(PathBuf::from("/h/.codex/hooks.json"))
    );
    assert_eq!(
        resolve_codex_hooks_path(None, home),
        Some(PathBuf::from("/h/.codex/hooks.json"))
    );
    assert_eq!(resolve_codex_hooks_path(None, None), None);
}

#[test]
fn the_probe_of_a_missing_file_reports_unregistered_and_creates_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = hooks_file(&dir);

    let status = codex_hooks_status_at(&path, true, true);

    assert!(!status.registered);
    assert_eq!(status.error, None);
    assert!(!path.parent().unwrap().exists());
}

#[test]
fn the_probe_of_a_completed_install_is_registered() {
    let dir = tempfile::tempdir().unwrap();
    let path = installed_file(&dir);

    let status = codex_hooks_status_at(&path, true, true);

    assert!(status.registered);
    assert_eq!(status.error, None);
}

#[test]
fn the_probe_sees_a_missing_event() {
    let dir = tempfile::tempdir().unwrap();
    let path = installed_file(&dir);
    let mut file = read_json(&path);
    file["hooks"].as_object_mut().unwrap().remove("Stop");
    write_file(&path, &file.to_string());
    let before = fs::read(&path).unwrap();

    let status = codex_hooks_status_at(&path, true, true);

    assert!(!status.registered);
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn the_probe_reports_an_unreadable_file_without_touching_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = hooks_file(&dir);
    write_file(&path, "{ not json");

    let status = codex_hooks_status_at(&path, true, true);

    assert!(!status.registered);
    assert!(status.error.unwrap().contains("hooks.json"));
    assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
}

#[test]
fn the_probe_echoes_the_path_and_the_binary_flags() {
    let dir = tempfile::tempdir().unwrap();
    let path = hooks_file(&dir);

    let status = codex_hooks_status_at(&path, false, true);

    assert_eq!(status.hooks_path, path.display().to_string());
    assert!(!status.codex_installed);
    assert!(status.binary_on_path);
}

#[test]
fn a_successful_install_requests_exactly_one_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let path = hooks_file(&dir);
    let mut refreshes = 0;

    install_then(&path, || refreshes += 1).unwrap();

    assert_eq!(refreshes, 1);
    assert!(path.exists());
}

#[test]
fn a_confirmed_no_op_install_still_requests_one_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let path = installed_file(&dir);
    let mut refreshes = 0;

    install_then(&path, || refreshes += 1).unwrap();

    assert_eq!(refreshes, 1);
}

#[test]
fn a_failed_install_requests_no_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let path = hooks_file(&dir);
    write_file(&path, "{ not json");
    let mut refreshes = 0;

    assert!(install_then(&path, || refreshes += 1).is_err());

    assert_eq!(refreshes, 0);
}
