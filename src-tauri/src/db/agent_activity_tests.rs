use super::*;

fn entry(label: &str) -> ActivityEntry {
    ActivityEntry {
        id: 0,
        ts_ms: 1_700_000_000_000,
        transport: "cli".into(),
        caller_kind: "external".into(),
        caller_session_id: None,
        caller_label: label.into(),
        command: "session.list".into(),
        args_summary: "{}".into(),
        destructive: false,
        confirmation: "not_needed".into(),
        outcome: "ok".into(),
        error_reason: None,
        duration_ms: 3,
    }
}

#[test]
fn an_entry_reads_back_with_every_column() {
    let db = Database::open_in_memory().unwrap();
    let cancelled = ActivityEntry {
        caller_kind: "session".into(),
        caller_session_id: Some("S1".into()),
        command: "settings.set".into(),
        args_summary: r#"{"key":"claude_binary","value":"/opt/x"}"#.into(),
        destructive: true,
        confirmation: "cancelled".into(),
        outcome: "cancelled".into(),
        error_reason: Some("confirmation_cancelled".into()),
        duration_ms: 1200,
        ..entry("api-fix")
    };
    let unavailable = ActivityEntry {
        destructive: true,
        confirmation: "unavailable".into(),
        outcome: "error".into(),
        error_reason: Some("frontend_unavailable".into()),
        ..entry("external: zsh (pid 4242)")
    };

    let first = db.insert_agent_activity(&cancelled).unwrap();
    let second = db.insert_agent_activity(&unavailable).unwrap();

    let rows = db.list_agent_activity(10, None).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows[0],
        ActivityEntry {
            id: second,
            ..unavailable
        }
    );
    assert_eq!(
        rows[1],
        ActivityEntry {
            id: first,
            ..cancelled
        }
    );
}

#[test]
fn the_table_keeps_only_the_newest_5000_rows() {
    let db = Database::open_in_memory().unwrap();
    let first_id = db.insert_agent_activity(&entry("first")).unwrap();
    for n in 0..5000 {
        db.insert_agent_activity(&entry(&format!("row-{n}")))
            .unwrap();
    }

    let rows = db.list_agent_activity(10_000, None).unwrap();

    assert_eq!(rows.len(), 5000);
    assert!(
        rows.iter().all(|row| row.id != first_id),
        "the oldest row is pruned"
    );
    assert_eq!(rows.last().map(|row| row.id), Some(first_id + 1));
}

#[test]
fn listing_returns_the_newest_first_and_pages_with_before_id() {
    let db = Database::open_in_memory().unwrap();
    let ids: Vec<i64> = (0..5)
        .map(|n| {
            db.insert_agent_activity(&entry(&format!("row-{n}")))
                .unwrap()
        })
        .collect();

    let newest = db.list_agent_activity(2, None).unwrap();
    assert_eq!(
        newest.iter().map(|r| r.id).collect::<Vec<_>>(),
        vec![ids[4], ids[3]]
    );

    let older = db.list_agent_activity(2, Some(ids[3])).unwrap();
    assert_eq!(
        older.iter().map(|r| r.id).collect::<Vec<_>>(),
        vec![ids[2], ids[1]]
    );
}
