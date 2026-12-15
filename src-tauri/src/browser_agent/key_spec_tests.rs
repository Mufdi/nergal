use super::key_spec::{KeySpec, parse_key};

fn parsed(spec: &str) -> KeySpec {
    parse_key(spec).unwrap_or_else(|e| panic!("{spec} should parse: {e:?}"))
}

#[test]
fn a_named_key_parses() {
    for name in ["Enter", "F12", "ArrowDown"] {
        let spec = parsed(name);
        assert_eq!(spec.key, name);
        assert!(
            !spec.ctrl && !spec.alt && !spec.shift && !spec.meta,
            "{name}"
        );
    }
}

#[test]
fn a_single_character_parses() {
    let spec = parsed("a");

    assert_eq!(spec.key, "a");
    assert!(!spec.ctrl && !spec.shift);
}

#[test]
fn a_control_combination_parses() {
    let spec = parsed("Control+A");

    assert_eq!(spec.key, "A");
    assert!(spec.ctrl);
    assert!(!spec.alt && !spec.shift && !spec.meta);
}

#[test]
fn a_shift_combination_parses() {
    let spec = parsed("Shift+Tab");

    assert_eq!(spec.key, "Tab");
    assert!(spec.shift);
    assert!(!spec.ctrl);
}

#[test]
fn an_unknown_modifier_is_rejected() {
    assert!(parse_key("Ctrl+Hyper+Q").is_err());
}

#[test]
fn an_empty_string_is_rejected() {
    assert!(parse_key("").is_err());
}

#[test]
fn two_key_names_are_rejected() {
    assert!(parse_key("Enter+Tab").is_err());
}
