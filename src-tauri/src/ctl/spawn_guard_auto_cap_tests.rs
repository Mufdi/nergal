use super::*;

const GIB: u64 = 1024 * 1024 * 1024;

fn req(key: &str, now: Instant) -> SpawnRequest<'_> {
    SpawnRequest {
        caller_key: key,
        workspace_id: "W1",
        kind: SpawnKind::Resume,
        free_disk: 50 * GIB,
        worktree_count: Some(0),
        soft_cap: 0,
        now,
    }
}

fn nobody_alive(_: &str) -> bool {
    false
}

#[test]
fn auto_builds_in_flight_count_against_the_global_cap_across_callers() {
    let guard = SpawnGuard::default();
    let now = Instant::now();
    let held: Vec<_> = (0..AUTO_SESSIONS_MAX)
        .map(|n| {
            guard
                .try_acquire_auto(&req(&format!("S{n}"), now), &nobody_alive)
                .expect("under the cap")
        })
        .collect();

    assert_eq!(
        guard
            .try_acquire_auto(&req("fresh", now), &nobody_alive)
            .err(),
        Some(AutoDenied::Cap)
    );

    drop(held);
    assert!(
        guard
            .try_acquire_auto(&req("fresh", now), &nobody_alive)
            .is_ok()
    );
}

#[test]
fn a_live_auto_session_keeps_holding_a_slot_after_its_build_ends() {
    let guard = SpawnGuard::default();
    let now = Instant::now();
    for n in 0..AUTO_SESSIONS_MAX {
        let ticket = guard
            .try_acquire_auto(&req(&format!("S{n}"), now), &nobody_alive)
            .unwrap();
        ticket.register_session(&format!("sess-{n}"));
    }
    let later = now + AUTO_SESSION_GRACE + Duration::from_secs(1);

    let all_alive = |_: &str| true;
    assert_eq!(
        guard
            .try_acquire_auto(&req("fresh", later), &all_alive)
            .err(),
        Some(AutoDenied::Cap)
    );
    assert!(
        guard
            .try_acquire_auto(&req("fresh", later), &nobody_alive)
            .is_ok(),
        "ended sessions free their slots"
    );
}

#[test]
fn a_just_registered_session_counts_even_before_it_shows_as_live() {
    let guard = SpawnGuard::default();
    let now = Instant::now();
    for n in 0..AUTO_SESSIONS_MAX {
        let ticket = guard
            .try_acquire_auto(&req(&format!("S{n}"), now), &nobody_alive)
            .unwrap();
        ticket.register_session(&format!("sess-{n}"));
    }

    assert_eq!(
        guard
            .try_acquire_auto(&req("fresh", now), &nobody_alive)
            .err(),
        Some(AutoDenied::Cap)
    );
}

#[test]
fn plain_tickets_do_not_spend_the_auto_budget() {
    let guard = SpawnGuard::default();
    let now = Instant::now();
    let _plain: Vec<_> = (0..AUTO_SESSIONS_MAX)
        .map(|n| guard.try_acquire(&req(&format!("S{n}"), now)).unwrap())
        .collect();

    assert!(
        guard
            .try_acquire_auto(&req("fresh", now), &nobody_alive)
            .is_ok()
    );
}

#[test]
fn the_disk_limit_is_two_gib() {
    let now = Instant::now();
    let with = |free_disk| {
        SpawnGuard::default()
            .try_acquire(&SpawnRequest {
                kind: SpawnKind::Create,
                free_disk,
                ..req("S1", now)
            })
            .err()
    };

    assert_eq!(with(2 * GIB - 1), Some(SpawnLimit::LowDisk));
    assert_eq!(with(2 * GIB), None);
}
