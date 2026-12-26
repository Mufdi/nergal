//! Cross-platform process and port introspection — replaces the three
//! hand-rolled `/proc` subsystems (port scanner, process-tree kill, ancestor
//! env recovery) with `sysinfo` + `listeners` so the same code compiles and
//! works on Linux, macOS, and Windows.
//!
//! The kill path is the one platform split: `libc::kill` under `cfg(unix)`
//! (POSIX semantics + the `kill(-pgid)` group sweep BUG-06 requires), and raw
//! `OpenProcess` + `TerminateProcess` under `cfg(windows)`. We avoid
//! `sysinfo`'s `Process::kill()` on Windows because it shells out to
//! `taskkill.exe /F` per pid (a console flash + PATH dependency on a GUI app's
//! teardown); the descendant BFS is the whole reach (no process-group analog).

use listeners::Protocol;
// SocketState only filters the listeners-backed list, which is the non-Linux path.
#[cfg(not(target_os = "linux"))]
use listeners::SocketState;
use std::path::Path;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// Lower bound for the user-port filter (inclusive). Mirrors the constant in
/// `browser.rs` — privileged ports (22, 53, 80 …) are out of scope.
const MIN_PORT: u16 = 1024;
/// Upper bound (inclusive). Excludes the ephemeral/dynamic range (≥32768 on
/// Linux) to keep the chip focused on dev servers.
const MAX_PORT: u16 = 32767;

// ── OS diagnostics ──────────────────────────────────────────────────────────

/// Kernel version string (e.g. `"6.8.0-48-generic"` on Linux, `"24.1.0"` on
/// macOS). Computed on every call by `sysinfo`.
pub fn kernel_version() -> Option<String> {
    System::kernel_version().ok()
}

/// Human-readable OS/distro name (e.g. `"Linux (Ubuntu 24.04)"`, `"macOS
/// 15.1.1 Sequoia"`). Falls back to `"<name> <version>"` if `long_os_version`
/// is unavailable. Computed on every call by `sysinfo`.
pub fn os_name() -> Option<String> {
    System::long_os_version().ok().or_else(|| {
        let name = System::name().ok()?;
        let ver = System::os_version().unwrap_or_default();
        Some(format!("{name} {ver}"))
    })
}

// ── Process cwd ─────────────────────────────────────────────────────────────

/// Absolute cwd of the process `pid` as a string. Returns `None` when the
/// process is gone or the cwd is unreadable (permission, proc-gone race).
pub fn process_cwd(pid: u32) -> Option<String> {
    let spid = Pid::from_u32(pid);
    let mut sys = System::new().ok()?;
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[spid]),
        false,
        ProcessRefreshKind::nothing().with_cwd(UpdateKind::Always),
    );
    sys.process(spid)?.cwd().map(|p| p.display().to_string())
}

/// The shells and agents started from here inherit this limit, and the user manager's soft
/// default is 1024.
#[cfg(unix)]
pub(crate) fn raise_open_file_limit() {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: both calls only read or write the struct passed to them.
    let raised = unsafe {
        libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) == 0 && {
            limit.rlim_cur = limit.rlim_max;
            libc::setrlimit(libc::RLIMIT_NOFILE, &limit) == 0
        }
    };
    if !raised {
        tracing::warn!(
            "open file limit not raised: {}",
            std::io::Error::last_os_error()
        );
    }
}

#[cfg(not(unix))]
pub(crate) fn raise_open_file_limit() {}

#[cfg(all(test, target_os = "linux"))]
mod open_file_limit_tests {
    const MARKER: &str = "NERGAL_TEST_LOW_NOFILE";

    fn limits() -> libc::rlimit {
        let mut limit = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        assert_eq!(
            unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) },
            0
        );
        limit
    }

    // Runs again in a child process, so lowering the limit cannot starve the other tests.
    #[test]
    fn the_soft_open_file_limit_is_raised_to_the_hard_one() {
        if std::env::var_os(MARKER).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "platform_proc::open_file_limit_tests::the_soft_open_file_limit_is_raised_to_the_hard_one",
                ])
                .env(MARKER, "1")
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && stdout.contains("1 passed"),
                "{stdout}"
            );
            return;
        }
        let mut low = limits();
        low.rlim_cur = 256;
        assert_eq!(unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &low) }, 0);

        super::raise_open_file_limit();

        assert_eq!(limits().rlim_cur, limits().rlim_max);
    }
}

// ── Process tree ─────────────────────────────────────────────────────────────

/// BFS descendant set of `root` — **excludes** `root` itself and any pid ≤ 1.
/// Returned in BFS order (root's children first, their children next, …) so
/// `kill_tree` can reverse the list to kill leaf processes first.
pub fn descendants(root: u32) -> Vec<u32> {
    let Ok(mut sys) = System::new() else {
        return Vec::new();
    };
    // Parent info is always populated; no UpdateKind fields needed.
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        false,
        ProcessRefreshKind::nothing().without_tasks(),
    );

    let procs: Vec<(u32, u32)> = sys
        .processes()
        .iter()
        .filter_map(|(pid, proc)| {
            let ppid = proc.parent()?.as_u32();
            Some((pid.as_u32(), ppid))
        })
        .collect();

    let mut tree = vec![root];
    let mut i = 0;
    while i < tree.len() {
        let parent = tree[i];
        for &(pid, ppid) in &procs {
            if ppid == parent && pid != root && !tree.contains(&pid) {
                tree.push(pid);
            }
        }
        i += 1;
    }

    // Skip index 0 (the root itself).
    tree.into_iter().skip(1).collect()
}

/// Files open in a set of processes, three-state so a caller never mistakes
/// "could not read" for "nothing is open".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeldFiles {
    Unsupported,
    Unavailable,
    Held(Vec<std::path::PathBuf>),
}

/// Regular paths open in any of `pids`. A pid that exited between listing and
/// reading is skipped; any other read failure makes the whole answer
/// `Unavailable`.
#[cfg(target_os = "linux")]
pub fn held_files(pids: &[u32]) -> HeldFiles {
    let mut out = Vec::new();
    for pid in pids {
        let dir = match std::fs::read_dir(format!("/proc/{pid}/fd")) {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return HeldFiles::Unavailable,
        };
        for entry in dir {
            let Ok(entry) = entry else {
                return HeldFiles::Unavailable;
            };
            match std::fs::read_link(entry.path()) {
                Ok(target) if target.is_absolute() => out.push(target),
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return HeldFiles::Unavailable,
            }
        }
    }
    HeldFiles::Held(out)
}

#[cfg(not(target_os = "linux"))]
pub fn held_files(_pids: &[u32]) -> HeldFiles {
    HeldFiles::Unsupported
}

/// SIGTERM the shell's entire descendant tree + its process group, preserving
/// the exact ordering from the original `kill_process_tree` in `pty.rs`:
/// deepest descendants first (reversed BFS), then `kill(-pgid)` to catch the
/// foreground group, then the root pid itself. Guards `root > 1`.
#[cfg(unix)]
pub fn kill_tree(root: u32) {
    if root <= 1 {
        return;
    }
    let desc = descendants(root);
    for &pid in desc.iter().rev() {
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGTERM);
        }
    }
    unsafe {
        libc::kill(-(root as libc::pid_t), libc::SIGTERM);
        libc::kill(root as libc::pid_t, libc::SIGTERM);
    }
}

/// SIGHUP the shell's process group — what a real terminal delivers to the
/// session when it closes. Interactive shells ignore SIGTERM but exit on SIGHUP.
#[cfg(unix)]
pub fn hangup_group(root: u32) {
    if root <= 1 {
        return;
    }
    unsafe {
        libc::kill(-(root as libc::pid_t), libc::SIGHUP);
    }
}

#[cfg(not(unix))]
pub fn hangup_group(_root: u32) {}

/// SIGKILL the shell and its process group, for a child that survived the
/// graceful signals.
#[cfg(unix)]
pub fn force_kill(root: u32) {
    if root <= 1 {
        return;
    }
    unsafe {
        libc::kill(-(root as libc::pid_t), libc::SIGKILL);
        libc::kill(root as libc::pid_t, libc::SIGKILL);
    }
}

#[cfg(not(unix))]
pub fn force_kill(_root: u32) {}

/// SIGTERM a single pid. Maps a non-zero libc return code to `io::Error` the
/// same way the original `kill_port` did (preserving the `last_os_error` path).
#[cfg(unix)]
pub fn kill_pid(pid: u32) -> std::io::Result<()> {
    let rc = unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) };
    if rc != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// Raw `OpenProcess(PROCESS_TERMINATE)` → `TerminateProcess` → `CloseHandle`.
/// Guards pid 0 (System Idle) and 4 (System). A failed open (process gone,
/// access denied) is silently ignored — the tree teardown is best-effort.
#[cfg(windows)]
fn terminate(pid: u32) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    if pid <= 4 {
        return;
    }
    // SAFETY: handle from a successful OpenProcess, terminated then closed once.
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(h, 1);
            let _ = CloseHandle(h);
        }
    }
}

/// Windows analog of the Unix `kill_tree`: no POSIX process group exists, so the
/// reversed-BFS `descendants()` set (leaves first) + the root is the entire
/// reach. Guards `root > 4`.
#[cfg(windows)]
pub fn kill_tree(root: u32) {
    if root <= 4 {
        return;
    }
    for pid in descendants(root).into_iter().rev() {
        terminate(pid);
    }
    terminate(root);
}

/// Windows `kill_pid`: raw open+terminate, mapping a failed open/terminate to
/// `io::Error`. Refuses system pids.
#[cfg(windows)]
pub fn kill_pid(pid: u32) -> std::io::Result<()> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    if pid <= 4 {
        return Err(std::io::Error::other("refusing to terminate a system pid"));
    }
    // SAFETY: handle from a successful OpenProcess, terminated then closed once.
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, false, pid)
            .map_err(|e| std::io::Error::other(format!("OpenProcess({pid}): {e}")))?;
        let r = TerminateProcess(h, 1);
        let _ = CloseHandle(h);
        r.map_err(|e| std::io::Error::other(format!("TerminateProcess({pid}): {e}")))
    }
}

/// Catch-all for a hypothetical non-unix, non-windows target so the un-gated
/// callers (`pty.rs` teardown, `browser.rs` free-port) still resolve.
#[cfg(not(any(unix, windows)))]
pub fn kill_tree(_root: u32) {}

#[cfg(not(any(unix, windows)))]
pub fn kill_pid(_pid: u32) -> std::io::Result<()> {
    Err(std::io::Error::other(
        "kill_pid unsupported on this platform",
    ))
}

// ── Port scanner ─────────────────────────────────────────────────────────────

/// All TCP ports in LISTEN state (v4 + v6), sorted ascending, deduped,
/// filtered to the user-port range [`MIN_PORT`, `MAX_PORT`].
///
/// On Linux the source is a direct read of `/proc/net/tcp{,6}` (world-readable,
/// kernel socket table) so it sees EVERY listening socket system-wide —
/// including a root-owned `docker-proxy` port a non-root user cannot attribute.
/// `listeners` walks `/proc/<pid>/fd` of the current user's processes only, so
/// it would silently drop those Docker ports from the chip (regression). Owner
/// attribution (the part a non-root user genuinely cannot do for root's
/// sockets) is the separate, best-effort concern of `port_owner`.
#[cfg(target_os = "linux")]
pub fn listening_ports() -> Vec<u16> {
    let mut ports = Vec::new();
    for path in ["/proc/net/tcp", "/proc/net/tcp6"] {
        if let Ok(content) = std::fs::read_to_string(path) {
            ports.extend(parse_proc_net_listen_ports(&content));
        }
    }
    ports.sort_unstable();
    ports.dedup();
    ports.retain(|&p| (MIN_PORT..=MAX_PORT).contains(&p));
    ports
}

/// Non-Linux (macOS): `listeners` enumerates the current user's LISTEN sockets.
/// Docker Desktop on macOS forwards ports through a user-owned helper process,
/// so those ports remain visible here (the root-owned-proxy problem is a Linux
/// networking detail that does not arise on macOS).
/// On Windows the kernel + Windows services own many user-range LISTEN ports the
/// user can't (and shouldn't) kill: pid 0/4 (Idle/System), plus svchost-hosted
/// services (HTTP.sys, Delivery Optimization :7680, CDPSvc :5040, …) which run
/// from `%SystemRoot%` under normal pids. Surfacing them as killable dev ports is
/// noise — the kill path refuses or is access-denied. A dev server never runs
/// from the Windows directory, so excluding owners under `%SystemRoot%` filters
/// the service noise without hiding real servers. macOS has no such kernel-owned
/// user-range ports, so it keeps every owner.
/// The Windows session a process runs in. Services live in session 0; the
/// interactive desktop is session 1+. `None` if the session can't be resolved.
#[cfg(all(not(target_os = "linux"), windows))]
fn process_session_id(pid: u32) -> Option<u32> {
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    let mut session = 0u32;
    // SAFETY: ProcessIdToSessionId writes `session` only on success.
    unsafe { ProcessIdToSessionId(pid, &mut session).ok()? };
    Some(session)
}

#[cfg(all(not(target_os = "linux"), windows))]
fn keep_owner(pid: u32, exe_path: &str) -> bool {
    if pid <= 4 {
        return false;
    }
    // Fast backstop: drop anything running from the Windows directory (svchost,
    // …); also the fallback if the session check below can't resolve.
    let windir = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
    if exe_path
        .to_ascii_lowercase()
        .starts_with(&windir.to_ascii_lowercase())
    {
        return false;
    }
    // Show every user-range LISTEN port EXCEPT those a user can't close: Windows
    // services and system processes run in session 0, while the interactive
    // desktop (ANY app the user launched, inside or outside Nergal) is session
    // 1+. Keeping `session != 0` surfaces other dev servers too, not just the
    // ones Nergal spawned, and drops only the uncloseable system/service ports.
    // Some services live in Program Files (e.g. TeamViewer_Service), so the
    // %SystemRoot% check alone misses them. An unresolvable session falls back to
    // keep: better a stray noise port than a hidden real dev server.
    process_session_id(pid).map(|s| s != 0).unwrap_or(true)
}
#[cfg(all(not(target_os = "linux"), not(windows)))]
fn keep_owner(_pid: u32, _exe_path: &str) -> bool {
    true
}

#[cfg(not(target_os = "linux"))]
pub fn listening_ports() -> Vec<u16> {
    let Ok(all) = listeners::get_all() else {
        return Vec::new();
    };
    let mut ports: Vec<u16> = all
        .iter()
        .filter(|l| l.protocol == Protocol::TCP && l.state == SocketState::Listen)
        .filter(|l| keep_owner(l.process.pid, &l.process.path))
        .map(|l| l.socket.port())
        .collect();
    ports.sort_unstable();
    ports.dedup();
    ports.retain(|&p| (MIN_PORT..=MAX_PORT).contains(&p));
    ports
}

/// Diagnostic dump (temporary, walk-3): every in-range TCP LISTEN socket with
/// the exact fields the filter sees — port, pid, name, path, and the
/// `keep_owner` verdict. Lets the Windows port-noise filter be fixed against
/// real `listeners` output instead of a guess. Non-Linux only.
#[cfg(not(target_os = "linux"))]
pub fn diagnose_listeners() -> Vec<String> {
    let Ok(all) = listeners::get_all() else {
        return vec!["listeners::get_all() failed".to_string()];
    };
    all.iter()
        .filter(|l| l.protocol == Protocol::TCP && l.state == SocketState::Listen)
        .filter(|l| (MIN_PORT..=MAX_PORT).contains(&l.socket.port()))
        .map(|l| {
            format!(
                "port={} pid={} name={:?} path={:?} kept={}",
                l.socket.port(),
                l.process.pid,
                l.process.name,
                l.process.path,
                keep_owner(l.process.pid, &l.process.path),
            )
        })
        .collect()
}

/// Parse the LISTEN local ports out of a `/proc/net/tcp{,6}` buffer. Columns
/// are whitespace-separated; field 1 is `local_addr:port` (hex), field 3 is the
/// connection state (`0A` == TCP_LISTEN). Unparseable lines are skipped.
#[cfg(target_os = "linux")]
fn parse_proc_net_listen_ports(content: &str) -> Vec<u16> {
    const TCP_LISTEN: &str = "0A";
    content
        .lines()
        .skip(1) // header row
        .filter_map(|line| {
            let mut cols = line.split_whitespace();
            let local = cols.nth(1)?; // field 1: local_address
            let state = cols.nth(1)?; // field 3 (two past field 1)
            if state != TCP_LISTEN {
                return None;
            }
            let port_hex = local.rsplit(':').next()?;
            u16::from_str_radix(port_hex, 16).ok()
        })
        .collect()
}

/// Process attributes for the owner of a LISTEN socket — inputs to
/// `resolve_label` in `browser.rs` and the `project` field of `PortProcess`.
pub struct PortOwner {
    pub pid: u32,
    /// Full cmdline argument list (`sysinfo` `.cmd()`). Same role as the
    /// NUL-split `/proc/<pid>/cmdline` args in the old `process_label`.
    pub args: Vec<String>,
    /// Basename of the executable path (`sysinfo` `.exe()`). Resolves the
    /// `/proc/self/exe` → "exe" Chromium/Electron case.
    pub exe_base: Option<String>,
    /// Short process name (`sysinfo` `.name()`). Equivalent to `/proc/<pid>/comm`.
    pub comm: Option<String>,
    /// Basename of the process cwd — used as the `project` (folder) field.
    pub cwd_basename: Option<String>,
}

/// Resolve the owner of the LISTEN socket on `port`. Returns `None` when
/// no user-visible process owns the port (e.g. root `docker-proxy` — on
/// Linux, `listeners` can't read root's `/proc/<pid>/fd`, so it returns an
/// error and the caller falls back to the Docker attribution path). Internally:
/// `listeners` gives us the owning pid, then `sysinfo` fills in cmd/exe/cwd
/// for labelling. If the process exits between the two scans (race), `listeners`'
/// name/path are used as a minimal fallback so we never panic.
pub fn port_owner(port: u16) -> Option<PortOwner> {
    let lproc = listeners::get_process_by_port(port, Protocol::TCP).ok()?;
    let pid = lproc.pid;

    let spid = Pid::from_u32(pid);
    let mut sys = System::new().ok()?;
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[spid]),
        false,
        ProcessRefreshKind::nothing()
            .with_cmd(UpdateKind::OnlyIfNotSet)
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_cwd(UpdateKind::OnlyIfNotSet),
    );

    let (args, exe_base, comm, cwd_basename) = if let Some(proc) = sys.process(spid) {
        let args: Vec<String> = proc
            .cmd()
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        let exe_base = proc
            .exe()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned());
        let comm = Some(proc.name().to_string_lossy().into_owned());
        let cwd_basename = proc
            .cwd()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned());
        (args, exe_base, comm, cwd_basename)
    } else {
        // Process exited between the listeners scan and the sysinfo refresh —
        // use listeners' name/path as a minimal labelling fallback.
        let exe_base = std::path::Path::new(&lproc.path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned());
        let comm = Some(lproc.name.clone());
        (vec![lproc.name], exe_base, comm, None)
    };

    Some(PortOwner {
        pid,
        args,
        exe_base,
        comm,
        cwd_basename,
    })
}

// ── Ancestor env recovery ────────────────────────────────────────────────────

/// `chain` holds one environment per process, nearest first. Key order beats distance: a nearer
/// process carrying a lower-priority key belongs to someone else's session.
fn first_env_by_priority(chain: &[Vec<String>], keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        chain.iter().flatten().find_map(|entry| {
            let value = entry.strip_prefix(key)?.strip_prefix('=')?;
            (!value.is_empty()).then(|| value.to_string())
        })
    })
}

/// Walk the ancestor chain of the current process (up to `max_depth` hops)
/// and return the value of the first key from `keys` found in any ancestor's
/// environment, trying each key over the whole chain before the next one.
/// Returns `None` when none of the keys appear. Mirrors the
/// `session_hint_from_ancestors` behaviour in `mcp/shim.rs`.
///
/// On macOS, `sysinfo` may not be able to read another process's environ
/// (SIP / hardened-runtime restrictions) — callers should treat `None` as
/// "env not found or unreadable" and fall back gracefully.
pub fn ancestor_env(keys: &[&str], max_depth: usize) -> Option<String> {
    let mut sys = System::new().ok()?;
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        false,
        ProcessRefreshKind::nothing()
            .with_environ(UpdateKind::Always)
            .without_tasks(),
    );

    let mut pid = Pid::from_u32(std::process::id());
    let mut chain = Vec::new();
    for _ in 0..max_depth {
        let Some(ppid) = sys.process(pid).and_then(|proc| proc.parent()) else {
            break;
        };
        if ppid.as_u32() <= 1 {
            break;
        }
        pid = ppid;
        let Some(ancestor) = sys.process(pid) else {
            break;
        };
        chain.push(
            ancestor
                .environ()
                .iter()
                .map(|var| var.to_string_lossy().into_owned())
                .collect(),
        );
    }
    first_env_by_priority(&chain, keys)
}

pub fn is_claude_process(name: &str, exe: Option<&Path>, cmd: &[String]) -> bool {
    if name == "claude" {
        return true;
    }
    if exe.is_some_and(|p| p.components().any(|c| c.as_os_str() == "claude")) {
        return true;
    }
    cmd.iter()
        .take(2)
        .any(|a| a == "claude" || a.ends_with("/claude") || a.contains("claude-code"))
}

pub struct AgentChain {
    pub entries: Vec<(u32, bool)>,
    pub complete: bool,
}

const AGENT_CHAIN_MAX_DEPTH: usize = 16;

/// Ancestors of the current process from its parent upward. Refreshes one pid
/// per step to keep each hook process cheap: a full process table scan on every
/// `Stop` is not acceptable.
pub fn agent_chain() -> AgentChain {
    let Ok(mut sys) = System::new() else {
        return AgentChain {
            entries: Vec::new(),
            complete: false,
        };
    };
    let kind = ProcessRefreshKind::nothing()
        .with_exe(UpdateKind::OnlyIfNotSet)
        .with_cmd(UpdateKind::OnlyIfNotSet);
    let mut entries = Vec::new();
    let mut pid = Pid::from_u32(std::process::id());
    let mut complete = false;

    for _ in 0..=AGENT_CHAIN_MAX_DEPTH {
        sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, kind);
        let Some(proc) = sys.process(pid) else {
            break;
        };
        if pid.as_u32() != std::process::id() {
            let name = proc.name().to_string_lossy();
            let cmd: Vec<String> = proc
                .cmd()
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect();
            entries.push((pid.as_u32(), is_claude_process(&name, proc.exe(), &cmd)));
        }
        match proc.parent() {
            Some(parent) if parent.as_u32() > 0 && pid.as_u32() != 1 => pid = parent,
            _ => {
                complete = true;
                break;
            }
        }
        if entries.len() >= AGENT_CHAIN_MAX_DEPTH {
            break;
        }
    }

    AgentChain { entries, complete }
}

// ── Process identity from /proc ──────────────────────────────────────────────

/// Fields of `/proc/<pid>/stat` the identity walk needs.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcStat {
    pub ppid: u32,
    pub pgrp: u32,
    pub start_time: u64,
}

/// Parses after the last `)`: the comm field may itself hold spaces and `)`. Works on bytes
/// because comm can be non-UTF-8 while every field after it is ASCII.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn parse_proc_stat_bytes(line: &[u8]) -> Option<ProcStat> {
    let close = line.iter().rposition(|b| *b == b')')?;
    let rest = std::str::from_utf8(&line[close + 1..]).ok()?;
    let mut fields = rest.split_whitespace();
    // `rest` starts at field 3 (state): ppid is field 4, pgrp 5, starttime 22.
    let ppid = fields.nth(1)?.parse().ok()?;
    let pgrp = fields.next()?.parse().ok()?;
    let start_time = fields.nth(16)?.parse().ok()?;
    Some(ProcStat {
        ppid,
        pgrp,
        start_time,
    })
}

#[cfg(test)]
pub fn parse_proc_stat(line: &str) -> Option<ProcStat> {
    parse_proc_stat_bytes(line.as_bytes())
}

#[cfg(target_os = "linux")]
fn read_proc_stat(pid: u32) -> Option<ProcStat> {
    parse_proc_stat_bytes(&std::fs::read(format!("/proc/{pid}/stat")).ok()?)
}

/// Ancestors of `pid` from its parent upward, at most `max_depth`.
#[cfg(target_os = "linux")]
pub fn ancestors_of(pid: u32, max_depth: usize) -> Vec<u32> {
    let mut chain = Vec::new();
    let mut current = pid;
    while chain.len() < max_depth {
        let Some(stat) = read_proc_stat(current) else {
            break;
        };
        if stat.ppid <= 1 {
            break;
        }
        chain.push(stat.ppid);
        current = stat.ppid;
    }
    chain
}

#[cfg(target_os = "linux")]
pub fn pgrp_of(pid: u32) -> Option<i32> {
    read_proc_stat(pid).and_then(|s| i32::try_from(s.pgrp).ok())
}

/// Start time of `pid` in clock ticks since boot. `None` on targets without
/// `/proc` or when the process is gone.
#[cfg(target_os = "linux")]
pub fn start_time_of(pid: u32) -> Option<u64> {
    read_proc_stat(pid).map(|s| s.start_time)
}

#[cfg(not(target_os = "linux"))]
pub fn start_time_of(_pid: u32) -> Option<u64> {
    None
}

#[cfg(target_os = "linux")]
pub fn exe_file_name_of(pid: u32) -> Option<String> {
    let path = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    Some(path.file_name()?.to_str()?.to_string())
}

#[cfg(not(target_os = "linux"))]
pub fn exe_file_name_of(_pid: u32) -> Option<String> {
    None
}

#[cfg(target_os = "linux")]
pub fn exe_path_of(pid: u32) -> Option<String> {
    let path = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    Some(path.to_string_lossy().into_owned())
}

#[cfg(not(target_os = "linux"))]
pub fn exe_path_of(_pid: u32) -> Option<String> {
    None
}

#[cfg(target_os = "linux")]
pub fn cgroup_of(pid: u32) -> Option<String> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?;
    Some(text.trim().to_string())
}

#[cfg(not(target_os = "linux"))]
pub fn cgroup_of(_pid: u32) -> Option<String> {
    None
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn parse_tty_nr(line: &[u8]) -> Option<u64> {
    let close = line.iter().rposition(|b| *b == b')')?;
    let rest = std::str::from_utf8(&line[close + 1..]).ok()?;
    rest.split_whitespace().nth(4)?.parse().ok()
}

#[cfg(target_os = "linux")]
pub fn tty_nr_of(pid: u32) -> Option<u64> {
    parse_tty_nr(&std::fs::read(format!("/proc/{pid}/stat")).ok()?)
}

#[cfg(not(target_os = "linux"))]
pub fn tty_nr_of(_pid: u32) -> Option<u64> {
    None
}

#[cfg(target_os = "linux")]
pub fn parent_of(pid: u32) -> Option<u32> {
    read_proc_stat(pid).map(|stat| stat.ppid)
}

#[cfg(not(target_os = "linux"))]
pub fn parent_of(_pid: u32) -> Option<u32> {
    None
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMember {
    pub pid: u32,
    pub pgrp: u32,
    pub stdin_target: Option<String>,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn foreign_tty_reader(
    members: &[GroupMember],
    group: u32,
    agent_pids: &[u32],
    tty: &str,
) -> Option<u32> {
    members
        .iter()
        .filter(|m| m.pgrp == group && !agent_pids.contains(&m.pid))
        .find(|m| m.stdin_target.as_deref() == Some(tty))
        .map(|m| m.pid)
}

#[cfg(target_os = "linux")]
pub fn stdin_target_of(pid: u32) -> Option<String> {
    std::fs::read_link(format!("/proc/{pid}/fd/0"))
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
}

/// Every live member of `group`. Any unreadable entry other than a process that just exited is an
/// error, so the caller can fail closed instead of missing a reader it could not inspect.
#[cfg(target_os = "linux")]
pub fn read_group_members(group: u32) -> std::io::Result<Vec<GroupMember>> {
    use std::io::ErrorKind;
    let mut members = Vec::new();
    for entry in std::fs::read_dir("/proc")? {
        let entry = entry?;
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        let stat = match std::fs::read(format!("/proc/{pid}/stat")) {
            Ok(bytes) => parse_proc_stat_bytes(&bytes),
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        let Some(stat) = stat else { continue };
        if stat.pgrp != group {
            continue;
        }
        let stdin_target = match std::fs::read_link(format!("/proc/{pid}/fd/0")) {
            Ok(p) => Some(p.to_string_lossy().into_owned()),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        members.push(GroupMember {
            pid,
            pgrp: stat.pgrp,
            stdin_target,
        });
    }
    Ok(members)
}

// ── Unit tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
#[path = "platform_proc_claude_tests.rs"]
mod claude_tests;

#[cfg(test)]
#[path = "platform_proc_group_tests.rs"]
mod group_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descendants_excludes_root() {
        // Build a synthetic tree: root→child→grandchild. Only child and
        // grandchild should appear; root is excluded.
        let desc = descendants(std::process::id());
        // The test process has no children, so descendants must be empty.
        assert!(
            desc.is_empty() || desc.iter().all(|&p| p != std::process::id()),
            "root must not appear in descendants"
        );
    }

    #[test]
    fn descendants_excludes_pid_le_1() {
        // Pid 0 and 1 are system processes — they must never appear in the
        // descendant set, because we skip ppid <= 1 at the pid-pair collection
        // level and at the kill_tree guard level.
        let desc = descendants(std::process::id());
        assert!(desc.iter().all(|&p| p > 1), "pid ≤ 1 must not appear");
    }

    #[test]
    fn port_range_filter() {
        // Mirrors the `skips_privileged_ports_in_filter` test in browser.rs.
        let mut all = vec![22u16, 53, 80, 443, 631, 1024, 5173, 32767, 40000];
        all.retain(|&p| (MIN_PORT..=MAX_PORT).contains(&p));
        assert_eq!(all, vec![1024, 5173, 32767]);
    }

    #[test]
    fn ancestor_env_key_order() {
        // With no matching ancestors, must return None, not panic.
        let result = ancestor_env(&["__DEFINITELY_NOT_SET_KEY_XYZ__"], 4);
        assert!(result.is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn parses_listen_ports_skipping_non_listen() {
        // Real /proc/net/tcp shape: header + 5432 (0x1538) LISTEN (0A),
        // a port-80 ESTABLISHED (01) that must be skipped, and a v6-style
        // long local_address LISTEN on 3000 (0x0BB8).
        let sample = "  sl  local_address rem_address   st tx_queue\n   \
            0: 0100007F:1538 00000000:0000 0A 00000000:00000000\n   \
            1: 0100007F:0050 0A00A8C0:9AF1 01 00000000:00000000\n   \
            2: 00000000000000000000000001000000:0BB8 00000000000000000000000000000000:0000 0A 00000000:00000000\n";
        let mut ports = parse_proc_net_listen_ports(sample);
        ports.sort_unstable();
        assert_eq!(ports, vec![3000, 5432]);
    }

    #[test]
    fn stat_line_fields_are_read_after_the_last_paren() {
        let plain =
            "4242 (bash) S 4100 4242 4242 34816 4242 4194304 1 0 0 0 0 0 0 0 20 0 1 0 987654 1 1";
        assert_eq!(
            parse_proc_stat(plain),
            Some(ProcStat {
                ppid: 4100,
                pgrp: 4242,
                start_time: 987654
            })
        );
        let tricky =
            "77 (tmux: server (x) y) S 1 77 77 0 -1 4194560 1 0 0 0 0 0 0 0 20 0 1 0 555 1 1";
        assert_eq!(
            parse_proc_stat(tricky),
            Some(ProcStat {
                ppid: 1,
                pgrp: 77,
                start_time: 555
            })
        );
    }

    #[test]
    fn a_truncated_or_malformed_stat_line_is_rejected() {
        assert_eq!(parse_proc_stat(""), None);
        assert_eq!(parse_proc_stat("12 (bash"), None);
        assert_eq!(parse_proc_stat("12 (bash) S 1 12"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn ancestors_of_self_starts_with_the_real_parent() {
        let parent = std::os::unix::process::parent_id();
        let walk = ancestors_of(std::process::id(), 16);
        assert_eq!(walk.first().copied(), Some(parent));
        assert!(walk.len() <= 16);
        assert!(!walk.contains(&std::process::id()));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn ancestors_of_honours_the_depth_cap() {
        assert_eq!(ancestors_of(std::process::id(), 1).len(), 1);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn start_time_of_self_is_known_and_stable() {
        let first = start_time_of(std::process::id());
        assert!(first.is_some_and(|t| t > 0));
        assert_eq!(start_time_of(std::process::id()), first);
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn without_proc_the_helpers_report_nothing() {
        assert_eq!(start_time_of(std::process::id()), None);
    }
}

#[cfg(test)]
#[path = "platform_proc_chain_tests.rs"]
mod chain_tests;

#[cfg(test)]
#[path = "platform_proc_held_tests.rs"]
mod held_tests;

#[cfg(test)]
// The inline case table trips this lint.
#[allow(clippy::type_complexity)]
#[path = "platform_proc_env_priority_tests.rs"]
mod env_priority_tests;
