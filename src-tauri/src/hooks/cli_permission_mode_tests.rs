use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::time::{Duration, Instant};

use super::send_hook_event_with;

fn forwarded(input: &str) -> serde_json::Value {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hook.sock");
    let listener = UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let reader = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false).unwrap();
                    let mut line = String::new();
                    BufReader::new(stream.try_clone().unwrap())
                        .read_line(&mut line)
                        .unwrap();
                    let mut stream = stream;
                    let _ = stream.write_all(b"ack\n");
                    return serde_json::from_str(line.trim()).unwrap();
                }
                Err(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
                Err(_) => panic!("the hook line never arrived"),
            }
        }
    });

    send_hook_event_with(&path, input, None, Some("S1".into()), |_| None).unwrap();
    reader.join().unwrap()
}

#[test]
fn the_hook_command_forwards_the_permission_mode_to_the_socket() {
    let line = forwarded(
        r#"{"hook_event_name":"UserPromptSubmit","permission_mode":"bypassPermissions"}"#,
    );

    assert_eq!(line["permission_mode"], "bypassPermissions");
    assert_eq!(line["nergal_session_id"], "S1");
}
