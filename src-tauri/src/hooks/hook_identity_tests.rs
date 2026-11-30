use super::{HookBinding, bind_hook_event, serve_hook_connection, turn_owner_for_stop};
use crate::agents::state::AgentRuntimeState;
use std::sync::mpsc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

type BindCase<'a> = (
    &'a str,
    &'a AgentRuntimeState,
    &'a [u32],
    &'a str,
    bool,
    HookBinding,
);
type OwnerCase<'a> = (&'a str, Option<i32>, &'a [i32], Option<i32>);

fn agents() -> AgentRuntimeState {
    let agents = AgentRuntimeState::bootstrap().unwrap();
    agents.mark_live("s1", "pty1");
    agents.set_shell_pid("s1", "pty1", 500);
    agents.mark_live("s2", "pty2");
    agents.set_shell_pid("s2", "pty2", 600);
    agents
}

fn agents_with_s1_ended() -> AgentRuntimeState {
    let agents = agents();
    agents.mark_dead("s1");
    agents
}

#[test]
fn a_hook_event_binds_only_to_the_session_of_the_sending_tree() {
    let live = agents();
    let ended = agents_with_s1_ended();
    let cases: [BindCase; 10] = [
        (
            "daemon-hosted Stop",
            &live,
            &[9100, 121068, 3108, 1],
            "Stop",
            true,
            HookBinding::Reject,
        ),
        (
            "forged chain-less Stop from another tree",
            &live,
            &[700, 600],
            "Stop",
            true,
            HookBinding::Reject,
        ),
        (
            "PreToolUse from the own tree",
            &live,
            &[8001, 801, 500],
            "PreToolUse",
            true,
            HookBinding::Accept,
        ),
        (
            "Stop from the own tree",
            &live,
            &[801, 500],
            "Stop",
            true,
            HookBinding::Accept,
        ),
        (
            "agent_completed from the own tree",
            &live,
            &[801, 500],
            "Notification",
            true,
            HookBinding::Accept,
        ),
        (
            "agent_completed forged from another tree",
            &live,
            &[700, 600],
            "Notification",
            true,
            HookBinding::Reject,
        ),
        (
            "late SessionEnd of a dead session with no live shell in the walk",
            &ended,
            &[9100, 3108],
            "SessionEnd",
            false,
            HookBinding::LegacyPath,
        ),
        (
            "SessionEnd of a live session from outside every tree",
            &live,
            &[9100, 3108],
            "SessionEnd",
            true,
            HookBinding::Reject,
        ),
        (
            "forged SessionStart for an ended session from another live tree",
            &ended,
            &[700, 600],
            "SessionStart",
            false,
            HookBinding::Reject,
        ),
        (
            "forged SessionStart for an ended session from a peer reparented to systemd",
            &ended,
            &[3108],
            "SessionStart",
            false,
            HookBinding::Reject,
        ),
    ];
    for (name, agents, ancestors, kind, named_live, expected) in cases {
        assert_eq!(
            bind_hook_event(agents, ancestors, Some("s1"), kind, named_live),
            expected,
            "{name}"
        );
    }
}

#[test]
fn the_turn_owner_is_a_foreground_group_of_the_hook_tree_and_never_the_shells() {
    let cases: [OwnerCase; 5] = [
        (
            "shell group in the foreground",
            Some(500),
            &[500, 801],
            None,
        ),
        (
            "agent group among the ancestors",
            Some(801),
            &[801, 500],
            Some(801),
        ),
        (
            "group outside the hook's ancestry",
            Some(950),
            &[801, 500],
            None,
        ),
        ("foreground unreadable", None, &[801, 500], None),
        (
            "shell group even when the tree lists it first",
            Some(500),
            &[500],
            None,
        ),
    ];
    for (name, fg, ancestor_pgrps, expected) in cases {
        assert_eq!(
            turn_owner_for_stop(fg, 500, ancestor_pgrps),
            expected,
            "{name}"
        );
    }
}

async fn read_ack(reader: &mut BufReader<UnixStream>) -> Option<String> {
    let mut line = String::new();
    tokio::time::timeout(Duration::from_millis(500), reader.read_line(&mut line))
        .await
        .ok()?
        .ok()?;
    (!line.is_empty()).then_some(line)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_server_acks_an_event_line_before_processing_it() {
    let (server_side, client_side) = UnixStream::pair().unwrap();
    let (release_tx, release_rx) = mpsc::channel::<()>();
    let (seen_tx, seen_rx) = mpsc::channel::<String>();
    let server = tokio::spawn(serve_hook_connection(server_side, move |line| {
        let _ = release_rx.recv_timeout(Duration::from_secs(2));
        let _ = seen_tx.send(line.to_string());
    }));

    let mut client = BufReader::new(client_side);
    client
        .get_mut()
        .write_all(b"{\"hook_event_name\":\"Stop\"}\n")
        .await
        .unwrap();
    let ack = read_ack(&mut client).await;
    release_tx.send(()).unwrap();
    drop(client);
    server.await.unwrap();

    assert!(ack.is_some(), "no ack arrived before the handler finished");
    assert_eq!(
        seen_rx.recv_timeout(Duration::from_secs(1)).unwrap(),
        "{\"hook_event_name\":\"Stop\"}"
    );
}

#[tokio::test]
async fn the_server_acks_a_rescan_control_line_too() {
    let (server_side, client_side) = UnixStream::pair().unwrap();
    let server = tokio::spawn(serve_hook_connection(server_side, |_| {}));

    let mut client = BufReader::new(client_side);
    client
        .get_mut()
        .write_all(b"{\"kind\":\"control\",\"op\":\"rescan_agents\"}\n")
        .await
        .unwrap();
    let ack = read_ack(&mut client).await;
    drop(client);
    server.await.unwrap();

    assert!(ack.is_some(), "the control line got no ack");
}
