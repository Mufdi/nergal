use std::cell::Cell;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::{Outcome, agent_tag_from_args, send_hook_event_with};

const EVENT: &str = r#"{"hook_event_name":"PreToolUse","tool_name":"Bash"}"#;

fn socket_in(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("hook.sock")
}

fn capture_one_line(listener: UnixListener) -> JoinHandle<Option<serde_json::Value>> {
    listener.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false).unwrap();
                    let mut line = String::new();
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    reader.read_line(&mut line).unwrap();
                    let mut stream = stream;
                    let _ = stream.write_all(b"ack\n");
                    return serde_json::from_str(line.trim()).ok();
                }
                Err(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
                Err(_) => return None,
            }
        }
    })
}

#[test]
fn a_missing_socket_is_quiet_and_never_walks_the_ancestors() {
    let dir = tempfile::tempdir().unwrap();
    let lookups = Cell::new(0);

    let outcome = send_hook_event_with(&socket_in(&dir), EVENT, None, None, |_| {
        lookups.set(lookups.get() + 1);
        Some("s1".into())
    })
    .unwrap();

    assert_eq!(outcome, Outcome::Quiet);
    assert_eq!(lookups.get(), 0);
}

#[test]
fn a_refused_connection_is_quiet() {
    let dir = tempfile::tempdir().unwrap();
    let path = socket_in(&dir);
    drop(UnixListener::bind(&path).unwrap());

    let outcome = send_hook_event_with(&path, EVENT, None, Some("s1".into()), |_| None).unwrap();

    assert_eq!(outcome, Outcome::Quiet);
}

#[test]
fn no_session_id_anywhere_is_quiet_and_sends_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let listener = UnixListener::bind(socket_in(&dir)).unwrap();
    listener.set_nonblocking(true).unwrap();

    let outcome =
        send_hook_event_with(&socket_in(&dir), EVENT, Some("codex"), None, |_| None).unwrap();

    assert_eq!(outcome, Outcome::Quiet);
    assert!(listener.accept().is_err(), "nothing must reach the socket");
}

#[test]
fn the_session_id_is_recovered_from_an_ancestor_by_the_nergal_key_only() {
    let dir = tempfile::tempdir().unwrap();
    let captured = capture_one_line(UnixListener::bind(socket_in(&dir)).unwrap());
    let asked = Cell::new(String::new());

    let outcome = send_hook_event_with(&socket_in(&dir), EVENT, Some("codex"), None, |key| {
        asked.set(key.to_string());
        Some("s1".into())
    })
    .unwrap();

    assert_eq!(outcome, Outcome::Sent);
    assert_eq!(asked.take(), "NERGAL_SESSION_ID");
    let payload = captured.join().unwrap().unwrap();
    assert_eq!(payload["nergal_session_id"], "s1");
}

#[test]
fn an_untagged_call_without_a_session_id_never_walks_the_ancestors() {
    let dir = tempfile::tempdir().unwrap();
    let _listener = UnixListener::bind(socket_in(&dir)).unwrap();
    let lookups = Cell::new(0);

    let outcome = send_hook_event_with(&socket_in(&dir), EVENT, None, None, |_| {
        lookups.set(lookups.get() + 1);
        Some("s1".into())
    })
    .unwrap();

    assert_eq!(outcome, Outcome::Quiet);
    assert_eq!(lookups.get(), 0);
}

#[test]
fn the_environment_session_id_wins_over_the_ancestors() {
    let dir = tempfile::tempdir().unwrap();
    let captured = capture_one_line(UnixListener::bind(socket_in(&dir)).unwrap());
    let lookups = Cell::new(0);

    send_hook_event_with(&socket_in(&dir), EVENT, None, Some("s2".into()), |_| {
        lookups.set(lookups.get() + 1);
        Some("s1".into())
    })
    .unwrap();

    assert_eq!(lookups.get(), 0);
    let payload = captured.join().unwrap().unwrap();
    assert_eq!(payload["nergal_session_id"], "s2");
}

#[test]
fn the_agent_tag_travels_in_the_payload() {
    let dir = tempfile::tempdir().unwrap();
    let captured = capture_one_line(UnixListener::bind(socket_in(&dir)).unwrap());

    send_hook_event_with(
        &socket_in(&dir),
        EVENT,
        Some("codex"),
        Some("s1".into()),
        |_| None,
    )
    .unwrap();

    let payload = captured.join().unwrap().unwrap();
    assert_eq!(payload["nergal_agent"], "codex");
}

#[test]
fn invalid_stdin_json_still_fails() {
    let dir = tempfile::tempdir().unwrap();
    UnixListener::bind(socket_in(&dir)).unwrap();

    let result = send_hook_event_with(
        &socket_in(&dir),
        "{ not json",
        None,
        Some("s1".into()),
        |_| None,
    );

    assert!(result.is_err());
}

#[test]
fn a_trailing_agent_argument_becomes_the_tag() {
    let args = |parts: &[&str]| parts.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(
        agent_tag_from_args(&args(&["stop", "--agent", "codex"])),
        Some("codex".to_string())
    );
    assert_eq!(agent_tag_from_args(&args(&["stop"])), None);
}
