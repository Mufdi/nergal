use super::deliver_prompt_tests::{instance_with_captured_writer, register};
use super::*;
use std::time::{Duration, Instant};

fn ended_instance() -> PtyInstance {
    let (mut instance, _) = instance_with_captured_writer();
    let pair = NativePtySystem::default()
        .openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })
        .unwrap();
    let child = pair
        .slave
        .spawn_command(CommandBuilder::new("true"))
        .unwrap();
    drop(pair.slave);
    if let Some(mut sleeper) = instance.child.replace(child) {
        let _ = sleeper.kill();
        let _ = sleeper.wait();
    }
    instance.child_pid = instance.child.as_ref().and_then(|c| c.process_id());
    instance.master = pair.master;
    wait_for_exit(instance.child_pid.unwrap());
    instance
}

// WNOWAIT leaves the child unreaped, as an ended shell is when the list is requested.
fn wait_for_exit(pid: u32) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        // SAFETY: `siginfo_t` is a plain C struct that `waitid` fills.
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        let rc = unsafe {
            libc::waitid(
                libc::P_PID,
                pid as libc::id_t,
                &mut info,
                libc::WEXITED | libc::WNOWAIT | libc::WNOHANG,
            )
        };
        if rc == 0 && info.si_signo == libc::SIGCHLD {
            return;
        }
        assert!(Instant::now() < deadline, "process {pid} did not end");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn register_free_shell(mgr: &PtyManager, term_id: &str, pty_id: &str, instance: PtyInstance) {
    register(mgr, term_id, pty_id, instance);
    list_free_shell(mgr, term_id);
}

fn list_free_shell(mgr: &PtyManager, term_id: &str) {
    mgr.aux_shells
        .lock()
        .unwrap()
        .entry("free".to_string())
        .or_default()
        .push(term_id.to_string());
}

#[test]
fn the_live_list_drops_an_ended_shell() {
    let mgr = PtyManager::new();
    let (running, _) = instance_with_captured_writer();
    register_free_shell(&mgr, "free::x1", "pty-free::x1-1", running);
    register_free_shell(&mgr, "free::x2", "pty-free::x2-1", ended_instance());

    let live = live_aux_shells(&mgr, "free").unwrap();

    assert_eq!(live, vec!["free::x1".to_string()]);
    assert!(!mgr.has_session_pty("free::x2"));
    assert!(!mgr.instances.lock().unwrap().contains_key("pty-free::x2-1"));
    assert!(mgr.has_session_pty("free::x1"));
    assert!(mgr.instances.lock().unwrap().contains_key("pty-free::x1-1"));
    assert_eq!(
        mgr.aux_shells.lock().unwrap().get("free"),
        Some(&vec!["free::x1".to_string()])
    );
}

#[test]
fn a_starting_shell_is_left_alone() {
    let mgr = PtyManager::new();
    mgr.session_ptys
        .lock()
        .unwrap()
        .insert("free::x3".to_string(), "pty-free::x3-1".to_string());
    list_free_shell(&mgr, "free::x3");

    let live = live_aux_shells(&mgr, "free").unwrap();

    assert_eq!(live, vec!["free::x3".to_string()]);
    assert_eq!(
        mgr.session_ptys
            .lock()
            .unwrap()
            .get("free::x3")
            .map(String::as_str),
        Some("pty-free::x3-1")
    );
}

#[test]
fn only_the_current_terminal_reports_an_exit() {
    assert!(!shell_exit_is_current(Some("pty-b"), "pty-a"));
    assert!(shell_exit_is_current(Some("pty-b"), "pty-b"));
    assert!(!shell_exit_is_current(None, "pty-b"));
}
