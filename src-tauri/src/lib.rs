pub mod agent_skill;
pub mod agents;
mod atomic_write;
mod browser;
pub mod browser_agent;
mod browser_webview;
pub mod cli;
pub mod clickup;
mod commands;
pub mod config;
pub mod ctl;
mod db;
mod feeds;
mod fs_guard;
pub mod hooks;
mod http_client;
mod launcher_env;
pub mod linear;
mod main_frame_guard;
pub mod mcp;
mod migrate_legacy;
mod models;
mod notify;
pub mod obsidian;
mod openspec;
#[cfg(unix)]
mod plan_fifo;
mod plan_state;
pub mod platform;
mod platform_proc;
mod platform_spawn;
mod pty;
mod recovery;
pub mod scratchpad;
mod search;
mod secret_store;
pub mod setup;
mod shutdown;
mod tasks;
mod terminal;
mod tracker_shared;
#[cfg(any(target_os = "linux", test))]
mod ui_reload;
mod updater;
mod worktree;

#[cfg(all(test, target_os = "linux"))]
mod log_owner_tests;

#[cfg(test)]
mod csp_tests;

#[cfg(test)]
mod lib_ctl_tests;

#[cfg(test)]
mod capabilities_tests;

use agents::claude_code::plan::{PlanWatcher, SharedPlanWatcher};
use agents::claude_code::transcript::TranscriptWatcher;
use agents::state::AgentRuntimeState;
use config::Config;
use db::Database;
use hooks::server::start_hook_server;
use plan_state::PlanStateManager;
use pty::PtyManager;
use scratchpad::commands::ScratchpadState;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};
use tauri_plugin_deep_link::DeepLinkExt;

#[derive(Default)]
pub struct PendingDeepLinks(pub Mutex<Vec<String>>);

type LogGuard = Arc<Mutex<Option<std::fs::File>>>;

struct LogOwner {
    _guard: LogGuard,
}

#[cfg(target_os = "linux")]
fn log_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("nergal")
}

/// One non-blocking attempt at the exclusive log lock. A plain `std::fs::File` is close-on-exec,
/// so PTY children and the detached post-session runner never inherit the lock.
#[cfg(target_os = "linux")]
fn try_lock_log(dir: &std::path::Path) -> Option<std::fs::File> {
    use std::os::unix::io::AsRawFd;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("nergal.log.lock"))
        .ok()?;
    // SAFETY: flock on an fd owned by `file`, which stays open for the call.
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    (rc == 0).then_some(file)
}

#[cfg(target_os = "linux")]
fn retry_lock_log(dir: &std::path::Path, timeout: std::time::Duration) -> Option<std::fs::File> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        if let Some(file) = try_lock_log(dir) {
            return Some(file);
        }
        if std::time::Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[cfg(target_os = "linux")]
fn rotate_log(dir: &std::path::Path) {
    if let Err(e) = std::fs::rename(dir.join("nergal.log"), dir.join("nergal.log.1"))
        && e.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!("nergal: cannot rotate log: {e}");
    }
}

#[cfg(target_os = "linux")]
fn redirect_stdio_to_log(dir: &std::path::Path) {
    let log_path = dir.join("nergal.log");
    let file = match std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&log_path)
    {
        Ok(f) => f,
        Err(e) => {
            eprintln!("nergal: cannot open log {}: {e}", log_path.display());
            return;
        }
    };
    use std::os::unix::io::AsRawFd;
    let fd = file.as_raw_fd();
    // SAFETY: dup2 with a valid open fd. It can run after other threads exist (setup retry);
    // dup2 replaces the target fd atomically, so a concurrent write lands in either target.
    unsafe {
        if libc::dup2(fd, libc::STDOUT_FILENO) < 0 {
            eprintln!(
                "nergal: dup2 stdout failed: {}",
                std::io::Error::last_os_error()
            );
        }
        if libc::dup2(fd, libc::STDERR_FILENO) < 0 {
            eprintln!(
                "nergal: dup2 stderr failed: {}",
                std::io::Error::last_os_error()
            );
        }
    }
    // `file` drops here, closing the original fd. The duplicated 1/2 keep
    // the underlying open file description alive.
}

/// When launched under systemd (gnome-shell Activities, .desktop entries on
/// kernel 6.8.0-117+), stdout/stderr are a journald pipe (`JOURNAL_STREAM`
/// env set). `tracing_subscriber` INFO output + WebKitGTK's stderr noise
/// saturates the pipe; the resulting `write()` backpressure stalls the main
/// thread before the frontend reaches `getCurrentWindow().show()`, leaving
/// a 10x10 invisible ghost window. Mitigation: divert fd 1/2 to a regular
/// file. No-op when launched from a terminal (no `JOURNAL_STREAM`).
///
/// Only the process holding the log lock rotates and redirects. Returns `true` when the
/// lock was denied, so the primary instance can retry from `setup`.
#[cfg(target_os = "linux")]
fn redirect_journald_stdio_to_logfile(guard: &LogGuard) -> bool {
    if std::env::var_os("JOURNAL_STREAM").is_none() {
        return false;
    }
    let dir = log_dir();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("nergal: log dir {} unavailable: {e}", dir.display());
        return false;
    }
    let Some(lock) = try_lock_log(&dir) else {
        return true;
    };
    rotate_log(&dir);
    redirect_stdio_to_log(&dir);
    if let Ok(mut slot) = guard.lock() {
        *slot = Some(lock);
    }
    false
}

/// In-app relaunch starts the child before the parent exits, so the parent still holds the lock.
#[cfg(target_os = "linux")]
fn retry_log_redirect_in_background(guard: LogGuard) {
    let spawned = std::thread::Builder::new()
        .name("log-owner-retry".into())
        .spawn(move || {
            let dir = log_dir();
            let Some(lock) = retry_lock_log(&dir, std::time::Duration::from_secs(3)) else {
                return;
            };
            rotate_log(&dir);
            redirect_stdio_to_log(&dir);
            if let Ok(mut slot) = guard.lock() {
                *slot = Some(lock);
            }
        });
    if let Err(e) = spawned {
        eprintln!("nergal: cannot start log retry thread: {e}");
    }
}

#[cfg(not(target_os = "linux"))]
fn redirect_journald_stdio_to_logfile(_guard: &LogGuard) -> bool {
    false
}

#[cfg(not(target_os = "linux"))]
fn retry_log_redirect_in_background(_guard: LogGuard) {}

/// Shared on-disk log location: `<cache>/nergal/nergal.log`. On Windows
/// `dirs::cache_dir()` is `%LOCALAPPDATA%`, matching what the in-app diagnostics
/// + "open log file" action read.
#[cfg(windows)]
fn log_file_path() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("nergal")
        .join("nergal.log")
}

/// Windows GUI processes have no console, so `tracing`'s default stderr writer is
/// discarded and `nergal.log` never exists — leaving the diagnostics panel blind.
/// Open the log file so it can back the `fmt` writer (parity with the Linux
/// journald redirect). Returns `None` if the path can't be created.
#[cfg(windows)]
fn open_windows_log_file() -> Option<std::fs::File> {
    let log_path = log_file_path();
    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent).ok()?;
    }
    std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&log_path)
        .ok()
}

/// File written to `~/.nergal-active` while the app is running, so the
/// `nergal-conditional.sh` hook wrapper can detect whether forwarding
/// hook events to `nergal hook ...` is worth doing. Removed on Drop.
///
/// Written only once armed from Tauri `setup`: a second launch is killed by the
/// single-instance plugin before `setup` runs (via `process::exit`, skipping
/// Drop), so writing earlier left the sentinel pointing at its dead PID and the
/// conditional hooks went silent (BUG-39).
struct SentinelGuard {
    path: PathBuf,
    armed: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

#[derive(Clone)]
struct SentinelArm {
    path: PathBuf,
    armed: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl SentinelGuard {
    fn new() -> Self {
        Self::at(
            dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("/tmp"))
                .join(".nergal-active"),
        )
    }

    fn at(path: PathBuf) -> Self {
        Self {
            path,
            armed: Default::default(),
        }
    }

    fn arm_handle(&self) -> SentinelArm {
        SentinelArm {
            path: self.path.clone(),
            armed: self.armed.clone(),
        }
    }
}

impl SentinelArm {
    fn arm(&self) {
        if let Err(e) = std::fs::write(&self.path, std::process::id().to_string()) {
            tracing::warn!("failed to write sentinel {}: {e}", self.path.display());
            return;
        }
        self.armed.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

impl Drop for SentinelGuard {
    fn drop(&mut self) {
        if self.armed.load(std::sync::atomic::Ordering::SeqCst) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Linux desktop launchers hand us a minimal PATH (no nvm, no `~/.opencode/bin`),
/// so `which::which("pi"|"opencode")` fails, the registry reports only Claude
/// Code as installed, and the agent picker silently auto-resolves to CC.
fn augment_path_from_user_shell() {
    #[cfg(target_os = "linux")]
    {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        // `-l -i -c` is required: many users only export PATH from interactive
        // rc files (`.zshrc`, `.bashrc`), not from login profiles.
        let output = match std::process::Command::new(&shell)
            .args(["-l", "-i", "-c", "printf %s \"$PATH\""])
            .output()
        {
            Ok(o) if o.status.success() => o,
            Ok(o) => {
                tracing::debug!(
                    "shell PATH probe exited with {:?}, skipping augment",
                    o.status.code()
                );
                return;
            }
            Err(e) => {
                tracing::debug!("shell PATH probe failed ({e}), skipping augment");
                return;
            }
        };
        let shell_path = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if shell_path.is_empty() {
            return;
        }

        let current = std::env::var("PATH").unwrap_or_default();
        let current_set: std::collections::HashSet<&str> = current.split(':').collect();
        let mut additions: Vec<&str> = Vec::new();
        for entry in shell_path.split(':') {
            if !entry.is_empty() && !current_set.contains(entry) {
                additions.push(entry);
            }
        }
        if additions.is_empty() {
            return;
        }
        let merged = if current.is_empty() {
            additions.join(":")
        } else {
            format!("{}:{}", additions.join(":"), current)
        };
        // SAFETY: called once, single-threaded, before any tokio runtime or
        // child spawn — no other thread can be reading PATH concurrently.
        unsafe {
            std::env::set_var("PATH", &merged);
        }
        tracing::info!(
            "PATH augmented with {} entries from {}",
            additions.len(),
            shell
        );
    }
}

const CLOSE_WATCHDOG: std::time::Duration = std::time::Duration::from_secs(8);

pub fn run() {
    launcher_env::clear();
    let log_guard: LogGuard = Arc::new(Mutex::new(None));
    let log_lock_denied = redirect_journald_stdio_to_logfile(&log_guard);
    let sentinel = SentinelGuard::new();
    let sentinel_arm = sentinel.arm_handle();
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    #[cfg(windows)]
    match open_windows_log_file() {
        Some(file) => tracing_subscriber::fmt()
            .with_env_filter(env_filter)
            .with_ansi(false)
            .with_writer(Mutex::new(file))
            .init(),
        None => tracing_subscriber::fmt().with_env_filter(env_filter).init(),
    }
    #[cfg(not(windows))]
    tracing_subscriber::fmt().with_env_filter(env_filter).init();

    platform_proc::raise_open_file_limit();

    // Rename any legacy `cluihud` machine-local state to `nergal` before config
    // and DB load read the new paths. Idempotent + non-destructive (see module).
    migrate_legacy::run();

    augment_path_from_user_shell();

    let config = Config::load();

    let db: db::SharedDb = std::sync::Arc::new(std::sync::Mutex::new(
        Database::open().expect("failed to open database"),
    ));

    let plan_state: plan_state::SharedPlanState = std::sync::Arc::new(std::sync::Mutex::new(
        PlanStateManager::new(dirs::home_dir().unwrap_or_default().join(".claude/plans")),
    ));

    let agent_state = AgentRuntimeState::bootstrap()
        .expect("failed to bootstrap agent runtime state with default registrations");

    // Agent-spawned-worktree gate: shared between the MCP daemon (the request
    // tools) and the Tauri gate commands (the human approval path).
    let worktree_gate = crate::mcp::worktree_sessions::WorktreeGateState::default();
    let ctl_bridge: std::sync::Arc<crate::ctl::bridge::CtlBridge> = std::sync::Arc::default();

    // Take the EventSink receiver from the bootstrap'd runtime state — the
    // consumer task is spawned from the Tauri setup callback below where
    // AppHandle is available.
    let agent_event_rx = agent_state
        .take_event_receiver()
        .expect("event receiver must be available exactly once at startup");

    let scratchpad_root = config
        .scratchpad_path
        .clone()
        .unwrap_or_else(scratchpad::default_scratchpad_dir);
    if let Err(e) = scratchpad::ensure_dir(&scratchpad_root) {
        tracing::warn!("scratchpad ensure_dir failed: {e}");
    }
    if let Err(e) = scratchpad::cleanup_orphan_tmps(&scratchpad_root) {
        tracing::warn!("scratchpad cleanup_orphan_tmps failed: {e}");
    }
    match scratchpad::purge::purge_trash(&scratchpad_root) {
        Ok(0) => {}
        Ok(n) => tracing::info!("scratchpad purge: removed {n} expired notes"),
        Err(e) => tracing::warn!("scratchpad purge failed: {e}"),
    }

    // Startup reconciliation: clean up sessions with missing worktree paths
    let demoted_worktrees = reconcile_shared_worktrees(&db);

    // Probe bg-spawn capability + drain markers a previous crash/exit left
    // behind. The report drives the recovery/failure toasts emitted from setup
    // once the frontend has mounted its listeners. Passes the Arc, not a
    // locked guard — startup_recover locks per-marker internally, and holding
    // a guard here would deadlock on the first re-lock (std Mutex is
    // non-reentrant).
    let startup_report = crate::obsidian::post_session::startup_recover(&db, 10 * 60 * 1000);
    if startup_report.recovered > 0 {
        tracing::info!(
            "post-session: recovered {} stale marker(s)",
            startup_report.recovered
        );
    }

    tauri::Builder::default()
        .on_window_event(|window, event| {
            // App closing with sessions still open → snapshot them before exit.
            // Detached + non-blocking so the window closes immediately.
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                let app = window.app_handle();
                shutdown_cleanup(app);

                // The JS close listener (BUG-28 delete flush) makes Tauri route
                // the close through the webview, so a frozen renderer swallows
                // it and the window never dies (BUG-38). Force it once the JS
                // side has had its full flush cap (5s) plus slack.
                let window = window.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(CLOSE_WATCHDOG);
                    let _ = window.destroy();
                });
            }
        })
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
                // Mutter ignora set_focus por focus-stealing prevention; el
                // attention hint hace pulsar el taskbar como fallback.
                let _ = window.request_user_attention(Some(tauri::UserAttentionType::Critical));
            }
        }))
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(main_frame_guard::init())
        .manage(PtyManager::new())
        .manage(crate::ctl::commands::integrations::restart::RestartReady::default())
        .manage(db.clone())
        .manage(plan_state.clone())
        .manage(agent_state.clone())
        .manage(worktree_gate.clone())
        .manage(Arc::new(browser_webview::registry::BrowserWebviewRegistry::new()))
        .manage(ScratchpadState::new(scratchpad_root.clone()))
        .manage(crate::obsidian::templates_watcher::TemplatesWatcherState::new())
        .manage(crate::obsidian::pinned_notes_watcher::PinnedNotesWatcherState::new())
        .manage(clickup::poller::ClickUpSyncState::default())
        .manage(linear::LinearSyncState::default())
        .manage(clickup::writeback::WritebackRegistry::default())
        .manage(clickup::closure::ClosureTokenStore::default())
        .manage(linear::writeback::WritebackRegistry::default())
        .manage(linear::closure::GatedTokenStore::default())
        .manage(PendingDeepLinks::default())
        .manage(ctl_bridge.clone())
        .manage(ReconciledWorktrees(Mutex::new(demoted_worktrees)))
        .on_page_load(|webview, payload| {
            if webview.label() == "main"
                && matches!(payload.event(), tauri::webview::PageLoadEvent::Started)
                && let Some(bridge) = webview.try_state::<std::sync::Arc<crate::ctl::bridge::CtlBridge>>()
            {
                bridge.reset();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::ctl_respond,
            commands::ctl_frontend_ready,
            commands::restart_ready,
            commands::agent_control_set,
            commands::install_guide_skill,
            commands::agent_activity_list,
            commands::list_published_artifacts,
            commands::read_published_artifact,
            commands::get_config_snapshot,
            // PTY commands
            pty::start_claude_session,
            pty::kill_session_pty,
            pty::spawn_aux_shell,
            pty::kill_aux_shell,
            pty::list_aux_shells,
            pty::write_to_session_pty,
            pty::queue_session_prompt,
            pty::resize_session_terminal,
            pty::terminal_input,
            pty::terminal_attach,
            pty::terminal_image,
            pty::set_terminal_default_colors,
            pty::terminal_scroll,
            pty::terminal_scroll_to_bottom,
            pty::terminal_search,
            pty::terminal_scroll_to_row,
            pty::terminal_mouse_button,
            pty::terminal_focus,
            pty::terminal_paste,
            pty::deliver_prompt_to_session,
            pty::terminal_clipboard_write,
            // Config commands
            commands::get_config,
            commands::save_config,
            mcp::mcp_set_enabled,
            mcp::summary::summary_get_settings,
            mcp::summary::summary_set_settings,
            mcp::summary::summary_set_project_disabled,
            mcp::summary::set_summary_api_key,
            mcp::summary::clear_summary_api_key,
            mcp::summary::has_summary_api_key,
            mcp::messaging::cross_session_set_enabled,
            mcp::messaging::cross_session_list_threads,
            mcp::messaging::cross_session_thread_messages,
            mcp::messaging::cross_session_mark_seen,
            mcp::messaging::cross_session_unread_counts,
            mcp::messaging::cross_session_conversations,
            mcp::messaging::cross_session_clear_conversations,
            mcp::messaging::cross_session_conversation_messages,
            mcp::messaging::cross_session_mark_conversation_seen,
            mcp::messaging::cross_session_live_sessions,
            mcp::worktree_sessions::agent_worktrees_set_enabled,
            mcp::worktree_sessions::list_worktree_requests,
            mcp::worktree_sessions::approve_worktree_request,
            mcp::worktree_sessions::deny_worktree_request,
            commands::validate_path,
            // Task commands
            commands::get_tasks,
            commands::clear_completed_tasks,
            commands::delete_task,
            commands::delete_all_tasks,
            // Plan commands
            commands::get_plan,
            commands::save_plan,
            commands::diff_plan,
            commands::approve_plan,
            commands::reject_plan,
            commands::submit_plan_decision,
            commands::list_session_plans,
            commands::get_session_plan_capability,
            commands::load_plan,
            // Annotation commands
            commands::save_annotation,
            commands::get_annotations,
            commands::delete_annotation,
            commands::clear_annotations,
            commands::set_pending_annotations,
            commands::save_spec_annotation,
            commands::get_spec_annotations,
            commands::delete_spec_annotation,
            commands::clear_spec_annotations,
            commands::count_spec_annotations_by_prefix,
            // Setup command
            commands::send_notification,
            commands::set_notification_level,
            commands::setup_hooks,
            commands::setup_hooks_status,
            commands::setup_codex_hooks_status,
            commands::setup_codex_hooks,
            // Cost command
            commands::get_cost,
            // Workspace commands
            commands::create_workspace,
            commands::probe_workspace_path,
            commands::resolve_repo_root,
            commands::get_workspaces,
            commands::workspace_delete::delete_workspace,
            commands::workspace_delete::workspace_delete_preview,
            commands::workspace_archive::archive_workspace,
            commands::workspace_archive::restore_workspace,
            commands::workspace_archive::get_archived_workspaces,
            commands::reorder_workspaces,
            commands::get_session_layout,
            commands::save_session_layout,
            // Session commands
            commands::create_session,
            commands::delete_session,
            take_reconciled_worktrees,
            commands::rename_session,
            commands::list_branches,
            commands::list_prs,
            commands::get_pr_diff,
            commands::get_pr_checks,
            commands::gh_pr_merge,
            commands::merge_session,
            commands::cleanup_merged_session,
            commands::get_transcript,
            commands::check_session_has_commits,
            commands::get_session_git_info,
            commands::get_file_diff,
            commands::list_openspec_changes,
            commands::read_openspec_artifact,
            commands::write_openspec_artifact,
            commands::get_workspace_openspec_dir,
            commands::set_workspace_openspec_dir,
            commands::get_workspace_plans_dir,
            commands::set_workspace_plans_dir,
            commands::get_workspace_env_shell_suggestions,
            commands::set_workspace_env_shell_suggestions,
            commands::update_session_env_shells,
            commands::watch_openspec_for_session,
            commands::detect_editors,
            commands::open_in_editor,
            feeds::get_provider_status_detail,
            commands::get_git_status,
            commands::init_git_repo,
            commands::git_rename_branch,
            commands::git_stage_file,
            commands::git_unstage_file,
            commands::git_stage_all,
            commands::git_unstage_all,
            commands::git_commit,
            commands::git_stash_list,
            commands::git_stash_create,
            commands::git_stash_apply,
            commands::git_stash_pop,
            commands::git_stash_drop,
            commands::git_stash_show,
            commands::git_stash_branch,
            commands::get_recent_commits,
            commands::get_pr_status,
            commands::create_pr,
            commands::git_push,
            commands::git_ship,
            commands::get_pr_preview_data,
            commands::poll_pr_checks,
            commands::gh_available,
            commands::get_conflicted_files,
            commands::get_file_conflict_versions,
            commands::save_conflict_resolution,
            commands::enqueue_conflict_context,
            commands::build_conflict_prompt,
            commands::pull_target_into_session,
            commands::complete_pending_merge,
            commands::has_pending_merge,
            commands::enable_pr_auto_merge,
            commands::get_session_changed_files,
            commands::list_local_branches,
            commands::get_branch_commits,
            commands::get_scoped_commit_files,
            commands::get_commit_file_diff,
            commands::open_branch_session,
            commands::delete_local_branch,
            commands::open_pr_branch_session,
            commands::list_directory,
            commands::resolve_terminal_path,
            commands::search_files,
            commands::read_file_content,
            commands::write_file_content,
            commands::save_file_if_unchanged,
            commands::file_save_target,
            recovery::write_recovery_copy,
            recovery::take_recovery_notices,
            recovery::open_recovery_folder,
            commands::list_available_agents,
            commands::refresh_agents,
            commands::resolve_default_agent,
            commands::apply_theme_to_agents,
            commands::get_obsidian_config,
            commands::save_obsidian_config,
            commands::obsidian_enabled,
            commands::obsidian_open_uri,
            commands::obsidian_build_uri,
            commands::obsidian_pre_bootstrap,
            commands::obsidian_create_project_note,
            commands::obsidian_watch_templates,
            commands::obsidian_quick_capture,
            commands::pin_vault_note,
            commands::unpin_vault_note,
            commands::list_pinned_notes,
            commands::list_workspace_default_pins,
            commands::get_context_injection_tier,
            commands::read_vault_note,
            commands::resolve_vault_note,
            pty::reinject_pinned_note,
            commands::drain_pending_deeplinks,
            commands::search,
            pty::write_to_session_pty,
            // Scratchpad commands
            scratchpad::commands::scratchpad_get_path,
            scratchpad::commands::scratchpad_default_path,
            scratchpad::commands::scratchpad_set_path,
            scratchpad::commands::scratchpad_list_tabs,
            scratchpad::commands::scratchpad_read_tab,
            scratchpad::commands::scratchpad_write_tab,
            scratchpad::commands::scratchpad_create_tab,
            scratchpad::commands::scratchpad_close_tab,
            scratchpad::commands::scratchpad_cleanup_tmps,
            scratchpad::commands::scratchpad_restore_tab,
            scratchpad::commands::scratchpad_get_geometry,
            scratchpad::commands::scratchpad_set_geometry,
            scratchpad::commands::scratchpad_reveal_in_file_manager,
            // ClickUp (clickup-sync): token, sync lifecycle, mirror reads
            clickup::clickup_set_token,
            clickup::clickup_clear_token,
            clickup::clickup_validate_token,
            clickup::clickup_sync_status,
            clickup::clickup_sync_now,
            clickup::clickup_select_team,
            clickup::clickup_read_tasks,
            clickup::clickup_read_spaces,
            clickup::clickup_task_detail,
            clickup::clickup_fetch_closed_tasks,
            // ClickUp (clickup-writeback): write commands + status read
            clickup::clickup_read_list_statuses,
            clickup::clickup_read_all_list_statuses,
            clickup::clickup_mark_closed_out,
            clickup::clickup_read_closed_out,
            clickup::clickup_unmark_closed_out,
            clickup::clickup_set_task_status,
            clickup::clickup_set_checklist_item,
            clickup::clickup_update_task,
            clickup::clickup_set_custom_field,
            // ClickUp (clickup-writeback module 5): structural closure token gate
            clickup::closure::clickup_request_closure_token,
            clickup::closure::clickup_execute_closure,
            clickup::closure::clickup_verify_comment_landed,
            // ClickUp (clickup-task-integration): binding + task-to-agent verbs
            clickup::clickup_bind_task,
            clickup::clickup_unbind_task,
            clickup::clickup_pin_task,
            clickup::clickup_unpin_task,
            clickup::clickup_compose_task_prompt,
            clickup::clickup_send_task_as_prompt,
            clickup::clickup_reinject_task,
            clickup::clickup_spawn_worktree_with_task,
            // Linear (linear-mirror): key, sync lifecycle, mirror reads
            linear::linear_set_key,
            linear::linear_clear_key,
            linear::linear_validate_key,
            linear::linear_sync_status,
            linear::linear_sync_now,
            linear::linear_select_teams,
            linear::linear_read_issues,
            linear::linear_vault_list_issues,
            linear::linear_vault_read_note,
            linear::linear_vault_write_body,
            linear::linear_vault_note_path,
            linear::linear_read_teams,
            linear::linear_issue_detail,
            linear::linear_fetch_image,
            // Linear multi-workspace (linear-mirror-enhancements)
            linear::linear_list_workspaces,
            linear::linear_add_workspace,
            linear::linear_remove_workspace,
            linear::linear_set_active_workspace,
            // Linear issue → agent integration (linear-agent-integration)
            linear::linear_bind_issue,
            linear::linear_unbind_issue,
            linear::linear_pin_issue,
            linear::linear_unpin_issue,
            linear::linear_compose_issue_prompt,
            linear::linear_send_issue_as_prompt,
            linear::linear_reinject_issue,
            linear::linear_spawn_worktree_with_issue,
            // Linear write-back (linear-writeback): direct writes + closure gate
            linear::linear_read_team_states,
            linear::linear_read_team_cycles,
            linear::linear_set_issue_state,
            linear::linear_mark_issue_duplicate,
            linear::linear_set_assignee,
            linear::linear_set_issue_cycle,
            linear::linear_mark_closed_out,
            linear::linear_read_closed_out,
            linear::linear_unmark_closed_out,
            linear::linear_read_projects,
            linear::closure::linear_request_comment_token,
            linear::closure::linear_request_closure_token,
            linear::closure::linear_execute_gated_write,
            linear::closure::linear_verify_comment_landed,
            // Live preview browser
            browser::browser_validate_url,
            browser::browser_get_listening_ports,
            browser_agent::tauri_commands::browser_agent_access_set,
            browser_agent::tauri_commands::browser_agent_access_get,
            browser_agent::tauri_commands::browser_agent_stop,
            browser_agent::tauri_commands::browser_agent_session_closed,
            browser_agent::tauri_commands::browser_agent_view_set,
            browser_agent::tauri_commands::browser_agent_tab_opened,
            browser::browser_register_shortcuts,
            browser::browser_unregister_shortcuts,
            browser::port_process_info,
            browser::kill_port,
            browser_webview::commands::browser_webview_supported,
            browser_webview::commands::browser_webview_open,
            browser_webview::commands::browser_webview_set_state,
            browser_webview::commands::browser_webview_navigate,
            browser_webview::commands::browser_webview_history,
            browser_webview::commands::browser_webview_focus,
            browser_webview::commands::browser_webview_focus_host,
            browser_webview::commands::browser_webview_hold_page_focus,
            browser_webview::commands::browser_webview_release_page_focus,
            browser_webview::commands::browser_webview_set_key_intercepts,
            browser_webview::commands::browser_webview_release_focus,
            browser_webview::commands::browser_webview_close,
            browser_webview::commands::browser_webview_close_session,
            browser_webview::commands::browser_webview_close_all,
            browser_webview::commands::browser_webview_app_port,
            // Updater (download .deb / AppImage, reveal in file manager)
            updater::get_install_source,
            updater::check_system_health,
            updater::get_current_release_notes,
            updater::check_app_update,
            agents::codex::update_check::check_codex_update,
            updater::download_app_update,
            updater::find_downloaded_update,
            updater::reveal_in_downloads,
            updater::open_log_file,
            updater::collect_diagnostics,
        ])
        .setup(move |app| {
            sentinel_arm.arm();
            let config_events = app.handle().clone();
            config::set_change_listener(Some(Arc::new(move |cfg, rev| {
                let _ = config_events
                    .emit("config:changed", serde_json::json!({"rev": rev, "config": cfg}));
            })));
            let include_events = app.handle().clone();
            worktree::include::set_include_listener(Some(Arc::new(move |notice| {
                let _ = include_events.emit_to("main", "worktree:include-skipped", notice);
            })));
            // Managed state outlives setup (the FnOnce closure drops its captures on return) and
            // lives until the app exits, which keeps the flock held for the whole process.
            app.manage(LogOwner {
                _guard: Arc::clone(&log_guard),
            });
            if log_lock_denied {
                retry_log_redirect_in_background(Arc::clone(&log_guard));
            }
            if let Some(window) = app.get_webview_window("main") {
                let icon = tauri::include_image!("icons/icon.png");
                tracing::info!(
                    "embedded icon: {}x{} ({} bytes)",
                    icon.width(),
                    icon.height(),
                    icon.rgba().len()
                );
                match window.set_icon(icon) {
                    Ok(()) => tracing::info!("window.set_icon OK"),
                    Err(e) => tracing::error!("window.set_icon failed: {e}"),
                }

                #[cfg(target_os = "linux")]
                browser_webview::layout_linux::wrap_host_once(app.handle());
                // BUG-01: a WebKitWebProcess crash (e.g. SIGILL from external
                // browser-panel content) turns every shared webview — including
                // the main UI — gray, and the Rust side never hears about it.
                // Connect `web-process-terminated` so we at least log it and
                // reload the webview to recover instead of staying a gray zombie.
                #[cfg(target_os = "linux")]
                {
                    use webkit2gtk::WebViewExt;
                    let _ = window.with_webview(|pw| {
                        let wv = pw.inner();
                        wv.connect_web_process_terminated(|wv, reason| {
                            tracing::error!(
                                "webkit web process terminated ({reason:?}); reloading to recover (BUG-01)"
                            );
                            match wv.uri().and_then(|uri| ui_reload::crash_reload_address(&uri)) {
                                Some(address) => wv.load_uri(&address),
                                None => wv.reload(),
                            }
                        });
                    });
                }
            } else {
                tracing::warn!("main window not found at setup");
            }

            let app_handle = app.handle().clone();
            let ctl_host = std::sync::Arc::new(crate::ctl::app_host::AppCtlHost::new(
                app_handle.clone(),
                ctl_bridge.clone(),
            ));
            let browser_shared = Arc::new(browser_agent::shared::BrowserAgentShared::new());
            browser_shared.attach_pins(
                app.state::<Arc<browser_webview::registry::BrowserWebviewRegistry>>()
                    .inner()
                    .clone(),
            );
            app.manage(Arc::new(browser_agent::hooks::BrowserAgentHooks::new(
                browser_shared.clone(),
                Arc::new(browser_webview::commands::TauriEmitter(app_handle.clone())),
            )) as Arc<dyn browser_webview::hooks::ChildHooks>);
            let browser_host = Arc::new(browser_agent::app_host::AppBrowserAgentHost::new(
                app_handle.clone(),
                browser_shared,
                ctl_host.clone(),
            ));
            app.manage(browser_host.clone());
            browser_agent::app_host::AppBrowserAgentHost::spawn_ticker(browser_host.clone());
            // Always compute the socket path from the per-user IPC dir resolver
            // (keyed off getuid(), never stored in config). This guarantees that
            // both the GUI (bind) and the CLI hooks (connect) derive the identical
            // path regardless of env differences (Codex sanitizes the MCP shim env).
            let socket_path = match crate::platform::hook_socket_path() {
                Ok(p) => p,
                Err(e) => {
                    tracing::error!(
                        ipc_event = "bind_failure",
                        "cannot resolve per-user IPC dir for hook socket: {e:#}; \
                         falling back to config path"
                    );
                    config.hook_socket_path.clone()
                }
            };
            let transcripts_dir = config.transcripts_directory.clone();

            // Write the GUI liveness token so hook-CLI plan-review can detect
            // GUI death without relying on a connection (the endpoint is
            // connectionless). gui_pid_dir() resolves the per-user IPC dir on
            // Unix and the per-user local-data dir on Windows.
            if let Ok(dir) = crate::platform::gui_pid_dir()
                && let Err(e) = crate::platform::write_gui_pid(&dir)
            {
                tracing::warn!("failed to write gui.pid liveness token: {e:#}");
            }

            let deep_link_emitter = app_handle.clone();
            app.deep_link().on_open_url(move |event| {
                for url in event.urls() {
                    let url_str = url.to_string();
                    tracing::info!("deeplink received: {url_str}");
                    // Cold start: the frontend listener mounts after this emit, so
                    // drain_pending_deeplinks replays it from the buffer.
                    if let Some(state) = deep_link_emitter.try_state::<PendingDeepLinks>()
                        && let Ok(mut buf) = state.0.lock()
                    {
                        buf.push(url_str.clone());
                    }
                    let _ = deep_link_emitter.emit("deeplink:received", url_str);
                }
            });
            // single-instance solo invoca handle_cli_arguments para segundas
            // instancias; en cold start hay que procesar argv a mano.
            app.deep_link().handle_cli_arguments(std::env::args());

            match db.lock() {
                Ok(guard) => match guard.sweep_orphan_cross_session_threads() {
                    Ok(ids) => {
                        for id in &ids {
                            tracing::info!(thread_id = %id, "swept orphan cross-session thread");
                        }
                    }
                    Err(e) => tracing::warn!("orphan thread sweep failed: {e}"),
                },
                Err(e) => tracing::warn!("orphan thread sweep skipped, db lock poisoned: {e}"),
            }

            let hook_app = app_handle.clone();
            let hook_db = db.clone();
            let hook_plan = plan_state.clone();
            let hook_agents = agent_state.clone();
            crate::agents::codex::hook_trust::request_refresh(&app_handle, &agent_state);
            tauri::async_runtime::spawn(async move {
                if let Err(e) =
                    start_hook_server(&socket_path, hook_app, hook_db, hook_plan, hook_agents).await
                {
                    tracing::error!("hook server error: {e}");
                }
            });

            // MCP daemon: exposes the live session directory to agents over a
            // dedicated endpoint (Unix socket / Windows named pipe). It binds
            // unconditionally (so a registered shim always gets a clean
            // connection); `tools/call` is gated by `mcp_server_enabled`
            // (default off) per request. The same-principal wall is enforced
            // inside `serve` via `PeerIdentity` (no raw uid here).
            {
                crate::agent_skill::sync_production(
                    crate::config::Config::load().agent_control.enabled,
                );
                let mcp_db = db.clone();
                let mcp_agents = agent_state.clone();
                let mcp_app = app_handle.clone();
                let mcp_worktree_gate = worktree_gate.clone();
                let mcp_plans = plan_state.clone();
                let mcp_ctl_host = ctl_host.clone();
                let mcp_browser = browser_host.clone();
                tauri::async_runtime::spawn(async move {
                    let path = crate::mcp::socket_path();
                    match crate::platform::PlatformListener::bind(&path) {
                        Ok(listener) => {
                            let ctx = crate::mcp::DaemonContext {
                                ctl: crate::ctl::CtlRuntime::new(
                                    mcp_ctl_host,
                                    crate::config::ConfigHandle::app(),
                                    crate::ctl::caller::default_proc_info(),
                                )
                                .with_browser(mcp_browser)
                                .with_ports(
                                    crate::ctl::commands::integrations::app_ports::production(
                                        mcp_app.clone(),
                                        mcp_db.clone(),
                                    ),
                                )
                                .with_side_effects(std::sync::Arc::new(
                                    crate::ctl::commands::AppSideEffects::new(mcp_app.clone()),
                                ))
                                .with_skill_targets(crate::agent_skill::production_targets())
                                .with_plans(mcp_plans)
                                .with_claude_projects_dir(
                                    dirs::home_dir()
                                        .unwrap_or_default()
                                        .join(".claude")
                                        .join("projects"),
                                )
                                .with_transcripts_dir(
                                    crate::config::Config::load().transcripts_directory,
                                ),
                                db: mcp_db,
                                agents: mcp_agents,
                                delivery: std::sync::Arc::new(
                                    crate::mcp::delivery::AppBridge::new(mcp_app),
                                ),
                                worktree_gate: mcp_worktree_gate,
                            };
                            crate::mcp::serve(listener, ctx).await;
                        }
                        Err(e) => {
                            tracing::error!(ipc_event = "bind_failure", "mcp daemon bind error: {e}")
                        }
                    }
                });
            }

            // Agent-spawned-worktree request sweeper: atomically purges timed-out
            // requests (notifying their requesters) + GCs the terminal ledger.
            let wt_sweep_app = app_handle.clone();
            let wt_sweep_agents = agent_state.clone();
            let wt_sweep_gate = worktree_gate.clone();
            tauri::async_runtime::spawn(async move {
                crate::mcp::worktree_sessions::run_worktree_request_sweeper(
                    wt_sweep_app,
                    wt_sweep_agents,
                    wt_sweep_gate,
                )
                .await;
            });

            // Cross-session messaging deadline sweeper: actively closes threads
            // past their wall-clock deadline (round-2 finding 5). Gated by the
            // kill-switch internally; idle work when the feature is off.
            let sweeper_app = app_handle.clone();
            let sweeper_db = db.clone();
            tauri::async_runtime::spawn(async move {
                crate::mcp::messaging::run_deadline_sweeper(sweeper_app, sweeper_db).await;
            });

            // Sync agent MCP-config registration with the persisted flag on
            // startup (idempotent): a previously-enabled server re-registers,
            // disabled removes any orphan entry.
            tauri::async_runtime::spawn(async move {
                let enabled = crate::config::Config::load().mcp_server_enabled;
                let res = if enabled {
                    crate::mcp::registration::register()
                } else {
                    crate::mcp::registration::deregister()
                };
                if let Err(e) = res {
                    tracing::warn!("mcp registration sync failed: {e:#}");
                }
            });

            // Drain HookEvents emitted by adapter event pumps (OpenCode SSE,
            // Pi JSONL tail) through the same dispatcher used for socket
            // events, so adapter-emitted events reach the frontend via the
            // existing Tauri event surface.
            hooks::server::spawn_adapter_event_consumer(
                app_handle.clone(),
                db.clone(),
                plan_state.clone(),
                agent_state.clone(),
                agent_event_rx,
            );

            // Live preview browser: localhost port scanner with hysteresis.
            // Emits `localhost:ports-changed` to the frontend; chips in the
            // status bar surface listening dev servers.
            let browser_app = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                browser::run_port_scanner(browser_app).await;
            });

            // Provider status feed (status.claude.com + status.openai.com).
            // Emits `status:providers` on change; the status bar surfaces
            // active incidents.
            let feed_app = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                feeds::run_status_feed(feed_app).await;
            });

            // macOS gates notifications behind a per-app permission dialog. Resolve
            // it on the main thread BEFORE spawning the pollers so no poller's first
            // send races the "not-determined" window from a background thread.
            // request_permission() is a no-op when already granted/denied; it only
            // prompts when the state is Prompt/PromptWithRationale. A denied result
            // is non-fatal — pollers start regardless; the warn path in
            // notify::send handles individual send failures.
            #[cfg(target_os = "macos")]
            {
                use tauri_plugin_notification::NotificationExt;
                if let Err(e) = app_handle.notification().request_permission() {
                    tracing::warn!("notification permission request failed: {e}");
                }
            }

            // ClickUp mirror poller. The loop parks itself when no token is
            // configured; token set/clear and team selection restart it.
            clickup::poller::restart(&app_handle);

            // Linear mirror poller (linear-mirror). Same lifecycle: parks itself
            // when no key is configured; key set/clear and team selection
            // restart it.
            linear::restart(&app_handle);

            // Recover legacy `cluihud`-service keyring secrets (ClickUp + Linear
            // tokens) into the `nergal` service for upgrading installs. Off the
            // main thread — keyring access blocks on D-Bus and must not stall
            // boot. Reads the per-workspace org ids from the mirror so each
            // `linear-token::<org>` account is covered too.
            {
                let db_for_keyring = app_handle.state::<db::SharedDb>().inner().clone();
                let keyring_app = app_handle.clone();
                std::thread::spawn(move || {
                    let org_ids = db_for_keyring
                        .lock()
                        .ok()
                        .and_then(|g| linear::mirror::list_workspaces(g.conn()).ok())
                        .map(|ws| ws.into_iter().map(|w| w.org_id).collect::<Vec<_>>())
                        .unwrap_or_default();
                    // Pollers already parked on "no token" at boot; if a secret
                    // was recovered, restart them so they pick it up now.
                    if migrate_legacy::migrate_keyring(&org_ids) {
                        clickup::poller::restart(&keyring_app);
                        linear::restart(&keyring_app);
                    }
                });
            }

            // Plan watcher is dynamic: one notify::Watcher whose watch set
            // grows as sessions land in cwds the boot-time scan did not see
            // (e.g. worktrees outside the first workspace). Seed it with
            // every existing session's resolved plans dir so the first
            // session that's already in DB doesn't have to wait for a new
            // create_session to subscribe.
            let plan_watcher_arc: SharedPlanWatcher = match PlanWatcher::new(app_handle.clone()) {
                Ok(w) => std::sync::Arc::new(std::sync::Mutex::new(w)),
                Err(e) => {
                    tracing::error!("failed to construct plan watcher: {e}");
                    return Err(format!("plan watcher init: {e}").into());
                }
            };
            if let Ok(db_guard) = db.lock() {
                let workspaces = db_guard.get_all_workspaces().unwrap_or_default();
                for ws in workspaces {
                    let seeds: Vec<PathBuf> = ws
                        .sessions
                        .iter()
                        .map(|s| {
                            s.worktree_path
                                .clone()
                                .unwrap_or_else(|| ws.repo_path.clone())
                        })
                        .chain(std::iter::once(ws.repo_path.clone()))
                        .collect();
                    if let Ok(mut w) = plan_watcher_arc.lock() {
                        for cwd in seeds {
                            let dir = crate::agents::claude_code::resolve_cc_plans_directory(&cwd);
                            if let Err(e) = w.watch_dir(&dir) {
                                tracing::warn!(
                                    dir = %dir.display(),
                                    error = %e,
                                    "plan watcher seed watch failed"
                                );
                            }
                        }
                    }
                }
            }
            app.manage(plan_watcher_arc.clone());

            if transcripts_dir.exists() {
                match TranscriptWatcher::new(&transcripts_dir, app_handle.clone()) {
                    Ok(watcher) => {
                        Box::leak(Box::new(watcher));
                        tracing::info!(
                            "transcript watcher started on {}",
                            transcripts_dir.display()
                        );
                    }
                    Err(e) => tracing::warn!("failed to start transcript watcher: {e}"),
                }
            } else {
                tracing::info!(
                    "transcripts directory does not exist yet, skipping watcher: {}",
                    transcripts_dir.display()
                );
            }

            // OpenSpec watcher — re-targetable so it follows the active
            // session's resolved openspec dir (including per-workspace
            // overrides outside the repo). Seeded with the process-cwd dir for
            // the common single-project / dev case; `watch_openspec_for_session`
            // re-points it as the frontend switches sessions.
            let openspec_watcher: openspec::SharedOpenSpecWatcher = std::sync::Arc::new(
                std::sync::Mutex::new(openspec::OpenSpecWatcher::new(app_handle.clone())),
            );
            {
                let cwd = std::env::current_dir().unwrap_or_default();
                let seed = if cwd.join("openspec").exists() {
                    cwd.join("openspec")
                } else if let Some(parent) = cwd.parent().filter(|p| p.join("openspec").exists()) {
                    parent.join("openspec")
                } else {
                    cwd.join("openspec")
                };
                if let Ok(mut w) = openspec_watcher.lock()
                    && let Err(e) = w.retarget(&seed)
                {
                    tracing::warn!("failed to seed openspec watcher: {e}");
                }
            }
            app.manage(openspec_watcher);

            // Scratchpad watcher (lives for the lifetime of the app, owned
            // by the managed ScratchpadState so set_path can replace it).
            let scratchpad_state = app.state::<ScratchpadState>();
            match scratchpad::watcher::ScratchpadWatcher::spawn(
                scratchpad_root.clone(),
                scratchpad_state.own_writes.clone(),
                app_handle.clone(),
            ) {
                Ok(watcher) => {
                    if let Ok(mut guard) = scratchpad_state.watcher.lock() {
                        *guard = Some(watcher);
                    }
                    tracing::info!(
                        "scratchpad watcher started on {}",
                        scratchpad_root.display()
                    );
                }
                Err(e) => tracing::warn!("scratchpad watcher failed: {e}"),
            }

            // A crashed prior run may have left pinned-note bodies on disk.
            crate::agents::clear_stale_spawn_context();
            crate::agents::clear_stale_launch_prompts();

            let hook_app = app_handle.clone();
            crate::obsidian::pinned_notes_watcher::install_refresh_hook(move |_| {
                crate::commands::rebuild_pinned_watcher(
                    &hook_app.state::<crate::db::SharedDb>(),
                    &hook_app
                        .state::<crate::obsidian::pinned_notes_watcher::PinnedNotesWatcherState>(),
                    &hook_app,
                );
            });

            // Seed the pinned-notes hot-reload watcher from pins persisted
            // across the last run, so re-launching restores the watch set.
            crate::commands::rebuild_pinned_watcher(
                &app.state::<crate::db::SharedDb>(),
                &app.state::<crate::obsidian::pinned_notes_watcher::PinnedNotesWatcherState>(),
                &app_handle,
            );

            // Surface the startup recovery outcome once the frontend has mounted
            // its obsidian listeners. The short delay covers the cold-start race
            // (the same reason deep links are buffered rather than only emitted).
            if startup_report != crate::obsidian::post_session::StartupReport::default() {
                let toast_app = app_handle.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                    let _ = toast_app.emit("post-session:startup", &startup_report);
                });
            }

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { .. } = event {
                shutdown_cleanup(app);
            }
        });
}

/// Stop shell-started processes and compose stacks before exit so they don't leak (BUG-06).
/// `shutdown_all` signals every tree synchronously and defers only the child reaping to a
/// detached thread, so neither the window close nor the exit request is blocked.
fn shutdown_cleanup(app: &tauri::AppHandle) {
    static ONCE: std::sync::LazyLock<shutdown::ShutdownOnce> =
        std::sync::LazyLock::new(shutdown::ShutdownOnce::new);
    ONCE.run(|| {
        if let Some(pty) = app.try_state::<crate::pty::PtyManager>() {
            // Compose containers are daemon-managed and live outside the shell tree, so
            // shutdown_all alone never reaches them.
            let mut owned = pty.live_session_cwds();
            if let Some(db) = app.try_state::<crate::db::SharedDb>()
                && let Ok(guard) = db.lock()
                && let Ok(workspaces) = guard.get_all_workspaces()
            {
                owned.extend(
                    workspaces
                        .into_iter()
                        .map(|w| w.repo_path.display().to_string()),
                );
            }
            crate::pty::stop_compose_projects(&owned);
            pty.shutdown_all();
        }
        queue_close_markers(app);
    });
}

/// On app close, drop a marker for every still-open session whose workspace has
/// a moc channel, then spawn the detached runner. Non-blocking: the window
/// closes immediately and the snapshots finish out-of-process.
/// Per-session close-marker inputs, gathered under the DB guard so the
/// footer/marker/MOC work below runs guard-free.
struct CloseMarkerJob {
    session_id: String,
    workspace_id: String,
    agent_id: String,
    cfg: crate::obsidian::config::ResolvedObsidianConfig,
    footer_tasks_done: Option<usize>,
    /// `true` → write a marker for the detached runner; `false` with
    /// `moc_inputs: Some` → flush inline (no bg runner on this host).
    use_marker: bool,
    moc_inputs: Option<crate::obsidian::moc::MocInputs>,
}

fn queue_close_markers(app: &tauri::AppHandle) {
    use tauri::Manager;
    let db = app.state::<crate::db::SharedDb>();

    let jobs: Vec<CloseMarkerJob> = {
        let guard = match db.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let workspaces = match guard.get_workspaces() {
            Ok(w) => w,
            Err(_) => return,
        };
        let bg = crate::obsidian::post_session::runner_available();
        let mut jobs = Vec::new();
        for ws in &workspaces {
            let Ok(cfg) =
                crate::obsidian::config::resolve(&ws.id, |w| guard.get_obsidian_config(w))
            else {
                continue;
            };
            let has_log = cfg
                .session_log_path
                .as_deref()
                .filter(|s| !s.is_empty())
                .is_some();
            let has_moc = cfg.moc_path.as_deref().filter(|s| !s.is_empty()).is_some();
            if !has_log && !has_moc {
                continue;
            }
            for session in &ws.sessions {
                if matches!(session.status, crate::models::SessionStatus::Completed) {
                    continue;
                }
                // Dedup against the PTY-EOF trigger that fires as the app tears down.
                if !crate::obsidian::post_session::claim_finalization(&session.id) {
                    continue;
                }
                let footer_tasks_done = if has_log {
                    crate::hooks::server::gather_footer_tasks_done(&guard, &cfg, &session.id)
                } else {
                    None
                };
                if !has_moc {
                    jobs.push(CloseMarkerJob {
                        session_id: session.id.clone(),
                        workspace_id: ws.id.clone(),
                        agent_id: session.agent_id.clone(),
                        cfg: cfg.clone(),
                        footer_tasks_done,
                        use_marker: false,
                        moc_inputs: None,
                    });
                    continue;
                }
                let moc_inputs = if bg {
                    None
                } else {
                    crate::obsidian::moc::MocBuilder::gather(&session.id, &cfg, &guard)
                        .ok()
                        .flatten()
                };
                jobs.push(CloseMarkerJob {
                    session_id: session.id.clone(),
                    workspace_id: ws.id.clone(),
                    agent_id: session.agent_id.clone(),
                    cfg: cfg.clone(),
                    footer_tasks_done,
                    use_marker: bg,
                    moc_inputs,
                });
            }
        }
        jobs
    }; // guard dropped here

    let mut any = false;
    for job in &jobs {
        // #2 log footer is in-process and independent of the moc channel.
        if let Some(tasks_done) = job.footer_tasks_done {
            crate::hooks::server::write_footer(&job.cfg, &job.session_id, tasks_done);
        }
        if job.use_marker {
            let _ = crate::obsidian::post_session::write_marker(
                &job.session_id,
                &job.workspace_id,
                &job.agent_id,
                "app-close",
            );
            any = true;
        } else if let Some(inputs) = &job.moc_inputs
            && let Ok(Some(moc)) = inputs.render_and_write(&job.cfg)
        {
            // No bg runner on this host: flush inline before the window closes.
            let _ = crate::obsidian::moc::BacklinkUpdater::propagate(&moc, &job.cfg);
        }
    }
    if any {
        let _ = crate::obsidian::post_session::spawn_runner_detached();
    }
}

pub struct ReconciledWorktrees(Mutex<Vec<String>>);

impl ReconciledWorktrees {
    fn take(&self) -> Vec<String> {
        self.0
            .lock()
            .map(|mut names| std::mem::take(&mut *names))
            .unwrap_or_default()
    }
}

#[tauri::command]
fn take_reconciled_worktrees(state: tauri::State<'_, ReconciledWorktrees>) -> Vec<String> {
    state.take()
}

type WorktreeRow = (String, String, std::path::PathBuf);

fn missing_worktrees(sessions: Vec<WorktreeRow>) -> Vec<(String, String)> {
    sessions
        .into_iter()
        .filter(|(session_id, _, wt_path)| {
            let missing = !wt_path.exists();
            if missing {
                tracing::warn!(
                    "worktree missing for session {session_id}: {}, resetting",
                    wt_path.display()
                );
            }
            missing
        })
        .map(|(session_id, name, _)| (session_id, name))
        .collect()
}

fn clear_missing(db: &Database, missing: Vec<(String, String)>) -> Vec<String> {
    missing
        .into_iter()
        .filter(|(session_id, _)| db.clear_session_worktree(session_id).is_ok())
        .map(|(_, name)| name)
        .collect()
}

/// Stats the worktree paths without the DB guard held (`db-lock-discipline`).
fn reconcile_shared_worktrees(db: &db::SharedDb) -> Vec<String> {
    let rows = match db.lock().map(|g| g.worktree_sessions()) {
        Ok(Ok(rows)) => rows,
        Ok(Err(e)) => {
            tracing::error!("failed to query sessions for reconciliation: {e}");
            return Vec::new();
        }
        Err(_) => return Vec::new(),
    };
    let missing = missing_worktrees(rows);
    if missing.is_empty() {
        return Vec::new();
    }
    db.lock()
        .map(|g| clear_missing(&g, missing))
        .unwrap_or_default()
}

#[cfg(test)]
fn reconcile_worktrees(db: &Database) -> Vec<String> {
    match db.worktree_sessions() {
        Ok(rows) => clear_missing(db, missing_worktrees(rows)),
        Err(_) => Vec::new(),
    }
}

#[cfg(test)]
#[path = "lib_reconcile_tests.rs"]
mod reconcile_tests;

#[cfg(test)]
#[path = "lib_take_tests.rs"]
mod take_tests;

#[cfg(test)]
mod sentinel_tests {
    use super::SentinelGuard;

    #[test]
    fn unarmed_guard_neither_writes_nor_removes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".nergal-active");
        std::fs::write(&path, "4242").unwrap();
        drop(SentinelGuard::at(path.clone()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "4242");
    }

    #[test]
    fn armed_guard_writes_own_pid_and_cleans_up() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".nergal-active");
        let guard = SentinelGuard::at(path.clone());
        guard.arm_handle().arm();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            std::process::id().to_string()
        );
        drop(guard);
        assert!(!path.exists());
    }
}
