use super::{send_rescan_agents, write_event_and_wait_ack};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn socket(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("hook.sock")
}

fn silent_listener(path: &std::path::Path) -> std::thread::JoinHandle<()> {
    let listener = UnixListener::bind(path).unwrap();
    std::thread::spawn(move || {
        if let Ok((stream, _)) = listener.accept() {
            let mut line = String::new();
            let _ = BufReader::new(&stream).read_line(&mut line);
            std::thread::sleep(Duration::from_millis(1500));
        }
    })
}

#[test]
fn the_event_sender_gives_up_on_a_missing_ack_after_about_250_ms() {
    let dir = tempfile::tempdir().unwrap();
    let path = socket(&dir);
    let listener = silent_listener(&path);

    let started = Instant::now();
    write_event_and_wait_ack(&path, "{\"hook_event_name\":\"Stop\"}").unwrap();
    let elapsed = started.elapsed();
    let _ = listener.join();

    assert!(
        elapsed > Duration::from_millis(200) && elapsed < Duration::from_secs(1),
        "waited {elapsed:?}"
    );
}

#[test]
fn the_event_sender_returns_at_once_when_the_ack_arrives() {
    let dir = tempfile::tempdir().unwrap();
    let path = socket(&dir);
    let listener = UnixListener::bind(&path).unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        stream.write_all(b"ack\n").unwrap();
        std::thread::sleep(Duration::from_millis(500));
    });

    let started = Instant::now();
    write_event_and_wait_ack(&path, "{\"hook_event_name\":\"Stop\"}").unwrap();
    let elapsed = started.elapsed();
    let _ = server.join();

    assert!(elapsed < Duration::from_millis(150), "waited {elapsed:?}");
}

#[test]
fn the_rescan_sender_also_waits_for_the_ack() {
    let dir = tempfile::tempdir().unwrap();
    let path = socket(&dir);
    let listener = silent_listener(&path);

    let started = Instant::now();
    send_rescan_agents(&path).unwrap();
    let elapsed = started.elapsed();
    let _ = listener.join();

    assert!(
        elapsed > Duration::from_millis(200) && elapsed < Duration::from_secs(1),
        "waited {elapsed:?}"
    );
}
