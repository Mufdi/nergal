use crate::ctl::bridge::{CtlBridge, check_respond_origin};
use crate::ctl::coverage::parse_handler_names;
use std::collections::HashSet;

#[test]
fn the_five_ctl_commands_are_registered() {
    let names = parse_handler_names(include_str!("lib.rs"));

    for expected in [
        "ctl_respond",
        "ctl_frontend_ready",
        "agent_control_set",
        "agent_activity_list",
        "get_config_snapshot",
    ] {
        assert!(
            names.iter().any(|n| n == expected),
            "{expected} missing from generate_handler!"
        );
    }
}

#[test]
fn a_reply_from_another_webview_is_ignored() {
    assert!(check_respond_origin("main").is_ok());
    for label in ["browser-child-1", "Main", "", "main "] {
        assert!(check_respond_origin(label).is_err(), "{label:?}");
    }
}

#[test]
fn ctl_respond_takes_the_calling_webview() {
    let mut found = None;
    for entry in walkdir::WalkDir::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")) {
        let entry = entry.unwrap();
        if entry.path().extension().is_none_or(|e| e != "rs") {
            continue;
        }
        if entry
            .file_name()
            .to_str()
            .is_some_and(|n| n.ends_with("_tests.rs"))
        {
            continue;
        }
        let src = std::fs::read_to_string(entry.path()).unwrap();
        if let Some(at) = src.find("fn ctl_respond(") {
            let signature = &src[at..];
            let end = signature.find('{').unwrap_or(signature.len());
            found = Some(signature[..end].to_string());
        }
    }

    let signature = found.expect("a ctl_respond command exists");
    assert!(signature.contains("Webview"), "{signature}");
}

#[test]
fn confirm_ids_are_not_guessable() {
    let mut seen = HashSet::new();
    let mut previous = CtlBridge::random_id();
    for _ in 0..10_000 {
        let next = CtlBridge::random_id();
        assert!(seen.insert(next), "duplicate id");
        assert_ne!(next, previous.wrapping_add(1));
        previous = next;
    }
    assert!(
        seen.iter().any(|id| *id > u128::from(u64::MAX)),
        "ids use the full 128 bits"
    );
}
