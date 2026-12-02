use super::*;
use crate::agents::ResumeTraits;
use crate::agents::codex::rollout_resolver::RolloutTarget;
use crate::hooks::events::HookEvent;
use std::collections::HashSet;
use std::time::Duration;
use tokio::sync::mpsc::unbounded_channel;

const U1: &str = "0199a1b2-0000-7000-8000-000000000001";
const U2: &str = "0199a1b2-0000-7000-8000-000000000002";
const U3: &str = "0199a1b2-0000-7000-8000-000000000003";

fn adapter() -> (CodexAdapter, tempfile::TempDir) {
    let root = tempfile::tempdir().unwrap();
    (
        CodexAdapter::with_config_root(root.path().to_path_buf()),
        root,
    )
}

fn with_cwd(adapter: &CodexAdapter, session: &str) {
    adapter
        .session_cwds
        .insert(session.to_string(), PathBuf::from("/w"));
}

fn ids(items: &[&str]) -> HashSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_launch_kind_follows_the_resume_argument() {
    let cases: [(Option<&str>, RolloutTarget); 4] = [
        (
            None,
            RolloutTarget::Fresh {
                cwd: PathBuf::from("/w"),
                spawned_at: 1000,
            },
        ),
        (
            Some("continue"),
            RolloutTarget::Modified {
                cwd: PathBuf::from("/w"),
                spawned_at: 1000,
            },
        ),
        (
            Some("resume_pick"),
            RolloutTarget::Modified {
                cwd: PathBuf::from("/w"),
                spawned_at: 1000,
            },
        ),
        (
            Some(U1),
            RolloutTarget::ById {
                thread_id: U1.to_string(),
            },
        ),
    ];
    for (resume, expected) in cases {
        let (a, _root) = adapter();
        with_cwd(&a, "s");

        a.record_launch("s", resume, 1000);

        assert_eq!(a.launch_target("s"), Some(expected), "{resume:?}");
    }
}

#[test]
fn every_launch_bumps_the_generation() {
    let (a, _root) = adapter();
    with_cwd(&a, "s");

    a.record_launch("s", None, 1000);
    let first = a.launch_generation("s").unwrap();
    a.record_launch("s", Some(U1), 2000);

    assert!(a.launch_generation("s").unwrap() > first);
}

#[test]
fn spawn_records_the_launch_even_without_codex_on_the_path() {
    let (a, _root) = adapter();
    let cwd = std::path::Path::new("/w");
    let ctx = SpawnContext {
        session_id: "spawned",
        cwd,
        resume_from: None,
        initial_prompt: None,
        injected_context: None,
        launch_options: None,
        session_name: None,
    };

    let _ = a.spawn(&ctx);

    match a.launch_target("spawned") {
        Some(RolloutTarget::Fresh {
            cwd: recorded,
            spawned_at,
        }) => {
            assert_eq!(recorded, PathBuf::from("/w"));
            assert!(spawned_at > 1_700_000_000, "spawn time is the wall clock");
        }
        other => panic!("expected a fresh launch, got {other:?}"),
    }
}

#[tokio::test]
async fn a_relaunch_replaces_the_tail_of_the_earlier_launch() {
    let (a, _root) = adapter();
    with_cwd(&a, "s");
    let (tx, _rx) = unbounded_channel();

    a.record_launch("s", None, 1000);
    a.start_event_pump("s", tx.clone()).await.unwrap();
    let (first_gen, first_target) = a.running_tail("s").unwrap();
    assert_eq!(
        first_target,
        RolloutTarget::Fresh {
            cwd: PathBuf::from("/w"),
            spawned_at: 1000
        }
    );

    a.start_event_pump("s", tx.clone()).await.unwrap();
    assert_eq!(
        a.running_tail("s"),
        Some((first_gen, first_target.clone())),
        "a repeated start for the same launch is a no-op"
    );

    a.record_launch("s", Some(U1), 2000);
    a.start_event_pump("s", tx).await.unwrap();
    let (second_gen, second_target) = a.running_tail("s").unwrap();
    assert!(second_gen > first_gen);
    assert_eq!(
        second_target,
        RolloutTarget::ById {
            thread_id: U1.to_string()
        }
    );
}

#[tokio::test]
async fn the_replaced_tail_no_longer_reports() {
    let (a, root) = adapter();
    with_cwd(&a, "s");
    let (tx, mut rx) = unbounded_channel();

    a.record_launch("s", None, 1_700_000_000);
    a.start_event_pump("s", tx.clone()).await.unwrap();
    a.record_launch("s", Some(U2), 1_700_000_000);
    a.start_event_pump("s", tx).await.unwrap();

    let dir = root
        .path()
        .join("sessions")
        .join("2023")
        .join("11")
        .join("14");
    std::fs::create_dir_all(&dir).unwrap();
    let meta = serde_json::json!({
        "timestamp": "2023-11-14T22:13:21.000Z",
        "type": "session_meta",
        "payload": { "id": U1, "cwd": "/w", "timestamp": "2023-11-14T22:13:21.000Z" },
    });
    std::fs::write(
        dir.join(format!("rollout-2023-11-14T22-13-21-{U1}.jsonl")),
        format!("{meta}\n"),
    )
    .unwrap();

    let got = tokio::time::timeout(Duration::from_millis(900), rx.recv()).await;
    assert!(
        got.is_err(),
        "the first launch's tail must be cancelled, got {got:?}"
    );
}

#[tokio::test]
async fn a_started_pump_reports_the_thread_of_a_rollout_it_finds() {
    let (a, root) = adapter();
    with_cwd(&a, "s");
    let (tx, mut rx) = unbounded_channel();
    a.record_launch("s", None, 1_700_000_000);
    a.start_event_pump("s", tx).await.unwrap();

    let dir = root
        .path()
        .join("sessions")
        .join("2023")
        .join("11")
        .join("14");
    std::fs::create_dir_all(&dir).unwrap();
    let meta = serde_json::json!({
        "timestamp": "2023-11-14T22:13:21.000Z",
        "type": "session_meta",
        "payload": { "id": U1, "cwd": "/w", "timestamp": "2023-11-14T22:13:21.000Z" },
    });
    std::fs::write(
        dir.join(format!("rollout-2023-11-14T22-13-21-{U1}.jsonl")),
        format!("{meta}\n"),
    )
    .unwrap();

    let ev = tokio::time::timeout(Duration::from_secs(5), rx.recv())
        .await
        .expect("the tail reports within the poll schedule")
        .unwrap();
    match ev {
        HookEvent::AgentThreadId {
            session_id,
            thread_id,
        } => {
            assert_eq!(session_id, "s");
            assert_eq!(thread_id, U1);
        }
        other => panic!("expected AgentThreadId, got {other:?}"),
    }
}

#[tokio::test]
async fn taken_ids_are_those_bound_by_other_sessions_running_tails() {
    let (a, _root) = adapter();
    let (tx, _rx) = unbounded_channel();
    for s in ["s1", "s2", "s3"] {
        with_cwd(&a, s);
        a.record_launch(s, None, 1000);
        a.start_event_pump(s, tx.clone()).await.unwrap();
    }
    let generation_of = |s: &str| a.launch_generation(s).unwrap();

    a.bind_thread("s2", generation_of("s2"), U2);
    a.bind_thread("s3", generation_of("s3"), U3);

    assert_eq!(a.taken_ids_for("s1"), ids(&[U2, U3]));
    assert_eq!(a.taken_ids_for("s2"), ids(&[U3]));

    a.stop_event_pump("s2").await.unwrap();
    assert_eq!(a.taken_ids_for("s1"), ids(&[U3]));
}

#[tokio::test]
async fn a_replaced_tail_releases_its_bound_thread_and_a_stale_bind_is_dropped() {
    let (a, _root) = adapter();
    let (tx, _rx) = unbounded_channel();
    for s in ["s1", "s2"] {
        with_cwd(&a, s);
        a.record_launch(s, None, 1000);
        a.start_event_pump(s, tx.clone()).await.unwrap();
    }
    let old_gen = a.launch_generation("s2").unwrap();
    a.bind_thread("s2", old_gen, U2);
    assert_eq!(a.taken_ids_for("s1"), ids(&[U2]));

    a.record_launch("s2", Some(U3), 2000);
    a.start_event_pump("s2", tx).await.unwrap();
    assert_eq!(a.taken_ids_for("s1"), ids(&[]), "replaced tail releases U2");

    a.bind_thread("s2", old_gen, U2);
    assert_eq!(
        a.taken_ids_for("s1"),
        ids(&[]),
        "a bind from the old generation is dropped"
    );
}

#[test]
fn codex_resume_takes_no_launch_prompt_and_needs_a_stored_id_for_agent_revives() {
    assert_eq!(
        CodexAdapter::new().resume_traits(),
        ResumeTraits {
            takes_launch_prompt: false,
            agent_revive_needs_stored_id: true,
        }
    );
}

#[test]
fn an_installed_probe_is_handed_back() {
    struct Dead;
    impl crate::agents::SessionProbe for Dead {
        fn is_live(&self, _session: &str) -> bool {
            false
        }
        fn held_files(&self, _session: &str) -> crate::platform_proc::HeldFiles {
            crate::platform_proc::HeldFiles::Unsupported
        }
    }
    let (a, _root) = adapter();
    assert!(a.installed_session_probe().is_none());

    a.install_session_probe(Arc::new(Dead));

    let probe = a.installed_session_probe().expect("probe installed");
    assert!(!probe.is_live("anything"));
}
