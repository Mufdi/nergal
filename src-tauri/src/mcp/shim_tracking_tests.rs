use super::{Pending, spawn_tracked};

fn registered(pending: &Pending) -> usize {
    pending.lock().unwrap().len()
}

#[tokio::test]
async fn a_request_answered_at_once_leaves_no_handle_behind() {
    let pending = Pending::default();
    let mut tasks = tokio::task::JoinSet::new();

    for i in 0..200 {
        spawn_tracked(&mut tasks, &pending, i.to_string(), async {});
    }
    while tasks.join_next().await.is_some() {}

    assert_eq!(registered(&pending), 0, "stale handles stay in the map");
}

#[tokio::test]
async fn a_waiting_request_keeps_its_handle_until_it_ends() {
    let pending = Pending::default();
    let mut tasks = tokio::task::JoinSet::new();
    let (release, wait) = tokio::sync::oneshot::channel::<()>();

    spawn_tracked(&mut tasks, &pending, "slow".into(), async move {
        let _ = wait.await;
    });
    assert_eq!(registered(&pending), 1);
    release.send(()).unwrap();
    while tasks.join_next().await.is_some() {}

    assert_eq!(registered(&pending), 0);
}

#[tokio::test]
async fn finished_tasks_are_reaped_as_new_requests_arrive() {
    let pending = Pending::default();
    let mut tasks = tokio::task::JoinSet::new();

    for i in 0..100 {
        spawn_tracked(&mut tasks, &pending, i.to_string(), async {});
        tokio::task::yield_now().await;
    }

    assert!(tasks.len() < 20, "{} finished tasks were kept", tasks.len());
}
