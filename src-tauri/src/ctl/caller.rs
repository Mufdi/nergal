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

pub fn external_label(
    _peer_pid: u32,
    _recorded_start: Option<u64>,
    _proc: &dyn ProcInfo,
) -> String {
    unimplemented!("agent-control-foundation 7.4: first non-nergal process in the chain")
}

pub fn classify_caller(
    _agents: &AgentRuntimeState,
    _resolved: Option<String>,
    _peer_pid: Option<u32>,
    _recorded_start: Option<u64>,
    _proc: &dyn ProcInfo,
    _session_name: &dyn Fn(&str) -> Option<String>,
) -> CallerInfo {
    unimplemented!("agent-control-foundation 7.4: session, unverified session or external")
}

#[cfg(test)]
#[path = "caller_tests.rs"]
mod tests;
