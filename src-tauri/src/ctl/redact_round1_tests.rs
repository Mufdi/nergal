use std::path::Path;

use serde_json::json;

use super::{confirm_args_for, mask_for_dialog, mask_secret_leaves, mask_text, visible_multiline};

const HOME: &str = "/srv/nergal-test-home";

fn masked(line: &str) -> String {
    mask_text(line, Path::new(HOME))
}

#[test]
fn a_quoted_authorization_header_is_masked_in_json() {
    for line in [
        r#"{"Authorization":"Bearer abc123"}"#,
        r#""authorization": "Bearer abc123""#,
        r#"{'authorization': 'Bearer abc123'}"#,
        r#"{\"Authorization\":\"Bearer abc123\"}"#,
    ] {
        let out = masked(line);

        assert!(!out.contains("abc123"), "`{line}` became `{out}`");
        assert!(out.contains("***"), "`{line}` became `{out}`");
    }
}

#[test]
fn an_authorization_scheme_word_stays_and_the_value_is_masked() {
    let out = masked("Authorization: token abc123");

    assert_eq!(out, "Authorization: token ***");
    assert_eq!(
        masked("Authorization: Basic abc123"),
        "Authorization: Basic ***"
    );
    assert_eq!(masked("Authorization: abc123"), "Authorization: ***");
}

#[test]
fn a_bare_bearer_value_is_masked() {
    let out = masked("sent header bearer abc123 to the server");

    assert!(!out.contains("abc123"), "{out}");
}

#[test]
fn escaped_json_names_are_masked() {
    let out = masked(r#"body={\"api_key\":\"v-secret\",\"n\":1}"#);

    assert!(!out.contains("v-secret"), "{out}");
    assert!(out.contains(r#"\"n\":1"#), "{out}");
}

#[test]
fn names_without_a_separator_are_masked() {
    for line in ["apikey=abc123", "accesstoken: abc123", "AccessToken=abc123"] {
        let out = masked(line);

        assert!(!out.contains("abc123"), "`{line}` became `{out}`");
    }
}

#[test]
fn a_quoted_value_with_spaces_is_masked_whole() {
    let out = masked(r#"password: "two words" next=1"#);

    assert!(!out.contains("two"), "{out}");
    assert!(!out.contains("words"), "{out}");
    assert!(out.contains("next=1"), "{out}");
}

#[test]
fn ordinary_words_that_contain_key_are_left_alone() {
    assert_eq!(masked("keyboard: layout us"), "keyboard: layout us");
}

#[test]
fn a_quoted_value_with_escapes_is_masked_whole() {
    for (line, leaked) in [
        (r#"{"password":"\u0041bcSECRET"}"#, "SECRET"),
        (r#"{"api_key":"abc\/def"}"#, "def"),
        (r#"{"token":"a\"b-TAIL"}"#, "TAIL"),
    ] {
        let out = masked(line);

        assert!(!out.contains(leaked), "`{line}` became `{out}`");
        assert!(out.ends_with(r#"***"}"#), "`{line}` became `{out}`");
    }
}

#[test]
fn an_unquoted_value_with_a_backslash_is_masked_whole() {
    let out = masked(r"password=ab\cd next=1");

    assert_eq!(out, "password=*** next=1");
}

#[test]
fn harmless_words_ending_in_key_are_left_alone() {
    for line in ["monkey: banana", "hotkey: ctrl+k", "turkey=roast"] {
        assert_eq!(masked(line), line);
    }
}

#[test]
fn the_dialog_masks_a_secret_inside_an_array_argument() {
    let out = mask_for_dialog(
        "linear.comment",
        &json!({"items": [{"api_key": "sk-leak", "ok": 1}, [{"token": "t-leak"}]]}),
    );
    let text = confirm_args_for(
        "linear.comment",
        &json!({"items": [{"api_key": "sk-leak"}]}),
    );

    assert_eq!(out["items"][0]["api_key"], "***");
    assert_eq!(out["items"][0]["ok"], 1);
    assert_eq!(out["items"][1][0]["token"], "***");
    assert!(!text.contains("sk-leak"), "{text}");
}

#[test]
fn a_project_path_that_looks_like_a_secret_name_is_not_masked() {
    let tree = json!({
        "agent_overrides": {"/work/api-key-service": "codex"},
        "keymap_overrides": {"open-git": "ctrl+alt+y"},
        "api_token": "tok-abc",
    });

    let out = mask_secret_leaves(&tree);

    assert_eq!(out["agent_overrides"]["/work/api-key-service"], "codex");
    assert_eq!(out["keymap_overrides"]["open-git"], "ctrl+alt+y");
    assert_eq!(out["api_token"], "***");
}

#[test]
fn invisible_characters_are_shown_for_the_whole_format_category() {
    let tag = '\u{E0041}';
    for c in [
        tag,
        '\u{E0001}',
        '\u{2060}',
        '\u{2064}',
        '\u{206F}',
        '\u{FE0F}',
        '\u{E0100}',
        '\u{00AD}',
        '\u{180E}',
        '\u{3164}',
        '\u{115F}',
        '\u{1160}',
    ] {
        let out = visible_multiline(&format!("a{c}b"));

        assert_eq!(out, format!("a\\u{{{:x}}}b", c as u32), "U+{:X}", c as u32);
    }
    assert_eq!(
        visible_multiline("plain\nline\ttab é"),
        "plain\nline\ttab é"
    );
}
