use crate::agent_skill::SKILL_TEXT;

const DOMAIN_WORDS: [&str; 7] = [
    "linear",
    "obsidian",
    "scratchpad",
    "summaries",
    "cross-session",
    "keymap",
    "custom themes",
];

fn ctl_tool_description() -> String {
    crate::mcp::tool_definitions()
        .into_iter()
        .find(|tool| tool["name"] == "ctl")
        .and_then(|tool| tool["description"].as_str().map(str::to_lowercase))
        .expect("the ctl tool has a description")
}

fn skill_description() -> String {
    SKILL_TEXT
        .lines()
        .find_map(|line| line.strip_prefix("description:"))
        .map(str::to_lowercase)
        .expect("the skill has a description line")
}

#[test]
fn the_ctl_tool_description_names_every_new_domain() {
    let description = ctl_tool_description();

    for word in DOMAIN_WORDS {
        assert!(
            description.contains(word),
            "the ctl tool description does not name `{word}`"
        );
    }
}

#[test]
fn the_skill_description_names_every_new_domain() {
    let description = skill_description();

    for word in DOMAIN_WORDS {
        assert!(
            description.contains(word),
            "the skill description does not name `{word}`"
        );
    }
}

#[test]
fn the_new_clauses_are_english_and_leave_the_tool_without_a_second_ctl_entry() {
    let tools = crate::mcp::tool_definitions();

    assert_eq!(tools.iter().filter(|tool| tool["name"] == "ctl").count(), 1);
    assert!(ctl_tool_description().is_ascii());
}
