use crate::mcp::initialize_result;

#[test]
fn the_instructions_name_days_back() {
    let instructions = initialize_result()["instructions"]
        .as_str()
        .unwrap()
        .to_string();

    assert!(
        instructions.split(". ").any(|sentence| {
            ["days_back", "search_sessions", "get_session"]
                .iter()
                .all(|word| sentence.contains(word))
        }),
        "{instructions}"
    );
}
