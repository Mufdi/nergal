use super::apply_claude_images_env;
use crate::terminal::kitty_gate::KittySwitches;
use portable_pty::CommandBuilder;
use std::ffi::OsStr;

const VAR: &str = "CLAUDE_CODE_FORCE_TERMINAL_IMAGES";

fn switches(disabled: bool, answer_queries: bool) -> KittySwitches {
    KittySwitches {
        disabled,
        answer_queries,
    }
}

fn applied_to_fresh(switches: KittySwitches) -> CommandBuilder {
    let mut cmd = CommandBuilder::new("sh");
    cmd.env_remove(VAR);
    apply_claude_images_env(&mut cmd, switches);
    cmd
}

fn applied_to_holder(switches: KittySwitches) -> CommandBuilder {
    let mut cmd = CommandBuilder::new("sh");
    cmd.env(VAR, "1");
    apply_claude_images_env(&mut cmd, switches);
    cmd
}

#[test]
fn from_values_with_nothing_set_leaves_kitty_and_answer_on() {
    let s = KittySwitches::from_values(None, None);
    assert!(!s.disabled);
    assert!(s.answer_queries);
    assert!(s.forces_claude_images());
}

#[test]
fn from_values_disabled_one_turns_kitty_off() {
    let s = KittySwitches::from_values(Some("1"), None);
    assert!(s.disabled);
    assert!(s.answer_queries);
}

#[test]
fn from_values_query_zero_turns_the_answer_off() {
    let s = KittySwitches::from_values(None, Some("0"));
    assert!(!s.disabled);
    assert!(!s.answer_queries);
}

#[test]
fn from_values_ignores_every_value_other_than_one_and_zero() {
    for value in ["true", "no", "", "01"] {
        let s = KittySwitches::from_values(Some(value), Some(value));
        assert_eq!(s, KittySwitches::from_values(None, None), "value {value:?}");
    }
}

#[test]
fn forces_claude_images_is_false_when_kitty_is_off() {
    assert!(!switches(true, true).forces_claude_images());
}

#[test]
fn forces_claude_images_is_false_when_the_answer_is_off() {
    assert!(!switches(false, false).forces_claude_images());
}

#[test]
fn forces_claude_images_is_false_when_both_are_off() {
    assert!(!switches(true, false).forces_claude_images());
}

#[test]
fn apply_sets_the_variable_to_one_when_kitty_and_answer_are_on() {
    let cmd = applied_to_fresh(switches(false, true));
    assert_eq!(cmd.get_env(VAR), Some(OsStr::new("1")));
}

#[test]
fn apply_leaves_the_variable_absent_when_kitty_is_off() {
    let cmd = applied_to_fresh(switches(true, true));
    assert_eq!(cmd.get_env(VAR), None);
}

#[test]
fn apply_leaves_the_variable_absent_when_the_answer_is_off() {
    let cmd = applied_to_fresh(switches(false, false));
    assert_eq!(cmd.get_env(VAR), None);
}

#[test]
fn apply_leaves_the_variable_absent_when_both_are_off() {
    let cmd = applied_to_fresh(switches(true, false));
    assert_eq!(cmd.get_env(VAR), None);
}

#[test]
fn apply_keeps_the_variable_at_one_on_a_builder_that_already_holds_it_when_on() {
    let cmd = applied_to_holder(switches(false, true));
    assert_eq!(cmd.get_env(VAR), Some(OsStr::new("1")));
}

#[test]
fn apply_removes_an_inherited_variable_when_kitty_is_off() {
    let cmd = applied_to_holder(switches(true, true));
    assert_eq!(cmd.get_env(VAR), None);
}

#[test]
fn apply_removes_an_inherited_variable_when_the_answer_is_off() {
    let cmd = applied_to_holder(switches(false, false));
    assert_eq!(cmd.get_env(VAR), None);
}

#[test]
fn apply_removes_an_inherited_variable_when_both_are_off() {
    let cmd = applied_to_holder(switches(true, false));
    assert_eq!(cmd.get_env(VAR), None);
}
