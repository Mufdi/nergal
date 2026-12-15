use super::error::{REASONS, ToolError};

fn every_constructor() -> Vec<ToolError> {
    vec![
        ToolError::browser_access_disabled(),
        ToolError::no_browser_tab("the session has no browser tab"),
        ToolError::tab_not_found("no tab bt-99"),
        ToolError::browser_unavailable("the tab renders in the iframe fallback"),
        ToolError::invalid_args("ms must be at most 30000"),
        ToolError::stale_ref("e5 is not in this document"),
        ToolError::not_actionable("the button is disabled"),
        ToolError::origin_blocked("the app origin is not reachable"),
        ToolError::busy("another action is running"),
        ToolError::page_unresponsive("the page did not answer"),
        ToolError::stopped("the user stopped the agent"),
        ToolError::dialog_open("a page dialog is held"),
        ToolError::no_dialog("no dialog is held"),
        ToolError::wait_timeout("the condition never held"),
        ToolError::no_file_chooser("the page opened no file chooser"),
        ToolError::path_not_allowed("the path is inside Nergal's data"),
        ToolError::script_error("ReferenceError: x is not defined"),
        ToolError::snapshot_failed("the engine could not snapshot the page"),
    ]
}

#[test]
fn every_reason_of_the_error_envelope_has_a_constructor_with_a_message() {
    let errors = every_constructor();

    let reasons: Vec<&str> = errors.iter().map(|error| error.reason).collect();
    assert_eq!(reasons, REASONS.to_vec());
    for error in &errors {
        assert!(!error.message.is_empty(), "{} has no message", error.reason);
    }
}

#[test]
fn the_envelope_carries_ok_false_reason_message_and_hint() {
    let value = ToolError::stale_ref("e5 is gone")
        .with_hint("take a new snapshot")
        .to_value();

    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["reason"], "stale_ref");
    assert_eq!(value["error"]["message"], "e5 is gone");
    assert_eq!(value["error"]["hint"], "take a new snapshot");
}

#[test]
fn an_error_without_a_hint_still_carries_the_hint_key() {
    let value = ToolError::busy("another action is running").to_value();

    assert!(value["error"].as_object().unwrap().contains_key("hint"));
}

#[test]
fn a_tool_call_refused_while_off_names_the_ctl_tool_first_and_the_shell_form_second() {
    let hint = ToolError::browser_access_disabled()
        .hint
        .unwrap_or_default();

    let tool_form = hint.find("browser.access-set").expect("names the command");
    assert!(hint.contains("ctl"), "{hint}");
    assert!(hint.contains("\"enabled\": true"), "{hint}");
    let shell_form = hint
        .find("nergal ctl browser.access-set enabled=true")
        .expect("names the shell form");
    assert!(tool_form < shell_form, "the tool form comes first: {hint}");
    assert!(hint.contains("Agent access"), "{hint}");
    assert!(hint.contains("browser toolbar"), "{hint}");
}
