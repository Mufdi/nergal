use super::*;
use std::collections::BTreeSet;
use std::sync::mpsc;
use std::time::Instant;

#[test]
fn a_second_session_sharing_a_default_pin_is_reported() {
    let vault = tempfile::tempdir().unwrap();
    let note = vault.path().join("Std.md");
    std::fs::write(&note, "v1").unwrap();
    let pinned = note.to_string_lossy().into_owned();
    let state = PinnedNotesWatcherState::new();
    let (tx, rx) = mpsc::channel::<(String, String)>();
    let report = |tx: mpsc::Sender<(String, String)>| {
        move |session: String, path: String| {
            let _ = tx.send((session, path));
        }
    };
    let one = vec![("S1".to_string(), vec![pinned.clone()])];
    let two = vec![
        ("S1".to_string(), vec![pinned.clone()]),
        ("S2".to_string(), vec![pinned.clone()]),
    ];
    assert!(state.rebuild_with(&one, report(tx.clone())).unwrap());

    let rebuilt = state.rebuild_with(&two, report(tx)).unwrap();

    assert!(
        rebuilt,
        "a new session on a watched path must rebuild the watch"
    );
    std::fs::write(&note, "v2").unwrap();
    let expected: BTreeSet<(String, String)> = [
        ("S1".to_string(), pinned.clone()),
        ("S2".to_string(), pinned),
    ]
    .into();
    let mut reported = BTreeSet::new();
    let deadline = Instant::now() + Duration::from_secs(10);
    while reported != expected && Instant::now() < deadline {
        if let Ok(event) = rx.recv_timeout(Duration::from_millis(100)) {
            reported.insert(event);
        }
    }
    assert_eq!(reported, expected);
}
