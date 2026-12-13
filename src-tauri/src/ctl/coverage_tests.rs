use super::*;

fn lib_handlers() -> Vec<String> {
    parse_handler_names(include_str!("../lib.rs"))
}

fn shortcut_ids() -> Vec<String> {
    let re = regex::Regex::new(r#"id: "([a-z0-9-]+)""#).unwrap();
    re.captures_iter(include_str!("../../../src/stores/shortcuts.ts"))
        .map(|c| c[1].to_string())
        .collect()
}

#[test]
fn every_tauri_command_has_exactly_one_ledger_entry() {
    let names = lib_handlers();

    assert!(
        names.len() >= 250,
        "only {} handler names parsed",
        names.len()
    );
    for name in &names {
        let entries = TAURI_COMMANDS.iter().filter(|(n, _)| n == name).count();
        assert_eq!(
            entries, 1,
            "{name} needs exactly one TAURI_COMMANDS entry in ctl/coverage.rs (Covered, Pending, NotAgentFacing or Frozen)"
        );
    }
}

#[test]
fn every_shortcut_action_has_exactly_one_ledger_entry() {
    let ids = shortcut_ids();

    assert!(!ids.is_empty());
    for id in &ids {
        let entries = SHORTCUT_ACTIONS.iter().filter(|(n, _)| n == id).count();
        assert_eq!(
            entries, 1,
            "shortcut {id} needs exactly one SHORTCUT_ACTIONS entry in ctl/coverage.rs"
        );
    }
}

#[test]
fn the_last_handler_entry_is_read_without_a_trailing_comma() {
    let src = "tauri::generate_handler![\n    first,\n    // a comment line\n    second,\n    module::third\n])";

    assert_eq!(parse_handler_names(src), vec!["first", "second", "third"]);
}

#[test]
fn covered_entries_point_to_real_registry_commands() {
    let covered: Vec<&str> = TAURI_COMMANDS
        .iter()
        .chain(SHORTCUT_ACTIONS.iter())
        .filter_map(|(_, c)| match c {
            Coverage::Covered(name) => Some(*name),
            _ => None,
        })
        .collect();

    assert!(
        !covered.is_empty(),
        "the ledger covers at least the first command set"
    );
    for name in covered {
        assert!(
            crate::ctl::registry::find(name).is_some(),
            "Covered({name}) is not a command in registry()"
        );
    }
}
