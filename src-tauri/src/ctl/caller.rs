use std::sync::Arc;

use crate::agents::state::AgentRuntimeState;
use crate::mcp::CallerInfo;

pub trait ProcInfo: Send + Sync {
    fn ancestors(&self, pid: u32, depth: usize) -> Vec<u32>;
    fn exe_name(&self, pid: u32) -> Option<String>;
    fn start_time(&self, pid: u32) -> Option<u64>;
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
    let exe = proc.exe_name(peer_pid).unwrap_or_else(|| "?".to_string());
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
    CallerInfo::new(None, external_label(pid, recorded_start, proc), peer_pid)
}

#[cfg(test)]
#[path = "caller_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "caller_peer_tests.rs"]
mod peer_tests;
