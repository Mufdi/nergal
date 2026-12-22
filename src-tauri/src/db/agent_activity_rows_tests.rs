use super::*;

fn entry() -> ActivityEntry {
    ActivityEntry {
        id: 0,
        ts_ms: 1_700_000_000_000,
        transport: "cli".into(),
        caller_kind: "external".into(),
        caller_session_id: None,
        caller_label: "x".into(),
        command: "settings.set".into(),
        args_summary: "{}".into(),
        destructive: true,
        confirmation: "confirmed".into(),
        outcome: "ok".into(),
        error_reason: None,
        duration_ms: 1,
    }
}

#[test]
fn the_listed_row_carries_the_peer_flat_next_to_the_entry_fields() {
    let db = Database::open_in_memory().unwrap();
    let id = db.insert_agent_activity(&entry()).unwrap();
    db.set_agent_activity_peer(id, "zsh (pid 4)").unwrap();

    let rows = db.list_agent_activity_rows(10, None).unwrap();
    let json = serde_json::to_value(&rows[0]).unwrap();

    assert_eq!(json["peer"], "zsh (pid 4)");
    assert_eq!(json["command"], "settings.set");
}

#[test]
fn a_row_without_a_recorded_peer_lists_it_as_null() {
    let db = Database::open_in_memory().unwrap();
    db.insert_agent_activity(&entry()).unwrap();

    let rows = db.list_agent_activity_rows(10, None).unwrap();

    assert_eq!(rows[0].peer, None);
}
