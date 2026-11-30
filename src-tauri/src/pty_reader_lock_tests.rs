use super::*;
use crate::agents::AgentId;
use crate::agents::state::{AgentRuntimeState, StatusChange, TurnOwner};
use crate::terminal::program_status::{ProgramStatus, RootState};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use std::sync::mpsc;
use std::time::Duration;

fn status(state: RootState) -> ProgramStatus {
    ProgramStatus {
        state,
        kind: None,
        msg: None,
    }
}

#[cfg(unix)]
#[test]
fn the_reader_path_records_the_turn_owner_while_the_instances_lock_is_held() {
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })
        .unwrap();
    let mut cmd = CommandBuilder::new("sleep");
    cmd.arg("30");
    let mut child = pair.slave.spawn_command(cmd).unwrap();
    let child_pid = child.process_id().unwrap();
    drop(pair.slave);
    let handle = ForegroundHandle::from_master(pair.master.as_ref()).unwrap();

    let agents = Arc::new(AgentRuntimeState::bootstrap().unwrap());
    agents.register_session("reader-lock", AgentId::claude_code());
    agents.mark_live("reader-lock", "pty-1");
    agents.set_shell_pid("reader-lock", "pty-1", 1);

    let manager = PtyManager::new();
    let _writer_holding_instances = manager.instances.lock().unwrap();

    let (tx, rx) = mpsc::channel();
    let worker_agents = Arc::clone(&agents);
    std::thread::spawn(move || {
        let change = StatusChange {
            previous: Some(status(RootState::Working)),
            current: Some(status(RootState::Done)),
        };
        record_osc_turn_owner(&worker_agents, "reader-lock", "pty-1", &change, || {
            handle.probe()
        });
        let _ = tx.send(());
    });

    let finished = rx.recv_timeout(Duration::from_secs(5));
    let _ = child.kill();
    let _ = child.wait();
    finished.expect("the reader path blocked on the instances lock");
    assert_eq!(
        agents.turn_owner("reader-lock"),
        Some(TurnOwner::Group(child_pid as i32))
    );
}

#[test]
fn the_foreground_is_probed_only_when_a_root_turn_ended() {
    let agents = AgentRuntimeState::bootstrap().unwrap();
    agents.register_session("probe-lazy", AgentId::claude_code());
    agents.mark_live("probe-lazy", "pty-1");

    for (previous, current) in [
        (Some(RootState::Idle), Some(RootState::Working)),
        (None, Some(RootState::Idle)),
        (Some(RootState::Working), Some(RootState::Blocked)),
        (Some(RootState::Done), Some(RootState::Done)),
    ] {
        let change = StatusChange {
            previous: previous.map(status),
            current: current.map(status),
        };
        record_osc_turn_owner(&agents, "probe-lazy", "pty-1", &change, || {
            panic!("probed on {previous:?} -> {current:?}")
        });
    }
}

#[test]
fn the_nonblocking_probe_gives_up_while_the_instances_lock_is_held() {
    let manager = Arc::new(PtyManager::new());
    manager
        .session_ptys
        .lock()
        .unwrap()
        .insert("try-probe".into(), "pty-1".into());
    let _writer_holding_instances = manager.instances.lock().unwrap();

    let (tx, rx) = mpsc::channel();
    let worker = Arc::clone(&manager);
    std::thread::spawn(move || {
        let _ = tx.send(worker.try_foreground_probe("try-probe"));
    });

    let probe = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the nonblocking probe waited on the instances lock");
    assert_eq!(probe, None);
}
