use super::*;
use crate::agents::{AgentId, SessionProbe};
use crate::platform_proc::HeldFiles;

fn codex_probe(state: &AgentRuntimeState) -> Arc<dyn SessionProbe> {
    state
        .registry
        .get(&AgentId::codex())
        .expect("codex adapter registered")
        .installed_session_probe()
        .expect("bootstrap installs the probe on the codex adapter")
}

#[test]
fn the_probe_reports_liveness_from_the_live_pty_map() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    let probe = codex_probe(&state);

    assert!(!probe.is_live("probe-live"));
    state.mark_live("probe-live", "pty-1");
    assert!(probe.is_live("probe-live"));
    state.mark_dead("probe-live");
    assert!(!probe.is_live("probe-live"));
}

#[cfg(target_os = "linux")]
#[test]
fn open_files_are_unavailable_while_the_shell_pid_is_unknown() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    let probe = codex_probe(&state);

    state.mark_live("probe-nopid", "pty-1");

    assert_eq!(probe.held_files("probe-nopid"), HeldFiles::Unavailable);
}

#[cfg(target_os = "linux")]
#[test]
fn open_files_come_from_the_descendants_of_the_shell() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let canonical = std::fs::canonicalize(file.path()).unwrap();
    let mut child = std::process::Command::new("sh")
        .arg("-c")
        .arg("exec 3<\"$1\"; sleep 30")
        .arg("sh")
        .arg(file.path())
        .spawn()
        .unwrap();

    let state = AgentRuntimeState::bootstrap().unwrap();
    let probe = codex_probe(&state);
    state.mark_live("probe-desc", "pty-1");
    state.set_shell_pid("probe-desc", "pty-1", std::process::id());

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut seen = false;
    while std::time::Instant::now() < deadline {
        if let HeldFiles::Held(paths) = probe.held_files("probe-desc")
            && paths.contains(&canonical)
        {
            seen = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();

    assert!(seen, "a file held by a descendant of the shell is listed");
}

#[cfg(not(target_os = "linux"))]
#[test]
fn off_linux_open_files_are_unsupported() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    let probe = codex_probe(&state);
    state.mark_live("probe-off", "pty-1");

    assert_eq!(probe.held_files("probe-off"), HeldFiles::Unsupported);
}
