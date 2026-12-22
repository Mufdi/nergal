use super::*;

fn projects_with(id: &str, lines: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("proj");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join(format!("{id}.jsonl")), lines.join("\n")).unwrap();
    dir
}

fn line(kind: &str, text: &str) -> String {
    serde_json::json!({"type": kind, "message": {"content": text}}).to_string()
}

#[test]
fn entries_of_a_transcript_in_order() {
    let a = line("user", "hello");
    let b = line("assistant", "hi");
    let dir = projects_with("abc-123", &[&a, &b]);

    let entries = transcript_core(dir.path(), "abc-123", None).unwrap();

    let roles: Vec<_> = entries.iter().map(|e| e.role.as_str()).collect();
    assert_eq!(roles, ["user", "assistant"]);
    assert_eq!(entries[1].content, "hi");
}

#[test]
fn tail_keeps_the_last_entries() {
    let lines: Vec<String> = (0..5)
        .map(|n| line("assistant", &format!("m{n}")))
        .collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let dir = projects_with("abc-123", &refs);

    let entries = transcript_core(dir.path(), "abc-123", Some(2)).unwrap();

    let contents: Vec<_> = entries.iter().map(|e| e.content.as_str()).collect();
    assert_eq!(contents, ["m3", "m4"]);
}

#[test]
fn an_id_that_names_a_path_is_refused() {
    let dir = projects_with("abc-123", &[]);

    for id in ["../abc-123", "a/b", "", "a b"] {
        assert!(transcript_core(dir.path(), id, None).is_err(), "{id:?}");
    }
}

#[test]
fn an_unknown_id_or_directory_returns_nothing() {
    let dir = projects_with("abc-123", &[]);
    let missing = dir.path().join("none");

    assert!(transcript_core(dir.path(), "zzz", None).unwrap().is_empty());
    assert!(
        transcript_core(&missing, "abc-123", None)
            .unwrap()
            .is_empty()
    );
}
