use std::time::Duration;

use tauri_plugin_global_shortcut::Shortcut;

use super::fake_host::{FakeBrowserAgentHost, Recorded, tokio_now};
use super::host::BrowserAgentHost;
use super::stop::{apply_tick, on_action_start, stop_all_active};

#[test]
fn the_stop_chord_string_parses() {
    let chord = crate::browser::BROWSER_AGENT_STOP_CHORD;

    assert_eq!(chord, "ctrl+alt+shift+period");
    chord
        .parse::<Shortcut>()
        .unwrap_or_else(|e| panic!("{chord} must parse with the global-shortcut parser: {e}"));
}

#[tokio::test(start_paused = true)]
async fn the_chord_is_registered_when_the_first_session_enters_active() {
    let fake = FakeBrowserAgentHost::new();
    fake.set_on("s1", true);
    fake.set_on("s2", true);

    let first = fake.access().begin("s1", Some("bt-1"));
    on_action_start(&*fake, tokio_now());
    assert_eq!(fake.chord_registers(), 1);

    let second = fake.access().begin("s2", Some("bt-2"));
    on_action_start(&*fake, tokio_now());
    assert_eq!(
        fake.chord_registers(),
        1,
        "already registered for the first"
    );
    drop((first, second));
}

#[tokio::test(start_paused = true)]
async fn the_chord_handler_stops_every_active_session() {
    let fake = FakeBrowserAgentHost::new();
    for session in ["s1", "s2", "s3"] {
        fake.set_on(session, true);
    }
    let g1 = fake.access().begin("s1", Some("bt-1"));
    let g2 = fake.access().begin("s2", Some("bt-2"));

    let mut stopped = stop_all_active(&*fake, tokio_now());
    stopped.sort();

    assert_eq!(stopped, vec!["s1".to_string(), "s2".to_string()]);
    assert!(!fake.is_on("s1") && !fake.is_on("s2"));
    assert!(fake.is_on("s3"), "an idle session is not touched");
    assert_eq!(fake.revoked(), vec!["s1".to_string(), "s2".to_string()]);
    drop((g1, g2));
}

#[tokio::test(start_paused = true)]
async fn the_chord_is_released_and_idle_emitted_three_seconds_after_the_last_action() {
    let fake = FakeBrowserAgentHost::new();
    fake.set_on("s1", true);
    drop(fake.access().begin("s1", Some("bt-1")));
    on_action_start(&*fake, tokio_now());

    tokio::time::advance(Duration::from_secs(2)).await;
    apply_tick(&*fake, tokio_now());
    assert_eq!(fake.chord_unregisters(), 0, "the tail has not ended");

    tokio::time::advance(Duration::from_millis(1100)).await;
    apply_tick(&*fake, tokio_now());
    assert_eq!(fake.chord_unregisters(), 1);
    let idle: Vec<_> = fake
        .emitted_states()
        .into_iter()
        .filter(|payload| payload["session_id"] == "s1" && payload["state"] == "idle")
        .collect();
    assert_eq!(idle.len(), 1, "{:?}", fake.emitted_states());

    apply_tick(&*fake, tokio_now());
    assert_eq!(fake.chord_unregisters(), 1, "released once");
}

#[tokio::test(start_paused = true)]
async fn the_chord_stays_while_another_session_is_still_acting() {
    let fake = FakeBrowserAgentHost::new();
    fake.set_on("s1", true);
    fake.set_on("s2", true);
    drop(fake.access().begin("s1", Some("bt-1")));
    let busy = fake.access().begin("s2", Some("bt-2"));
    on_action_start(&*fake, tokio_now());

    tokio::time::advance(Duration::from_secs(4)).await;
    apply_tick(&*fake, tokio_now());

    assert_eq!(fake.chord_unregisters(), 0);
    drop(busy);
}

#[tokio::test(start_paused = true)]
async fn the_tick_releases_the_lease_sixty_seconds_after_the_last_action() {
    let fake = FakeBrowserAgentHost::new();
    fake.set_on("s1", true);
    let guard = fake.access().begin("s1", Some("bt-1"));
    fake.hold_lease("s1", "bt-1");
    drop(guard);

    tokio::time::advance(Duration::from_secs(30)).await;
    apply_tick(&*fake, tokio_now());
    assert_eq!(fake.held_leases().len(), 1);

    tokio::time::advance(Duration::from_secs(31)).await;
    apply_tick(&*fake, tokio_now());
    assert!(fake.held_leases().is_empty());
    assert!(fake.log().contains(&Recorded::ReleaseLease {
        session: "s1".into(),
        tab: "bt-1".into()
    }));
}
