use serde_json::json;

use super::redact::args_summary;

#[test]
fn typed_text_is_not_logged() {
    let summary = args_summary("browser_type", &json!({"ref": "e3", "text": "hunter2"}));

    assert!(summary.contains("\"text\":\"<7 chars>\""), "{summary}");
    assert!(!summary.contains("hunter2"), "{summary}");
    assert!(summary.contains("\"ref\":\"e3\""), "{summary}");
}

#[test]
fn filled_values_are_not_logged() {
    let summary = args_summary(
        "browser_fill",
        &json!({"fields": [{"ref": "e1", "value": "hunter2"}, {"ref": "e2", "value": true}]}),
    );

    assert!(summary.contains("\"<7 chars>\""), "{summary}");
    assert!(summary.contains("true"), "{summary}");
    assert!(!summary.contains("hunter2"), "{summary}");
}

#[test]
fn select_values_are_not_logged() {
    let single = args_summary("browser_select", &json!({"ref": "e2", "value": "hunter2"}));
    let several = args_summary(
        "browser_select",
        &json!({"ref": "e2", "values": ["ab", "cde"]}),
    );

    assert!(single.contains("\"<7 chars>\""), "{single}");
    assert!(!single.contains("hunter2"), "{single}");
    assert!(several.contains("\"<2 chars>\""), "{several}");
    assert!(several.contains("\"<3 chars>\""), "{several}");
    assert!(!several.contains("cde"), "{several}");
}

#[test]
fn a_dialog_answer_is_logged_by_length_only() {
    let summary = args_summary(
        "browser_dialog",
        &json!({"action": "accept", "text": "pin 4411"}),
    );

    assert!(summary.contains("\"<8 chars>\""), "{summary}");
    assert!(!summary.contains("4411"), "{summary}");
    assert!(summary.contains("accept"), "{summary}");
}

#[test]
fn password_characters_sent_as_keys_are_not_logged() {
    let plain = args_summary("browser_press_key", &json!({"key": "h"}));
    let shifted = args_summary("browser_press_key", &json!({"key": "Shift+H"}));
    let combo = args_summary("browser_press_key", &json!({"key": "Control+A"}));

    for summary in [&plain, &shifted] {
        assert!(summary.contains("<1 char>"), "{summary}");
        assert!(!summary.contains("\"h\""), "{summary}");
        assert!(!summary.contains("\"H\""), "{summary}");
        assert!(!summary.contains("Shift"), "{summary}");
    }
    assert!(combo.contains("Control+A"), "{combo}");
}

#[test]
fn a_named_key_is_logged_as_written() {
    let summary = args_summary("browser_press_key", &json!({"key": "Enter", "ref": "e1"}));

    assert!(summary.contains("Enter"), "{summary}");
}

#[test]
fn evaluate_code_is_truncated_in_the_log() {
    let code = format!("{}{}", "x".repeat(160), "y".repeat(340));

    let summary = args_summary("browser_evaluate", &json!({"code": code}));

    assert!(summary.contains(&"x".repeat(160)), "{summary}");
    assert!(!summary.contains('y'), "{summary}");
    assert!(summary.contains("500"), "the length is kept: {summary}");
}

#[test]
fn a_url_query_and_fragment_are_dropped() {
    let summary = args_summary(
        "browser_navigate",
        &json!({"url": "https://example.com/a?token=abc#x"}),
    );

    assert!(summary.contains("https://example.com/a"), "{summary}");
    assert!(!summary.contains("token"), "{summary}");
    assert!(!summary.contains("#x"), "{summary}");
}

#[test]
fn url_userinfo_is_dropped() {
    let summary = args_summary(
        "browser_navigate",
        &json!({"url": "https://user:secret@example.com/a?x=1#y"}),
    );

    assert!(summary.contains("https://example.com/a"), "{summary}");
    assert!(!summary.contains("secret"), "{summary}");
    assert!(!summary.contains("user:"), "{summary}");
}

#[test]
fn the_url_of_a_new_tab_is_redacted_too() {
    let summary = args_summary(
        "browser_tabs",
        &json!({"action": "open", "url": "https://example.com/a?token=abc"}),
    );

    assert!(summary.contains("https://example.com/a"), "{summary}");
    assert!(!summary.contains("token"), "{summary}");
}

#[test]
fn upload_paths_are_logged() {
    let summary = args_summary(
        "browser_upload",
        &json!({"ref": "e7", "paths": ["/work/report.pdf"]}),
    );

    assert!(summary.contains("/work/report.pdf"), "{summary}");
}

#[test]
fn an_upload_path_is_cut_at_120_characters() {
    let long = format!("/{}", "p".repeat(199));

    let summary = args_summary("browser_upload", &json!({"ref": "e7", "paths": [long]}));

    assert!(
        summary.contains(&format!("/{}", "p".repeat(119))),
        "{summary}"
    );
    assert!(
        !summary.contains(&format!("/{}", "p".repeat(120))),
        "{summary}"
    );
}

#[test]
fn other_arguments_are_cut_at_80_characters() {
    let summary = args_summary("browser_wait", &json!({"text": "z".repeat(200)}));

    assert!(summary.contains(&"z".repeat(80)), "{summary}");
    assert!(!summary.contains(&"z".repeat(81)), "{summary}");
}
