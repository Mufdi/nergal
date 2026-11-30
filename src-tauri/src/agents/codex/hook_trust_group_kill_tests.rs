use super::*;
use std::os::unix::fs::PermissionsExt;

fn alive(pid: i32) -> bool {
    match std::fs::read(format!("/proc/{pid}/stat")) {
        Ok(bytes) => {
            let state = bytes
                .iter()
                .rposition(|b| *b == b')')
                .and_then(|i| bytes.get(i + 2));
            state != Some(&b'Z')
        }
        Err(_) => false,
    }
}

#[test]
fn a_timed_out_probe_kills_the_whole_process_group() {
    let dir = tempfile::tempdir().unwrap();
    let pid_file = dir.path().join("grandchild.pid");
    let script = dir.path().join("fake-codex");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nsleep 300 &\necho $! > \"{}\"\nwait\n",
            pid_file.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

    let status = probe(&script, dir.path(), Duration::from_millis(600));
    assert_eq!(status, HookStatus::Unknown);

    let grandchild: i32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while alive(grandchild) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    let leaked = alive(grandchild);
    if leaked {
        // SAFETY: cleanup of the sleeper this test spawned.
        unsafe { libc::kill(grandchild, libc::SIGKILL) };
    }
    assert!(!leaked, "the grandchild outlived the probe");
}
