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

mod in_flight {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use serde_json::{Value, json};
    use tokio::io::{AsyncWriteExt, BufReader, DuplexStream};
    use tokio::sync::Semaphore;

    use super::super::{Connect, MAX_IN_FLIGHT, run_with};
    use crate::mcp::transport::{read_frame, write_frame};

    struct Gate {
        open: AtomicUsize,
        peak: AtomicUsize,
        release: Semaphore,
    }

    fn connector(gate: &Arc<Gate>) -> Connect<DuplexStream> {
        let gate = gate.clone();
        Arc::new(move || {
            let gate = gate.clone();
            Box::pin(async move {
                let now = gate.open.fetch_add(1, Ordering::SeqCst) + 1;
                gate.peak.fetch_max(now, Ordering::SeqCst);
                let (shim_side, mut daemon_side) = tokio::io::duplex(64 * 1024);
                tokio::spawn(async move {
                    let Ok(Some(frame)) = read_frame(&mut daemon_side).await else {
                        return;
                    };
                    let msg: Value = serde_json::from_slice(&frame).unwrap();
                    gate.release.acquire().await.unwrap().forget();
                    gate.open.fetch_sub(1, Ordering::SeqCst);
                    let reply = json!({"jsonrpc": "2.0", "id": msg["id"], "result": {}});
                    let _ =
                        write_frame(&mut daemon_side, &serde_json::to_vec(&reply).unwrap()).await;
                });
                Some(shim_side)
            })
        })
    }

    #[tokio::test]
    async fn the_fifth_request_waits_for_a_slot_and_none_is_dropped() {
        let gate = Arc::new(Gate {
            open: AtomicUsize::new(0),
            peak: AtomicUsize::new(0),
            release: Semaphore::new(0),
        });
        let (mut agent_out, shim_in) = tokio::io::duplex(64 * 1024);
        let (shim_out, agent_in) = tokio::io::duplex(64 * 1024);
        let task = tokio::spawn(run_with(
            BufReader::new(shim_in),
            shim_out,
            None,
            connector(&gate),
        ));
        let total = MAX_IN_FLIGHT + 1;

        for id in 0..total {
            let line = format!(
                "{}\n",
                json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": "ctl"}})
            );
            agent_out.write_all(line.as_bytes()).await.unwrap();
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(
            gate.open.load(Ordering::SeqCst),
            MAX_IN_FLIGHT,
            "the extra request must wait, not connect"
        );

        gate.release.add_permits(total);
        let mut reader = BufReader::new(agent_in);
        let mut got = 0;
        while got < total {
            let mut line = String::new();
            let read = tokio::time::timeout(
                Duration::from_secs(3),
                tokio::io::AsyncBufReadExt::read_line(&mut reader, &mut line),
            )
            .await;
            assert!(
                matches!(read, Ok(Ok(n)) if n > 0),
                "only {got} of {total} requests were answered"
            );
            got += 1;
        }

        assert_eq!(gate.peak.load(Ordering::SeqCst), MAX_IN_FLIGHT);
        drop(agent_out);
        let _ = task.await;
    }
}
