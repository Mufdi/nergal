use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use tokio::sync::Semaphore;

use super::*;

const SHORT: Duration = Duration::from_millis(150);

fn gate() -> (
    mpsc::Sender<()>,
    impl FnOnce() -> Result<u32, String> + Send + 'static,
) {
    let (tx, rx) = mpsc::channel::<()>();
    (tx, move || {
        let _ = rx.recv_timeout(Duration::from_secs(10));
        Ok(1)
    })
}

async fn until(what: &str, mut condition: impl FnMut() -> bool) {
    for _ in 0..200 {
        if condition() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("timed out waiting for {what}");
}

#[tokio::test]
async fn read_times_out_without_blocking_the_daemon() {
    let sem = Arc::new(Semaphore::new(1));
    let (release, blocked) = gate();

    let result = run_read_with(sem.clone(), SHORT, blocked).await;

    assert_eq!(result.unwrap_err().reason, "command_timeout");
    assert_eq!(
        sem.available_permits(),
        0,
        "the permit stays with the thread"
    );
    release.send(()).unwrap();
    until("the permit to come back", || sem.available_permits() == 1).await;
}

#[tokio::test]
async fn a_read_waits_when_its_pool_is_full() {
    let sem = Arc::new(Semaphore::new(2));
    let (release_a, blocked_a) = gate();
    let (release_b, blocked_b) = gate();
    let first = tokio::spawn(run_read_with(
        sem.clone(),
        Duration::from_secs(5),
        blocked_a,
    ));
    let second = tokio::spawn(run_read_with(
        sem.clone(),
        Duration::from_secs(5),
        blocked_b,
    ));
    until("both permits taken", || sem.available_permits() == 0).await;

    let third = run_read_with(sem.clone(), SHORT, || Ok(3u32)).await;
    assert_eq!(third.unwrap_err().reason, "command_timeout");

    release_a.send(()).unwrap();
    let fourth = run_read_with(sem.clone(), Duration::from_secs(2), || Ok(4u32)).await;
    assert_eq!(fourth.unwrap(), 4);
    release_b.send(()).unwrap();
    first.await.unwrap().unwrap();
    second.await.unwrap().unwrap();
}

#[tokio::test]
async fn a_hung_gh_read_does_not_block_local_reads() {
    let pools = Arc::new(Pools::new(2, 1));
    let (release, blocked) = gate();
    let hung = {
        let pools = pools.clone();
        tokio::spawn(async move { run_read(&pools, Pool::Network, None, blocked).await })
    };
    until("the network permit", || {
        pools.network.available_permits() == 0
    })
    .await;

    let local = run_read(&pools, Pool::Local, None, || Ok(7u32)).await;

    assert_eq!(local.unwrap(), 7);
    release.send(()).unwrap();
    hung.await.unwrap().unwrap();
}

#[tokio::test]
async fn mutating_command_survives_the_client_timeout() {
    let finished = Arc::new(AtomicBool::new(false));
    let flag = finished.clone();

    let impatient = tokio::time::timeout(
        Duration::from_millis(50),
        run_effect(None, move || {
            std::thread::sleep(Duration::from_millis(300));
            flag.store(true, Ordering::SeqCst);
            Ok(5u32)
        }),
    )
    .await;

    assert!(impatient.is_err(), "the client gave up first");
    until("the effect to finish", || finished.load(Ordering::SeqCst)).await;

    let patient = run_effect(None, || {
        std::thread::sleep(Duration::from_millis(250));
        Ok(5u32)
    })
    .await;
    assert_eq!(patient.unwrap(), 5);
}

#[test]
fn large_diff_is_cut() {
    let text = "é".repeat(3 * 1024 * 1024 / 2);
    let limit = 1024 * 1024 - 1;

    let (cut, truncated) = cut_text(&text, limit);

    assert!(truncated);
    assert!(
        cut.len() <= limit && cut.len() >= limit - 3,
        "{}",
        cut.len()
    );
    assert!(text.starts_with(&cut));
    let (whole, truncated) = cut_text("short", limit);
    assert_eq!((whole.as_str(), truncated), ("short", false));
}

#[tokio::test]
async fn reads_and_effects_set_the_no_prompt_flag_on_their_own_thread() {
    let dir = tempfile::tempdir().unwrap();
    let pools = Pools::new(1, 1);
    assert!(!crate::worktree::no_prompt_active());

    let read = run_read(&pools, Pool::Local, Some(dir.path()), || {
        Ok(crate::worktree::no_prompt_active())
    })
    .await;
    let effect = run_effect(Some(dir.path()), || Ok(crate::worktree::no_prompt_active())).await;

    assert!(read.unwrap(), "the read closure runs under the guard");
    assert!(effect.unwrap(), "the effect closure runs under the guard");
    assert!(!crate::worktree::no_prompt_active());
}
