use super::SKILL_TEXT;

fn section<'a>(heading: &str) -> &'a str {
    let start = SKILL_TEXT
        .find(&format!("## {heading}"))
        .unwrap_or_else(|| panic!("the skill has no `{heading}` section"));
    let rest = &SKILL_TEXT[start + 3..];
    let end = rest.find("\n## ").unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn the_skill_carries_the_five_examples_of_the_spec() {
    for command in [
        "session.create",
        "theme.set",
        "session.send",
        "panel.open",
        "worktree.approve",
    ] {
        assert!(
            section("Examples").contains(&format!("command=\"{command}\"")),
            "no example runs {command}"
        );
    }
}

#[test]
fn the_skill_explains_identity_and_both_switches() {
    let identity = section("How Nergal knows who you are").to_lowercase();
    assert!(identity.contains("external") && identity.contains("terminal"));
    let switches = section("The two switches").to_lowercase();
    assert!(switches.contains("agent control") && switches.contains("free mode"));
    assert!(switches.contains("agent-control.set"));
    assert!(switches.contains("one click"));
}

#[test]
fn every_example_command_is_registered() {
    for name in [
        "session.create",
        "theme.set",
        "session.send",
        "panel.open",
        "worktree.approve",
        "agent-control.set",
    ] {
        assert!(
            crate::ctl::registry::find(name).is_some(),
            "the skill names {name}, which is not a command"
        );
    }
}
