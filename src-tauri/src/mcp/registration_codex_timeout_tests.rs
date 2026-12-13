use super::apply_codex_registration;

const COMMAND: &str = "/usr/bin/nergal";

fn doc(text: &str) -> toml_edit::DocumentMut {
    text.parse().unwrap()
}

fn timeout(doc: &toml_edit::DocumentMut) -> Option<i64> {
    doc["mcp_servers"]["nergal"]["tool_timeout_sec"].as_integer()
}

#[test]
fn a_new_registration_carries_a_timeout_of_at_least_120_seconds() {
    let mut document = toml_edit::DocumentMut::new();

    let changed = apply_codex_registration(&mut document, COMMAND, true);

    assert!(changed);
    assert!(timeout(&document).unwrap_or(0) >= 120, "{document}");
}

#[test]
fn an_existing_entry_without_a_timeout_is_reconciled_and_keeps_user_keys() {
    let mut document = doc(
        "[mcp_servers.nergal]\ncommand = \"/usr/bin/nergal\"\nargs = [\"mcp\"]\nstartup_timeout_sec = 30\n",
    );

    let changed = apply_codex_registration(&mut document, COMMAND, true);

    assert!(changed, "an entry that lacks the timeout must be rewritten");
    assert_eq!(timeout(&document), Some(120));
    assert_eq!(
        document["mcp_servers"]["nergal"]["startup_timeout_sec"].as_integer(),
        Some(30)
    );
}

#[test]
fn a_lower_value_is_raised_and_a_higher_user_value_is_kept() {
    let mut low = doc(
        "[mcp_servers.nergal]\ncommand = \"/usr/bin/nergal\"\nargs = [\"mcp\"]\ntool_timeout_sec = 30\n",
    );
    let mut high = doc(
        "[mcp_servers.nergal]\ncommand = \"/usr/bin/nergal\"\nargs = [\"mcp\"]\ntool_timeout_sec = 600\n",
    );

    let low_changed = apply_codex_registration(&mut low, COMMAND, true);
    let high_changed = apply_codex_registration(&mut high, COMMAND, true);

    assert!(low_changed);
    assert_eq!(timeout(&low), Some(120));
    assert!(
        !high_changed,
        "nothing to change when the user value is higher"
    );
    assert_eq!(timeout(&high), Some(600));
}

#[test]
fn a_changed_command_is_updated_in_place_without_rebuilding_the_entry() {
    let mut document = doc(
        "[mcp_servers.nergal]\ncommand = \"/old/nergal\"\nargs = [\"mcp\"]\ntool_timeout_sec = 300\nenv_vars = [\"HOME\"]\n\n[mcp_servers.other]\ncommand = \"x\"\n",
    );

    let changed = apply_codex_registration(&mut document, COMMAND, true);

    assert!(changed);
    let entry = &document["mcp_servers"]["nergal"];
    assert_eq!(entry["command"].as_str(), Some(COMMAND));
    assert_eq!(entry["tool_timeout_sec"].as_integer(), Some(300));
    assert!(
        entry["env_vars"].is_array(),
        "user keys survive: {document}"
    );
    assert_eq!(
        document["mcp_servers"]["other"]["command"].as_str(),
        Some("x")
    );
}

#[test]
fn a_second_pass_changes_nothing() {
    let mut document = toml_edit::DocumentMut::new();
    apply_codex_registration(&mut document, COMMAND, true);

    let again = apply_codex_registration(&mut document, COMMAND, true);

    assert!(!again);
}

#[test]
fn deregistration_still_removes_the_entry() {
    let mut document = toml_edit::DocumentMut::new();
    apply_codex_registration(&mut document, COMMAND, true);

    let removed = apply_codex_registration(&mut document, COMMAND, false);

    assert!(removed);
    assert!(
        document
            .get("mcp_servers")
            .and_then(|s| s.get("nergal"))
            .is_none()
    );
}
