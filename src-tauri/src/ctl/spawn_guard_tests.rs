use super::*;
use std::time::Duration;

const GIB: u64 = 1024 * 1024 * 1024;

fn req<'a>(key: &'a str, workspace: &'a str, now: Instant) -> SpawnRequest<'a> {
    SpawnRequest {
        caller_key: key,
        workspace_id: workspace,
        kind: SpawnKind::Create,
        free_disk: 50 * GIB,
        worktree_count: Some(1),
        soft_cap: 0,
        now,
    }
}

#[test]
fn a_count_at_the_cap_is_refused() {
    let guard = SpawnGuard::default();
    let request = SpawnRequest {
        worktree_count: Some(3),
        soft_cap: 3,
        ..req("S1", "W1", Instant::now())
    };

    assert_eq!(
        guard.try_acquire(&request).err(),
        Some(SpawnLimit::WorktreeCap)
    );
    assert_eq!(guard.check(&request), Err(SpawnLimit::WorktreeCap));
}

#[test]
fn no_cap_by_default() {
    let guard = SpawnGuard::default();
    let now = Instant::now();

    let eight = SpawnRequest {
        worktree_count: Some(8),
        ..req("S1", "W1", now)
    };
    let forty = SpawnRequest {
        worktree_count: Some(40),
        ..req("S2", "W1", now)
    };

    assert_eq!(guard.check(&eight), Ok(()));
    assert_eq!(guard.try_acquire(&eight).err(), None);
    assert_eq!(guard.check(&forty), Ok(()));
    assert_eq!(guard.try_acquire(&forty).err(), None);
}

#[test]
fn low_free_disk_is_refused_and_unknown_disk_passes() {
    let guard = SpawnGuard::default();
    let now = Instant::now();

    let low = SpawnRequest {
        free_disk: GIB,
        ..req("S1", "W1", now)
    };
    let unknown = SpawnRequest {
        free_disk: 0,
        ..req("S1", "W1", now)
    };

    assert_eq!(guard.try_acquire(&low).err(), Some(SpawnLimit::LowDisk));
    assert!(guard.try_acquire(&unknown).is_ok());
}

#[test]
fn the_seventh_request_in_a_minute_is_rate_limited_per_key() {
    let guard = SpawnGuard::default();
    let t0 = Instant::now();

    for n in 0..6 {
        let kind = if n % 2 == 0 {
            SpawnKind::Create
        } else {
            SpawnKind::Resume
        };
        let request = SpawnRequest {
            kind,
            ..req("S1", "W1", t0)
        };
        drop(guard.try_acquire(&request).expect("within the window"));
    }

    assert_eq!(
        guard.try_acquire(&req("S1", "W1", t0)).err(),
        Some(SpawnLimit::Rate)
    );
    assert!(
        guard.try_acquire(&req("S2", "W1", t0)).is_ok(),
        "another key is unaffected"
    );
    assert!(
        guard
            .try_acquire(&req("S1", "W1", t0 + Duration::from_secs(61)))
            .is_ok(),
        "the window frees after 60 s"
    );
}

#[test]
fn a_third_in_flight_ticket_for_one_key_is_refused() {
    let guard = SpawnGuard::default();
    let now = Instant::now();
    let first = guard.try_acquire(&req("S1", "W1", now)).unwrap();
    let _second = guard.try_acquire(&req("S1", "W1", now)).unwrap();

    assert_eq!(
        guard.try_acquire(&req("S1", "W1", now)).err(),
        Some(SpawnLimit::Rate)
    );
    assert_eq!(guard.in_flight("S1"), 2);

    drop(first);
    assert_eq!(guard.in_flight("S1"), 1);
    assert!(guard.try_acquire(&req("S1", "W1", now)).is_ok());
}

#[test]
fn an_unreadable_worktree_count_is_never_treated_as_zero() {
    let guard = SpawnGuard::default();
    let request = SpawnRequest {
        worktree_count: None,
        ..req("S1", "W1", Instant::now())
    };

    assert_eq!(
        guard.try_acquire(&request).err(),
        Some(SpawnLimit::CountUnavailable)
    );
    assert_eq!(guard.check(&request), Err(SpawnLimit::CountUnavailable));
}

#[test]
fn in_flight_builds_of_the_workspace_count_towards_the_cap() {
    let guard = SpawnGuard::default();
    let now = Instant::now();
    let _building = guard
        .try_acquire(&SpawnRequest {
            soft_cap: 3,
            worktree_count: Some(1),
            ..req("S1", "W1", now)
        })
        .unwrap();

    let other_caller = SpawnRequest {
        soft_cap: 3,
        worktree_count: Some(2),
        ..req("S2", "W1", now)
    };

    assert_eq!(
        guard.try_acquire(&other_caller).err(),
        Some(SpawnLimit::WorktreeCap)
    );
    let other_workspace = SpawnRequest {
        workspace_id: "W2",
        ..other_caller
    };
    assert!(guard.try_acquire(&other_workspace).is_ok());
}

#[test]
fn a_resume_skips_the_cap_and_the_disk_check() {
    let guard = SpawnGuard::default();
    let request = SpawnRequest {
        kind: SpawnKind::Resume,
        worktree_count: Some(99),
        free_disk: GIB,
        soft_cap: 3,
        ..req("S1", "W1", Instant::now())
    };

    assert!(guard.try_acquire(&request).is_ok());
}

#[test]
fn check_takes_no_ticket_and_spends_no_rate() {
    let guard = SpawnGuard::default();
    let now = Instant::now();

    for _ in 0..10 {
        assert_eq!(guard.check(&req("S1", "W1", now)), Ok(()));
    }

    assert_eq!(guard.in_flight("S1"), 0);
    for _ in 0..6 {
        drop(
            guard
                .try_acquire(&req("S1", "W1", now))
                .expect("check spent no rate"),
        );
    }
}
