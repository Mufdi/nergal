use super::*;

fn row(command: &str, outcome: &str) -> ActivityEntry {
    ActivityEntry {
        id: 0,
        ts_ms: 1_700_000_000_000,
        transport: "cli".into(),
        caller_kind: "external".into(),
        caller_session_id: None,
        caller_label: "x".into(),
        command: command.into(),
        args_summary: "{}".into(),
        destructive: false,
        confirmation: "not_needed".into(),
        outcome: outcome.into(),
        error_reason: None,
        duration_ms: 1,
    }
}

fn count(db: &Database, command: &str) -> usize {
    db.list_agent_activity(10_000, None)
        .unwrap()
        .iter()
        .filter(|entry| entry.command == command)
        .count()
}

#[test]
fn a_flood_of_read_only_calls_never_evicts_a_mutating_row() {
    let db = Database::open_in_memory().unwrap();
    let destructive = db
        .insert_agent_activity(&row("settings.set", "ok"))
        .unwrap();

    for _ in 0..(RETAINED_ROWS + 50) {
        db.insert_agent_activity(&row("help", "ok")).unwrap();
    }

    let rows = db.list_agent_activity(10_000, None).unwrap();
    assert_eq!(rows.len(), RETAINED_ROWS as usize);
    assert!(rows.iter().any(|entry| entry.id == destructive));
}

#[test]
fn refused_and_unknown_command_rows_count_as_noise() {
    let db = Database::open_in_memory().unwrap();
    let kept = db
        .insert_agent_activity(&row("settings.set", "ok"))
        .unwrap();

    for n in 0..(RETAINED_ROWS + 10) {
        let noisy = if n % 2 == 0 {
            row("settings.set", "refused")
        } else {
            row("made-up", "error")
        };
        db.insert_agent_activity(&noisy).unwrap();
    }

    assert!(
        db.list_agent_activity(10_000, None)
            .unwrap()
            .iter()
            .any(|entry| entry.id == kept)
    );
}

#[test]
fn a_full_table_of_mutating_rows_drops_the_noise_row_not_a_mutating_one() {
    let db = Database::open_in_memory().unwrap();
    for _ in 0..RETAINED_ROWS {
        db.insert_agent_activity(&row("settings.set", "ok"))
            .unwrap();
    }

    db.insert_agent_activity(&row("help", "ok")).unwrap();

    assert_eq!(count(&db, "settings.set"), RETAINED_ROWS as usize);
    assert_eq!(count(&db, "help"), 0);
}

#[test]
fn a_mutating_row_evicts_noise_before_older_mutating_rows() {
    let db = Database::open_in_memory().unwrap();
    let oldest = db
        .insert_agent_activity(&row("settings.set", "ok"))
        .unwrap();
    for _ in 0..(RETAINED_ROWS - 1) {
        db.insert_agent_activity(&row("help", "ok")).unwrap();
    }

    db.insert_agent_activity(&row("settings.set", "ok"))
        .unwrap();

    let rows = db.list_agent_activity(10_000, None).unwrap();
    assert!(rows.iter().any(|entry| entry.id == oldest));
    assert_eq!(rows.len(), RETAINED_ROWS as usize);
}

#[test]
fn only_mutating_rows_evict_each_other_when_nothing_else_remains() {
    let db = Database::open_in_memory().unwrap();
    let oldest = db
        .insert_agent_activity(&row("settings.set", "ok"))
        .unwrap();
    for _ in 0..RETAINED_ROWS {
        db.insert_agent_activity(&row("settings.set", "ok"))
            .unwrap();
    }

    let rows = db.list_agent_activity(10_000, None).unwrap();

    assert_eq!(rows.len(), RETAINED_ROWS as usize);
    assert!(rows.iter().all(|entry| entry.id != oldest));
}

#[test]
fn a_mutating_command_that_failed_without_effect_counts_as_noise() {
    let db = Database::open_in_memory().unwrap();
    let kept = db
        .insert_agent_activity(&row("settings.set", "ok"))
        .unwrap();

    for _ in 0..(RETAINED_ROWS + 10) {
        db.insert_agent_activity(&row("settings.set", "error"))
            .unwrap();
    }

    assert!(
        db.list_agent_activity(10_000, None)
            .unwrap()
            .iter()
            .any(|entry| entry.id == kept)
    );
}

#[test]
fn a_flood_of_routine_writes_never_evicts_destructive_or_confirmed_evidence() {
    let db = Database::open_in_memory().unwrap();
    let mut destructive = row("settings.set", "ok");
    destructive.destructive = true;
    destructive.confirmation = "confirmed".into();
    db.insert_agent_activity(&destructive).unwrap();
    let mut confirmed = row("session.open", "ok");
    confirmed.confirmation = "confirmed".into();
    db.insert_agent_activity(&confirmed).unwrap();

    for _ in 0..(RETAINED_ROWS + 50) {
        db.insert_agent_activity(&row("theme.set", "ok")).unwrap();
    }

    assert_eq!(count(&db, "settings.set"), 1);
    assert_eq!(count(&db, "session.open"), 1);
}
