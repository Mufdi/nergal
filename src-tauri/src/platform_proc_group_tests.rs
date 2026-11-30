use super::*;

fn stat_line(comm: &[u8], ppid: u32, pgrp: u32, start: u64) -> Vec<u8> {
    let mut line = b"123 (".to_vec();
    line.extend_from_slice(comm);
    line.extend_from_slice(
        format!(") S {ppid} {pgrp} 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 {start} 0 0").as_bytes(),
    );
    line
}

#[test]
fn a_non_utf8_comm_does_not_break_the_stat_parse() {
    let parsed = parse_proc_stat_bytes(&stat_line(&[0xE9, b'x', b')', b' ', 0xFF], 7, 9, 42));
    assert_eq!(
        parsed,
        Some(ProcStat {
            ppid: 7,
            pgrp: 9,
            start_time: 42
        })
    );
}

fn member(pid: u32, pgrp: u32, stdin: Option<&str>) -> GroupMember {
    GroupMember {
        pid,
        pgrp,
        stdin_target: stdin.map(String::from),
    }
}

#[test]
fn a_group_member_outside_the_agent_on_the_session_tty_is_foreign() {
    let members = [
        member(10, 10, Some("/dev/pts/3")),
        member(11, 10, Some("/dev/pts/3")),
        member(12, 10, Some("pipe:[1]")),
    ];
    assert_eq!(
        foreign_tty_reader(&members, 10, &[10], "/dev/pts/3"),
        Some(11)
    );
}

#[test]
fn pipes_other_groups_and_the_agent_itself_do_not_count() {
    let members = [
        member(10, 10, Some("/dev/pts/3")),
        member(11, 10, Some("pipe:[1]")),
        member(12, 10, None),
        member(20, 20, Some("/dev/pts/3")),
        member(13, 10, Some("/dev/pts/4")),
    ];
    assert_eq!(foreign_tty_reader(&members, 10, &[10], "/dev/pts/3"), None);
}

#[test]
fn every_recorded_agent_pid_is_exempt() {
    let members = [
        member(10, 10, Some("/dev/pts/3")),
        member(11, 10, Some("/dev/pts/3")),
    ];
    assert_eq!(
        foreign_tty_reader(&members, 10, &[10, 11], "/dev/pts/3"),
        None
    );
}

#[cfg(target_os = "linux")]
#[test]
fn the_linux_reader_lists_a_real_group_with_its_stdin_target() {
    use std::os::unix::process::CommandExt;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("tty-stand-in");
    std::fs::write(&file, b"").unwrap();
    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .stdin(std::fs::File::open(&file).unwrap())
        .process_group(0)
        .spawn()
        .unwrap();
    let pid = child.id();

    let members = read_group_members(pid);
    let target = file.to_string_lossy().into_owned();
    let found = members
        .as_ref()
        .ok()
        .and_then(|m| foreign_tty_reader(m, pid, &[], &target));
    let exempt = members
        .as_ref()
        .ok()
        .and_then(|m| foreign_tty_reader(m, pid, &[pid], &target));
    let _ = child.kill();
    let _ = child.wait();

    assert_eq!(found, Some(pid));
    assert_eq!(exempt, None);
}
