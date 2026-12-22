use std::sync::Arc;

use crate::agents::state::AgentRuntimeState;
use crate::mcp::CallerInfo;

pub trait ProcInfo: Send + Sync {
    fn ancestors(&self, pid: u32, depth: usize) -> Vec<u32>;
    fn exe_name(&self, pid: u32) -> Option<String>;
    fn start_time(&self, pid: u32) -> Option<u64>;

    fn cgroup(&self, _pid: u32) -> Option<String> {
        None
    }

    fn tty_nr(&self, _pid: u32) -> Option<u64> {
        None
    }

    fn exe_path(&self, _pid: u32) -> Option<String> {
        None
    }

    /// The real parent, including pid 1, which `ancestors` stops short of.
    fn parent(&self, _pid: u32) -> Option<u32> {
        None
    }

    fn own_pid(&self) -> u32 {
        std::process::id()
    }
}

#[cfg(target_os = "linux")]
pub struct LinuxProc;

#[cfg(target_os = "linux")]
impl ProcInfo for LinuxProc {
    fn ancestors(&self, pid: u32, depth: usize) -> Vec<u32> {
        crate::platform_proc::ancestors_of(pid, depth)
    }

    fn exe_name(&self, pid: u32) -> Option<String> {
        crate::platform_proc::exe_file_name_of(pid)
    }

    fn start_time(&self, pid: u32) -> Option<u64> {
        crate::platform_proc::start_time_of(pid)
    }

    fn cgroup(&self, pid: u32) -> Option<String> {
        crate::platform_proc::cgroup_of(pid)
    }

    fn tty_nr(&self, pid: u32) -> Option<u64> {
        crate::platform_proc::tty_nr_of(pid)
    }

    fn exe_path(&self, pid: u32) -> Option<String> {
        crate::platform_proc::exe_path_of(pid)
    }

    fn parent(&self, pid: u32) -> Option<u32> {
        crate::platform_proc::parent_of(pid)
    }
}

pub struct NoProc;

impl ProcInfo for NoProc {
    fn ancestors(&self, _pid: u32, _depth: usize) -> Vec<u32> {
        Vec::new()
    }

    fn exe_name(&self, _pid: u32) -> Option<String> {
        None
    }

    fn start_time(&self, _pid: u32) -> Option<u64> {
        None
    }
}

pub fn default_proc_info() -> Arc<dyn ProcInfo> {
    #[cfg(target_os = "linux")]
    {
        Arc::new(LinuxProc)
    }
    #[cfg(not(target_os = "linux"))]
    {
        Arc::new(NoProc)
    }
}

const CHAIN_DEPTH: usize = 16;

/// The socket peer is the `nergal ctl` process, so the label comes from the
/// first process of the chain that is not `nergal`.
pub fn external_label(peer_pid: u32, recorded_start: Option<u64>, proc: &dyn ProcInfo) -> String {
    let bare = format!("external (pid {peer_pid})");
    if !peer_is_unchanged(peer_pid, recorded_start, proc) {
        return bare;
    }
    std::iter::once(peer_pid)
        .chain(proc.ancestors(peer_pid, CHAIN_DEPTH))
        .find_map(|pid| {
            let exe = proc.exe_name(pid)?;
            (exe != "nergal").then(|| format!("external: {exe} (pid {pid})"))
        })
        .unwrap_or(bare)
}

/// What identifies the process behind a call even when its label is a session name the agent
/// chose itself: the peer pid and exe, plus the first foreign process above it.
pub fn peer_description(peer_pid: u32, proc: &dyn ProcInfo) -> String {
    let exe = proc
        .exe_path(peer_pid)
        .or_else(|| proc.exe_name(peer_pid))
        .unwrap_or_else(|| "?".to_string());
    let foreign = proc
        .ancestors(peer_pid, CHAIN_DEPTH)
        .into_iter()
        .find_map(|pid| {
            let name = proc.exe_name(pid)?;
            (name != "nergal").then(|| format!(", via {name} (pid {pid})"))
        })
        .unwrap_or_default();
    format!("pid {peer_pid}, exe {exe}{foreign}")
}

/// Taken when the connection is accepted, while the peer is surely the process that
/// connected; a pid that no longer matches its recorded start is not described.
pub fn connection_peer(peer_pid: u32, recorded_start: Option<u64>, proc: &dyn ProcInfo) -> String {
    if peer_is_unchanged(peer_pid, recorded_start, proc) {
        peer_description(peer_pid, proc)
    } else {
        format!("pid {peer_pid} (unverified)")
    }
}

/// A reused pid would otherwise label an unrelated process.
fn peer_is_unchanged(peer_pid: u32, recorded_start: Option<u64>, proc: &dyn ProcInfo) -> bool {
    recorded_start.is_some() && proc.start_time(peer_pid) == recorded_start
}

pub fn classify_caller(
    agents: &AgentRuntimeState,
    resolved: Option<String>,
    peer_pid: Option<u32>,
    recorded_start: Option<u64>,
    proc: &dyn ProcInfo,
    session_name: &dyn Fn(&str) -> Option<String>,
) -> CallerInfo {
    let name_of = |id: &str| session_name(id).unwrap_or_else(|| id.to_string());
    if let Some(id) = resolved {
        let label = name_of(&id);
        return CallerInfo::new(Some(id), label, peer_pid);
    }
    let Some(pid) = peer_pid else {
        return CallerInfo::new(None, "external", None);
    };
    if peer_is_unchanged(pid, recorded_start, proc) {
        let chain: Vec<u32> = std::iter::once(pid)
            .chain(proc.ancestors(pid, CHAIN_DEPTH))
            .collect();
        if let Some(id) = agents.ancestor_session(&chain) {
            let label = format!("unverified: {}", name_of(&id));
            return CallerInfo::new(Some(id), label, peer_pid);
        }
    }
    if peer_is_unchanged(pid, recorded_start, proc) && inside_nergal(agents, pid, proc) {
        return CallerInfo::new(None, unattributed_label(pid, proc), peer_pid);
    }
    CallerInfo::new(None, external_label(pid, recorded_start, proc), peer_pid)
}

/// The peer lives in Nergal's cgroup or on one of its PTYs, yet no live session shell is in
/// its chain: a process of an agent that detached itself. It must not pass as a terminal of the
/// user, whose name and path it controls.
fn inside_nergal(agents: &AgentRuntimeState, pid: u32, proc: &dyn ProcInfo) -> bool {
    if let (Some(ours), Some(theirs)) = (proc.cgroup(proc.own_pid()), proc.cgroup(pid))
        && ours == theirs
    {
        return true;
    }
    let Some(tty) = proc.tty_nr(pid).filter(|tty| *tty != 0) else {
        return false;
    };
    agents
        .shell_pids()
        .into_iter()
        .any(|shell| proc.tty_nr(shell) == Some(tty))
}

fn unattributed_label(pid: u32, proc: &dyn ProcInfo) -> String {
    let exe = proc
        .exe_path(pid)
        .or_else(|| proc.exe_name(pid))
        .unwrap_or_else(|| "?".to_string());
    let via = std::iter::once(pid)
        .chain(proc.ancestors(pid, CHAIN_DEPTH))
        .find_map(|candidate| {
            let path = proc
                .exe_path(candidate)
                .or_else(|| proc.exe_name(candidate))?;
            (proc.exe_name(candidate).as_deref() != Some("nergal")).then_some(path)
        });
    match via {
        Some(path) => format!("{UNATTRIBUTED_PREFIX}: {path} (pid {pid})"),
        None => format!("{UNATTRIBUTED_PREFIX}: {exe} (pid {pid})"),
    }
}

pub const UNATTRIBUTED_PREFIX: &str = "unattributed (inside Nergal)";

/// The process that ran `nergal ctl` was started by something that is no longer there: its own
/// parent is pid 1 or a systemd manager, the way a detached `setsid` leaves it.
pub fn is_orphan_chain(peer_pid: u32, proc: &dyn ProcInfo) -> bool {
    let Some(caller) = proc.parent(peer_pid) else {
        return false;
    };
    let Some(grandparent) = proc.parent(caller) else {
        return false;
    };
    grandparent <= 1 || proc.exe_name(grandparent).as_deref() == Some("systemd")
}

#[cfg(test)]
#[path = "caller_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "caller_peer_tests.rs"]
mod peer_tests;

#[cfg(test)]
#[path = "caller_inside_tests.rs"]
pub(crate) mod inside_tests;
