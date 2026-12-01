use super::conversation::{ResumeCandidates, continuation_ids, pick_resume_id};
use std::path::{Path, PathBuf};

const A: &str = "aaaaaaaa-0000-0000-0000-000000000001";
const B: &str = "bbbbbbbb-0000-0000-0000-000000000002";
const C: &str = "cccccccc-0000-0000-0000-000000000003";

fn write(projects: &Path, id: &str, rows: &[String]) {
    let dir = projects.join("-repo");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{id}.jsonl")), rows.join("\n") + "\n").unwrap();
}

fn continued_in(id: &str, next: &str) -> String {
    format!(
        "{{\"type\":\"continued-in\",\"timestamp\":\"2026-12-01T02:59:11.918Z\",\"sessionId\":\"{id}\",\"continuedInSessionId\":\"{next}\"}}"
    )
}

fn user(id: &str) -> String {
    format!("{{\"type\":\"user\",\"sessionId\":\"{id}\"}}")
}

fn assistant(id: &str) -> String {
    format!("{{\"type\":\"assistant\",\"sessionId\":\"{id}\"}}")
}

fn conversation(projects: &Path, id: &str, next: Option<&str>) {
    let mut rows = vec![user(id), assistant(id)];
    if let Some(next) = next {
        rows.push(continued_in(id, next));
    }
    write(projects, id, &rows);
}

fn stub(projects: &Path, id: &str, next: Option<&str>) {
    let mut rows = vec![
        format!("{{\"type\":\"ai-title\",\"aiTitle\":\"t\",\"sessionId\":\"{id}\"}}"),
        format!("{{\"type\":\"agent-name\",\"agentName\":\"n\",\"sessionId\":\"{id}\"}}"),
    ];
    if let Some(next) = next {
        rows.push(continued_in(id, next));
    }
    write(projects, id, &rows);
}

fn stored(id: &str) -> ResumeCandidates {
    ResumeCandidates {
        stored_id: Some(id.to_string()),
        transcript_path: None,
        claimed_by_older: false,
        is_oldest_in_workspace: false,
        repo_root: PathBuf::from("/repo"),
    }
}

fn projects_dir(tmp: &tempfile::TempDir) -> PathBuf {
    tmp.path().join("projects")
}

#[test]
fn a_stub_continuation_is_not_followed() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = projects_dir(&tmp);
    conversation(&projects, A, Some(B));
    stub(&projects, B, None);

    assert_eq!(pick_resume_id(&stored(A), &[projects]), Some(A.to_string()));
}

#[test]
fn a_continuation_with_its_own_turns_is_still_followed() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = projects_dir(&tmp);
    conversation(&projects, A, Some(B));
    write(&projects, B, &[user(B)]);

    assert_eq!(pick_resume_id(&stored(A), &[projects]), Some(B.to_string()));
}

#[test]
fn a_stub_in_the_middle_of_the_chain_stops_the_walk_before_it() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = projects_dir(&tmp);
    conversation(&projects, A, Some(B));
    stub(&projects, B, Some(C));
    conversation(&projects, C, None);

    assert_eq!(pick_resume_id(&stored(A), &[projects]), Some(A.to_string()));
}

#[test]
fn a_stored_stub_resumes_its_predecessor() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = projects_dir(&tmp);
    conversation(&projects, A, Some(B));
    stub(&projects, B, None);

    assert_eq!(pick_resume_id(&stored(B), &[projects]), Some(A.to_string()));
}

#[test]
fn a_stored_stub_walks_back_through_two_stubs() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = projects_dir(&tmp);
    conversation(&projects, A, Some(B));
    stub(&projects, B, Some(C));
    stub(&projects, C, None);

    assert_eq!(pick_resume_id(&stored(C), &[projects]), Some(A.to_string()));
}

#[test]
fn a_stored_stub_without_a_predecessor_keeps_the_stored_id() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = projects_dir(&tmp);
    stub(&projects, B, None);

    assert_eq!(pick_resume_id(&stored(B), &[projects]), Some(B.to_string()));
}

#[test]
fn a_stored_conversation_is_not_walked_back() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = projects_dir(&tmp);
    conversation(&projects, A, Some(B));
    conversation(&projects, B, None);

    assert_eq!(pick_resume_id(&stored(B), &[projects]), Some(B.to_string()));
}

#[test]
fn continuation_ids_lists_a_stub_copy_after_the_original() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = projects_dir(&tmp);
    conversation(&projects, A, Some(B));
    stub(&projects, B, None);

    assert_eq!(
        continuation_ids(A, &[projects]),
        vec![A.to_string(), B.to_string()]
    );
}

#[test]
fn continuation_ids_is_just_the_id_without_a_continuation() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = projects_dir(&tmp);
    conversation(&projects, A, None);

    assert_eq!(continuation_ids(A, &[projects]), vec![A.to_string()]);
}

#[test]
fn continuation_ids_skips_a_link_without_a_transcript() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = projects_dir(&tmp);
    conversation(&projects, A, Some(B));

    assert_eq!(continuation_ids(A, &[projects]), vec![A.to_string()]);
}

#[test]
fn continuation_ids_terminates_on_a_cycle() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = projects_dir(&tmp);
    conversation(&projects, A, Some(B));
    conversation(&projects, B, Some(A));

    assert_eq!(
        continuation_ids(A, &[projects]),
        vec![A.to_string(), B.to_string()]
    );
}
