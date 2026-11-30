use super::{agent_pids_in_group, peer_pid_reused, serve_hook_connection_with};
use std::sync::mpsc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

async fn reply_for(accepted: bool) -> (Option<String>, bool) {
    let (server_side, client_side) = UnixStream::pair().unwrap();
    let (seen_tx, seen_rx) = mpsc::channel::<bool>();
    let server = tokio::spawn(serve_hook_connection_with(
        server_side,
        move |_| ((), accepted),
        move |_, (), accepted| {
            let _ = seen_tx.send(accepted);
        },
    ));
    let mut client = BufReader::new(client_side);
    client.get_mut().write_all(b"{}\n").await.unwrap();
    let mut line = String::new();
    let read = tokio::time::timeout(Duration::from_millis(500), client.read_line(&mut line)).await;
    drop(client);
    server.await.unwrap();
    let reply = read.ok().and_then(|r| r.ok()).map(|_| line);
    (reply, seen_rx.recv_timeout(Duration::from_secs(1)).unwrap())
}

#[tokio::test]
async fn a_rejected_line_is_answered_reject_and_handed_over_unaccepted() {
    let (reply, handled_as) = reply_for(false).await;
    assert_eq!(reply.as_deref(), Some("reject\n"));
    assert!(!handled_as);
}

#[tokio::test]
async fn an_accepted_line_is_answered_ack() {
    let (reply, handled_as) = reply_for(true).await;
    assert_eq!(reply.as_deref(), Some("ack\n"));
    assert!(handled_as);
}

#[test]
fn only_a_changed_start_time_marks_the_peer_pid_as_reused() {
    let cases = [
        (Some(5), Some(5), false),
        (Some(5), Some(6), true),
        (Some(5), None, false),
        (None, Some(6), false),
        (None, None, false),
    ];
    for (recorded, current, expected) in cases {
        assert_eq!(
            peer_pid_reused(recorded, current),
            expected,
            "{recorded:?} {current:?}"
        );
    }
}

#[test]
fn the_agent_pids_are_the_ancestors_inside_the_owning_group() {
    let ancestors = [(30, 900), (31, 700), (32, 700), (33, 5)];
    assert_eq!(agent_pids_in_group(700, &ancestors), vec![31, 32]);
    assert_eq!(agent_pids_in_group(1, &ancestors), Vec::<u32>::new());
}
