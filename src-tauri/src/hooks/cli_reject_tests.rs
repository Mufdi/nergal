use super::{AckVerdict, parse_ack, wait_for_ack};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::{Duration, Instant};

#[test]
fn the_reply_line_maps_to_a_verdict() {
    let cases: [(&[u8], AckVerdict); 7] = [
        (b"ack", AckVerdict::Ack),
        (b"ack\n", AckVerdict::Ack),
        (b"reject", AckVerdict::Reject),
        (b"reject\r\n", AckVerdict::Reject),
        (b"", AckVerdict::Missing),
        (b"garbage", AckVerdict::Missing),
        (b"rejected-ish", AckVerdict::Missing),
    ];
    for (reply, expected) in cases {
        assert_eq!(parse_ack(reply), expected, "{reply:?}");
    }
}

fn answer_with(reply: &'static [u8]) -> (UnixStream, std::thread::JoinHandle<()>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hook.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let client = UnixStream::connect(&path).unwrap();
    let server = std::thread::spawn(move || {
        let _keep = dir;
        let (mut stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        stream.write_all(reply).unwrap();
        std::thread::sleep(Duration::from_millis(400));
    });
    (client, server)
}

#[test]
fn a_reject_reply_is_reported_at_once() {
    let (mut client, server) = answer_with(b"reject\n");
    client.write_all(b"{}\n").unwrap();
    let started = Instant::now();
    assert_eq!(wait_for_ack(&mut client), AckVerdict::Reject);
    assert!(started.elapsed() < Duration::from_millis(150));
    let _ = server.join();
}

#[test]
fn an_ack_reply_is_reported_as_an_ack() {
    let (mut client, server) = answer_with(b"ack\n");
    client.write_all(b"{}\n").unwrap();
    assert_eq!(wait_for_ack(&mut client), AckVerdict::Ack);
    let _ = server.join();
}

#[test]
fn a_silent_server_is_a_missing_ack_after_the_timeout() {
    let (mut client, server) = answer_with(b"");
    client.write_all(b"{}\n").unwrap();
    let started = Instant::now();
    assert_eq!(wait_for_ack(&mut client), AckVerdict::Missing);
    assert!(started.elapsed() >= Duration::from_millis(200));
    let _ = server.join();
}
