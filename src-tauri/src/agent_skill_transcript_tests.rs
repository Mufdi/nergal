use super::SKILL_TEXT;

#[test]
fn the_skill_names_the_transcript_search() {
    let description = SKILL_TEXT
        .lines()
        .find(|line| line.starts_with("description:"))
        .unwrap();

    assert!(description.contains("past conversations"), "{description}");
    assert!(SKILL_TEXT.contains("search.global"));
    assert!(SKILL_TEXT.contains(r#"{"kind": "sessionTranscripts"}"#));
    assert!(SKILL_TEXT.contains("Changing another session still needs the user"));
}
