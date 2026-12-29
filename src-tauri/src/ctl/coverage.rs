#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coverage {
    Covered(&'static str),
    Pending(&'static str),
    NotAgentFacing(&'static str),
    Frozen,
}

const PANEL_WEBVIEW_PLUMBING: &str =
    "webview plumbing driven by the panel; agent browser tools arrive in FRI-691 phase 2";

pub const TAURI_COMMANDS: &[(&str, Coverage)] = &[
    (
        "ctl_respond",
        Coverage::NotAgentFacing("bridge reply from the webview"),
    ),
    (
        "ctl_frontend_ready",
        Coverage::NotAgentFacing("webview readiness handshake"),
    ),
    (
        "restart_ready",
        Coverage::NotAgentFacing("frontend report that its pre-restart save finished"),
    ),
    ("agent_control_set", Coverage::Covered("agent-control.set")),
    (
        "install_guide_skill",
        Coverage::NotAgentFacing("the user's click writes skill files that agents read"),
    ),
    ("agent_activity_list", Coverage::Covered("activity.list")),
    (
        "list_published_artifacts",
        Coverage::NotAgentFacing("the artifacts panel reads it; an agent knows what it published"),
    ),
    (
        "read_published_artifact",
        Coverage::NotAgentFacing("page preview for the human; an agent reads its own files"),
    ),
    (
        "get_config_snapshot",
        Coverage::NotAgentFacing("webview config sync"),
    ),
    (
        "start_claude_session",
        Coverage::NotAgentFacing("the window starts the agent of a session it just created"),
    ),
    (
        "kill_session_pty",
        Coverage::NotAgentFacing("the window ends the terminal of a session it closes"),
    ),
    ("spawn_aux_shell", Coverage::Covered("pane.open-shell")),
    ("kill_aux_shell", Coverage::Covered("pane.close-shell")),
    ("list_aux_shells", Coverage::Covered("layout.get")),
    (
        "write_to_session_pty",
        Coverage::NotAgentFacing("raw terminal input from the window; agents use session.send"),
    ),
    (
        "queue_session_prompt",
        Coverage::NotAgentFacing(
            "the window queues prompts for its own sessions; agents use session.send",
        ),
    ),
    (
        "resize_session_terminal",
        Coverage::NotAgentFacing("terminal rendering"),
    ),
    (
        "terminal_input",
        Coverage::NotAgentFacing("terminal rendering"),
    ),
    (
        "terminal_attach",
        Coverage::NotAgentFacing("terminal rendering"),
    ),
    (
        "terminal_image",
        Coverage::NotAgentFacing("terminal rendering"),
    ),
    (
        "set_terminal_default_colors",
        Coverage::NotAgentFacing("terminal rendering"),
    ),
    (
        "terminal_scroll",
        Coverage::NotAgentFacing("terminal rendering"),
    ),
    (
        "terminal_scroll_to_bottom",
        Coverage::NotAgentFacing("terminal rendering"),
    ),
    (
        "terminal_search",
        Coverage::Covered("session.search-output"),
    ),
    (
        "terminal_scroll_to_row",
        Coverage::NotAgentFacing("terminal rendering"),
    ),
    (
        "terminal_mouse_button",
        Coverage::NotAgentFacing("terminal rendering"),
    ),
    (
        "terminal_focus",
        Coverage::NotAgentFacing("terminal rendering"),
    ),
    (
        "terminal_paste",
        Coverage::NotAgentFacing("terminal rendering"),
    ),
    (
        "deliver_prompt_to_session",
        Coverage::Covered("session.send"),
    ),
    (
        "terminal_clipboard_write",
        Coverage::NotAgentFacing("terminal rendering"),
    ),
    ("get_config", Coverage::Covered("settings.get")),
    (
        "save_config",
        Coverage::NotAgentFacing("webview config sync; agents use settings.set"),
    ),
    ("mcp_set_enabled", Coverage::Covered("settings.set")),
    ("summary_get_settings", Coverage::Covered("summary.get")),
    ("summary_set_settings", Coverage::Covered("summary.set")),
    (
        "summary_set_project_disabled",
        Coverage::Covered("summary.set-project-disabled"),
    ),
    (
        "set_summary_api_key",
        Coverage::Covered("summary.set-api-key"),
    ),
    (
        "clear_summary_api_key",
        Coverage::Covered("summary.clear-api-key"),
    ),
    ("has_summary_api_key", Coverage::Covered("summary.get")),
    (
        "summary_set_translation_language",
        Coverage::Covered("settings.set"),
    ),
    (
        "translate_passages",
        Coverage::NotAgentFacing("sends a document to the user's model for the view"),
    ),
    (
        "cancel_translation",
        Coverage::NotAgentFacing("the user's cancel of a running translation"),
    ),
    (
        "translation_language",
        Coverage::NotAgentFacing("webview read; agents use summary.get"),
    ),
    (
        "cross_session_set_enabled",
        Coverage::Covered("settings.set"),
    ),
    (
        "cross_session_list_threads",
        Coverage::Covered("crosssession.threads"),
    ),
    (
        "cross_session_thread_messages",
        Coverage::Covered("crosssession.thread-messages"),
    ),
    (
        "cross_session_mark_seen",
        Coverage::Covered("crosssession.mark-seen"),
    ),
    (
        "cross_session_unread_counts",
        Coverage::Covered("crosssession.unread-counts"),
    ),
    (
        "cross_session_conversations",
        Coverage::Covered("crosssession.conversations"),
    ),
    (
        "cross_session_clear_conversations",
        Coverage::Covered("crosssession.clear"),
    ),
    (
        "cross_session_conversation_messages",
        Coverage::Covered("crosssession.conversation-messages"),
    ),
    (
        "cross_session_mark_conversation_seen",
        Coverage::Covered("crosssession.mark-seen"),
    ),
    (
        "cross_session_live_sessions",
        Coverage::Covered("crosssession.live-sessions"),
    ),
    (
        "agent_worktrees_set_enabled",
        Coverage::Covered("settings.set"),
    ),
    ("list_worktree_requests", Coverage::Covered("worktree.list")),
    (
        "approve_worktree_request",
        Coverage::Covered("worktree.approve"),
    ),
    ("deny_worktree_request", Coverage::Covered("worktree.deny")),
    (
        "validate_path",
        Coverage::NotAgentFacing("input validation helper"),
    ),
    ("get_tasks", Coverage::Covered("task.list")),
    (
        "clear_completed_tasks",
        Coverage::Covered("task.clear-completed"),
    ),
    ("delete_task", Coverage::Covered("task.delete")),
    ("delete_all_tasks", Coverage::Covered("task.delete-all")),
    ("get_plan", Coverage::Covered("plan.get")),
    ("save_plan", Coverage::Covered("plan.save")),
    ("diff_plan", Coverage::Covered("plan.diff")),
    (
        "approve_plan",
        Coverage::NotAgentFacing(
            "legacy command with no frontend caller; plan.approve covers the decision",
        ),
    ),
    (
        "reject_plan",
        Coverage::NotAgentFacing(
            "legacy command with no frontend caller; plan.reject covers the decision",
        ),
    ),
    ("submit_plan_decision", Coverage::Covered("plan.approve")),
    ("list_session_plans", Coverage::Covered("plan.list")),
    (
        "get_session_plan_capability",
        Coverage::Covered("plan.reject"),
    ),
    ("load_plan", Coverage::Covered("plan.load")),
    ("save_annotation", Coverage::Covered("annotation.add")),
    ("get_annotations", Coverage::Covered("annotation.list")),
    ("delete_annotation", Coverage::Covered("annotation.delete")),
    ("clear_annotations", Coverage::Covered("annotation.clear")),
    (
        "set_pending_annotations",
        Coverage::NotAgentFacing(
            "queues a global prompt for the next turn; annotation.add stores notes instead",
        ),
    ),
    (
        "save_spec_annotation",
        Coverage::Covered("spec-annotation.add"),
    ),
    (
        "get_spec_annotations",
        Coverage::Covered("spec-annotation.list"),
    ),
    (
        "delete_spec_annotation",
        Coverage::Covered("spec-annotation.delete"),
    ),
    (
        "clear_spec_annotations",
        Coverage::Covered("spec-annotation.clear"),
    ),
    (
        "count_spec_annotations_by_prefix",
        Coverage::Covered("spec-annotation.counts"),
    ),
    (
        "send_notification",
        Coverage::NotAgentFacing("desktop notification plumbing"),
    ),
    ("set_notification_level", Coverage::Covered("settings.set")),
    ("setup_hooks", Coverage::Covered("hooks.setup")),
    ("setup_hooks_status", Coverage::Covered("hooks.status")),
    (
        "setup_codex_hooks_status",
        Coverage::Covered("hooks.status"),
    ),
    ("setup_codex_hooks", Coverage::Covered("hooks.setup-codex")),
    ("get_cost", Coverage::Covered("session.cost")),
    ("create_workspace", Coverage::Covered("workspace.create")),
    (
        "probe_workspace_path",
        Coverage::NotAgentFacing("path picker validation inside the window"),
    ),
    (
        "resolve_repo_root",
        Coverage::NotAgentFacing("path picker validation inside the window"),
    ),
    ("get_workspaces", Coverage::Covered("workspace.list")),
    ("delete_workspace", Coverage::Covered("workspace.delete")),
    (
        "archive_workspace",
        Coverage::NotAgentFacing("hiding a workspace from agents is the user's decision"),
    ),
    (
        "restore_workspace",
        Coverage::NotAgentFacing("an agent must not undo an archive"),
    ),
    (
        "get_archived_workspaces",
        Coverage::NotAgentFacing("archived workspaces are hidden from agents"),
    ),
    (
        "workspace_delete_preview",
        Coverage::NotAgentFacing("the workspace.delete dialog shows the same lines"),
    ),
    ("reorder_workspaces", Coverage::Covered("workspace.reorder")),
    (
        "get_session_layout",
        Coverage::NotAgentFacing("pane layout persistence of the window; agents use layout.get"),
    ),
    (
        "save_session_layout",
        Coverage::NotAgentFacing("pane layout persistence of the window; agents use layout.set"),
    ),
    ("create_session", Coverage::Covered("session.create")),
    ("delete_session", Coverage::Covered("session.delete")),
    (
        "take_reconciled_worktrees",
        Coverage::NotAgentFacing("startup handshake"),
    ),
    ("rename_session", Coverage::Covered("session.rename")),
    ("list_branches", Coverage::Covered("git.branches")),
    ("list_prs", Coverage::Covered("pr.list")),
    ("get_pr_diff", Coverage::Covered("pr.diff")),
    (
        "generate_pr_guide",
        Coverage::NotAgentFacing("the user's click spends their quota"),
    ),
    (
        "cancel_pr_guide",
        Coverage::NotAgentFacing("the user's click spends their quota"),
    ),
    (
        "get_pr_description",
        Coverage::NotAgentFacing("the PR viewer reads it; an agent reads a description with gh"),
    ),
    ("get_pr_checks", Coverage::Covered("pr.checks")),
    ("gh_pr_merge", Coverage::Covered("pr.merge")),
    ("merge_session", Coverage::Covered("git.merge")),
    (
        "cleanup_merged_session",
        Coverage::Covered("session.cleanup-merged"),
    ),
    ("get_transcript", Coverage::Covered("session.transcript")),
    (
        "check_session_has_commits",
        Coverage::Covered("session.worktree-status"),
    ),
    ("get_session_git_info", Coverage::Covered("git.info")),
    ("get_file_diff", Coverage::Covered("git.diff")),
    (
        "set_file_viewed",
        Coverage::NotAgentFacing("the mark says that the user looked at the diff"),
    ),
    (
        "get_viewed_files",
        Coverage::NotAgentFacing("viewed marks of the window's file lists"),
    ),
    (
        "set_pr_file_viewed",
        Coverage::NotAgentFacing("the mark says that the user looked at the diff"),
    ),
    (
        "get_viewed_pr_files",
        Coverage::NotAgentFacing("viewed marks of the window's file lists"),
    ),
    ("list_openspec_changes", Coverage::Covered("openspec.list")),
    ("read_openspec_artifact", Coverage::Covered("openspec.read")),
    (
        "write_openspec_artifact",
        Coverage::Covered("openspec.write"),
    ),
    (
        "get_workspace_openspec_dir",
        Coverage::Covered("openspec.dirs"),
    ),
    (
        "set_workspace_openspec_dir",
        Coverage::Covered("workspace.set-openspec-dir"),
    ),
    (
        "get_workspace_plans_dir",
        Coverage::Covered("openspec.dirs"),
    ),
    (
        "set_workspace_plans_dir",
        Coverage::Covered("workspace.set-plans-dir"),
    ),
    (
        "get_workspace_env_shell_suggestions",
        Coverage::Covered("workspace.get"),
    ),
    (
        "set_workspace_env_shell_suggestions",
        Coverage::Covered("workspace.set-env-shells"),
    ),
    (
        "update_session_env_shells",
        Coverage::Covered("session.set-env-shells"),
    ),
    (
        "watch_openspec_for_session",
        Coverage::NotAgentFacing("file watcher the window starts for itself"),
    ),
    ("detect_editors", Coverage::Covered("file.editors")),
    ("open_in_editor", Coverage::Covered("file.open-in-editor")),
    (
        "get_provider_status_detail",
        Coverage::Covered("provider.status"),
    ),
    ("get_git_status", Coverage::Covered("git.status")),
    ("init_git_repo", Coverage::Covered("workspace.init-git")),
    ("git_rename_branch", Coverage::Covered("git.rename-branch")),
    ("git_stage_file", Coverage::Covered("git.stage")),
    ("git_unstage_file", Coverage::Covered("git.unstage")),
    ("git_stage_all", Coverage::Covered("git.stage")),
    ("git_unstage_all", Coverage::Covered("git.unstage")),
    ("git_commit", Coverage::Covered("git.commit")),
    ("git_stash_list", Coverage::Covered("git.stash.list")),
    ("git_stash_create", Coverage::Covered("git.stash.create")),
    ("git_stash_apply", Coverage::Covered("git.stash.apply")),
    ("git_stash_pop", Coverage::Covered("git.stash.pop")),
    ("git_stash_drop", Coverage::Covered("git.stash.drop")),
    ("git_stash_show", Coverage::Covered("git.stash.show")),
    ("git_stash_branch", Coverage::Covered("git.stash.branch")),
    ("get_recent_commits", Coverage::Covered("git.commits")),
    ("get_pr_status", Coverage::Covered("pr.status")),
    ("create_pr", Coverage::Covered("pr.create")),
    ("git_push", Coverage::Covered("git.push")),
    ("git_ship", Coverage::Covered("ship.run")),
    ("get_pr_preview_data", Coverage::Covered("ship.preview")),
    ("poll_pr_checks", Coverage::Covered("pr.checks")),
    ("gh_available", Coverage::Covered("pr.status")),
    ("get_conflicted_files", Coverage::Covered("conflict.list")),
    (
        "get_file_conflict_versions",
        Coverage::Covered("conflict.versions"),
    ),
    (
        "save_conflict_resolution",
        Coverage::Covered("conflict.resolve"),
    ),
    (
        "enqueue_conflict_context",
        Coverage::NotAgentFacing(
            "queues a global prompt for the next turn; agents resolve conflicts with conflict.resolve",
        ),
    ),
    (
        "build_conflict_prompt",
        Coverage::Covered("conflict.prompt"),
    ),
    (
        "pull_target_into_session",
        Coverage::Covered("git.pull-target"),
    ),
    (
        "complete_pending_merge",
        Coverage::Covered("git.complete-merge"),
    ),
    ("has_pending_merge", Coverage::Covered("git.pending-merge")),
    ("enable_pr_auto_merge", Coverage::Covered("pr.auto-merge")),
    (
        "get_session_changed_files",
        Coverage::Covered("git.changed-files"),
    ),
    ("list_local_branches", Coverage::Covered("branch.list")),
    ("get_branch_commits", Coverage::Covered("branch.commits")),
    (
        "get_scoped_commit_files",
        Coverage::Covered("git.commit-files"),
    ),
    ("get_commit_file_diff", Coverage::Covered("git.commit-diff")),
    (
        "open_branch_session",
        Coverage::Covered("branch.open-session"),
    ),
    ("delete_local_branch", Coverage::Covered("branch.delete")),
    (
        "open_pr_branch_session",
        Coverage::NotAgentFacing("PR viewer button and PR list key"),
    ),
    ("list_directory", Coverage::Covered("file.list")),
    (
        "resolve_terminal_path",
        Coverage::NotAgentFacing("terminal link resolution"),
    ),
    ("search_files", Coverage::Covered("file.search")),
    ("read_file_content", Coverage::Covered("file.read")),
    ("write_file_content", Coverage::Covered("file.write")),
    (
        "save_file_if_unchanged",
        Coverage::NotAgentFacing("autosave of the window editor; agents use file.write"),
    ),
    (
        "file_save_target",
        Coverage::NotAgentFacing("the window notes which file its editor tab was read from"),
    ),
    (
        "write_recovery_copy",
        Coverage::NotAgentFacing("the window keeps the unsaved text of its editor tabs"),
    ),
    (
        "take_recovery_notices",
        Coverage::NotAgentFacing("launch notice about recovered text for the human"),
    ),
    (
        "open_recovery_folder",
        Coverage::NotAgentFacing("button of the recovery toast, pressed by the human"),
    ),
    ("list_available_agents", Coverage::Covered("agent.list")),
    ("refresh_agents", Coverage::Covered("agent.rescan")),
    ("resolve_default_agent", Coverage::Covered("agent.resolve")),
    ("apply_theme_to_agents", Coverage::Covered("theme.set")),
    (
        "get_obsidian_config",
        Coverage::Covered("obsidian.config-get"),
    ),
    (
        "save_obsidian_config",
        Coverage::Covered("obsidian.config-set"),
    ),
    ("obsidian_enabled", Coverage::Covered("obsidian.config-get")),
    (
        "obsidian_open_uri",
        Coverage::NotAgentFacing("opens an external app for the human"),
    ),
    ("obsidian_build_uri", Coverage::Covered("obsidian.uri")),
    (
        "obsidian_watch_templates",
        Coverage::Covered("obsidian.templates"),
    ),
    (
        "obsidian_quick_capture",
        Coverage::Covered("obsidian.quick-capture"),
    ),
    ("pin_vault_note", Coverage::Covered("obsidian.pin")),
    ("unpin_vault_note", Coverage::Covered("obsidian.unpin")),
    ("list_pinned_notes", Coverage::Covered("obsidian.pins")),
    (
        "list_workspace_default_pins",
        Coverage::Covered("obsidian.pins"),
    ),
    (
        "get_context_injection_tier",
        Coverage::Covered("obsidian.injection-tier"),
    ),
    ("read_vault_note", Coverage::Covered("obsidian.read-note")),
    (
        "save_vault_note",
        Coverage::NotAgentFacing("autosave of the note editor; agents edit the vault file"),
    ),
    (
        "resolve_vault_note",
        Coverage::Covered("obsidian.resolve-note"),
    ),
    (
        "reinject_pinned_note",
        Coverage::Covered("obsidian.reinject-note"),
    ),
    (
        "drain_pending_deeplinks",
        Coverage::NotAgentFacing("startup handshake"),
    ),
    ("search", Coverage::Covered("search.global")),
    ("scratchpad_get_path", Coverage::Covered("scratchpad.path")),
    (
        "scratchpad_default_path",
        Coverage::Covered("scratchpad.path"),
    ),
    ("scratchpad_set_path", Coverage::Covered("settings.set")),
    ("scratchpad_list_tabs", Coverage::Covered("scratchpad.tabs")),
    ("scratchpad_read_tab", Coverage::Covered("scratchpad.read")),
    (
        "scratchpad_write_tab",
        Coverage::Covered("scratchpad.write"),
    ),
    (
        "scratchpad_create_tab",
        Coverage::Covered("scratchpad.create"),
    ),
    (
        "scratchpad_close_tab",
        Coverage::Covered("scratchpad.close"),
    ),
    (
        "scratchpad_cleanup_tmps",
        Coverage::NotAgentFacing(
            "startup housekeeping of orphan atomic-write temp files; running it live can delete an in-flight write",
        ),
    ),
    (
        "scratchpad_restore_tab",
        Coverage::Covered("scratchpad.restore"),
    ),
    (
        "scratchpad_get_geometry",
        Coverage::Covered("scratchpad.geometry"),
    ),
    (
        "scratchpad_set_geometry",
        Coverage::Covered("scratchpad.set-geometry"),
    ),
    (
        "scratchpad_reveal_in_file_manager",
        Coverage::NotAgentFacing("opens a file manager for the human"),
    ),
    ("clickup_set_token", Coverage::Frozen),
    ("clickup_clear_token", Coverage::Frozen),
    ("clickup_validate_token", Coverage::Frozen),
    ("clickup_sync_status", Coverage::Frozen),
    ("clickup_sync_now", Coverage::Frozen),
    ("clickup_select_team", Coverage::Frozen),
    ("clickup_read_tasks", Coverage::Frozen),
    ("clickup_read_spaces", Coverage::Frozen),
    ("clickup_task_detail", Coverage::Frozen),
    ("clickup_fetch_closed_tasks", Coverage::Frozen),
    ("clickup_read_list_statuses", Coverage::Frozen),
    ("clickup_read_all_list_statuses", Coverage::Frozen),
    ("clickup_mark_closed_out", Coverage::Frozen),
    ("clickup_read_closed_out", Coverage::Frozen),
    ("clickup_unmark_closed_out", Coverage::Frozen),
    ("clickup_set_task_status", Coverage::Frozen),
    ("clickup_set_checklist_item", Coverage::Frozen),
    ("clickup_update_task", Coverage::Frozen),
    ("clickup_set_custom_field", Coverage::Frozen),
    ("clickup_request_closure_token", Coverage::Frozen),
    ("clickup_execute_closure", Coverage::Frozen),
    ("clickup_verify_comment_landed", Coverage::Frozen),
    ("clickup_bind_task", Coverage::Frozen),
    ("clickup_unbind_task", Coverage::Frozen),
    ("clickup_pin_task", Coverage::Frozen),
    ("clickup_unpin_task", Coverage::Frozen),
    ("clickup_compose_task_prompt", Coverage::Frozen),
    ("clickup_send_task_as_prompt", Coverage::Frozen),
    ("clickup_reinject_task", Coverage::Frozen),
    ("clickup_spawn_worktree_with_task", Coverage::Frozen),
    (
        "linear_set_key",
        Coverage::NotAgentFacing(
            "legacy single-key path, superseded by workspaces; use linear.add-workspace and linear.remove-workspace",
        ),
    ),
    (
        "linear_clear_key",
        Coverage::NotAgentFacing(
            "legacy single-key path, superseded by workspaces; use linear.add-workspace and linear.remove-workspace",
        ),
    ),
    (
        "linear_validate_key",
        Coverage::Covered("linear.validate-key"),
    ),
    ("linear_sync_status", Coverage::Covered("linear.status")),
    ("linear_sync_now", Coverage::Covered("linear.sync")),
    (
        "linear_select_teams",
        Coverage::Covered("linear.select-teams"),
    ),
    ("linear_read_issues", Coverage::Covered("linear.issues")),
    (
        "linear_vault_list_issues",
        Coverage::Covered("linear.vault-list"),
    ),
    (
        "linear_vault_read_note",
        Coverage::Covered("linear.vault-read"),
    ),
    (
        "linear_vault_write_body",
        Coverage::Covered("linear.vault-write"),
    ),
    (
        "linear_vault_note_path",
        Coverage::Covered("linear.vault-read"),
    ),
    ("linear_read_teams", Coverage::Covered("linear.teams")),
    ("linear_issue_detail", Coverage::Covered("linear.issue")),
    (
        "linear_fetch_image",
        Coverage::NotAgentFacing(
            "image bytes for the webview, agents read the links in linear.issue",
        ),
    ),
    (
        "linear_list_workspaces",
        Coverage::Covered("linear.workspaces"),
    ),
    (
        "linear_add_workspace",
        Coverage::Covered("linear.add-workspace"),
    ),
    (
        "linear_remove_workspace",
        Coverage::Covered("linear.remove-workspace"),
    ),
    (
        "linear_set_active_workspace",
        Coverage::Covered("linear.set-active-workspace"),
    ),
    ("linear_bind_issue", Coverage::Covered("linear.bind")),
    ("linear_unbind_issue", Coverage::Covered("linear.unbind")),
    ("linear_pin_issue", Coverage::Covered("linear.pin")),
    ("linear_unpin_issue", Coverage::Covered("linear.unpin")),
    (
        "linear_compose_issue_prompt",
        Coverage::Covered("linear.compose-prompt"),
    ),
    (
        "linear_send_issue_as_prompt",
        Coverage::Covered("linear.send-issue"),
    ),
    (
        "linear_reinject_issue",
        Coverage::Covered("linear.reinject"),
    ),
    (
        "linear_spawn_worktree_with_issue",
        Coverage::Covered("linear.spawn-worktree"),
    ),
    (
        "linear_read_team_states",
        Coverage::Covered("linear.states"),
    ),
    (
        "linear_read_team_cycles",
        Coverage::Covered("linear.cycles"),
    ),
    (
        "linear_set_issue_state",
        Coverage::Covered("linear.set-state"),
    ),
    (
        "linear_mark_issue_duplicate",
        Coverage::Covered("linear.mark-duplicate"),
    ),
    (
        "linear_set_assignee",
        Coverage::Covered("linear.set-assignee"),
    ),
    (
        "linear_set_issue_cycle",
        Coverage::Covered("linear.set-cycle"),
    ),
    (
        "linear_mark_closed_out",
        Coverage::Covered("linear.mark-closed-out"),
    ),
    (
        "linear_read_closed_out",
        Coverage::Covered("linear.closed-out"),
    ),
    (
        "linear_unmark_closed_out",
        Coverage::Covered("linear.unmark-closed-out"),
    ),
    ("linear_read_projects", Coverage::Covered("linear.projects")),
    (
        "linear_request_comment_token",
        Coverage::Covered("linear.comment"),
    ),
    (
        "linear_request_closure_token",
        Coverage::Covered("linear.close-out"),
    ),
    (
        "linear_execute_gated_write",
        Coverage::Covered("linear.close-out"),
    ),
    (
        "linear_verify_comment_landed",
        Coverage::Covered("linear.verify-comment"),
    ),
    (
        "browser_agent_access_set",
        Coverage::Covered("browser.access-set"),
    ),
    (
        "browser_agent_access_get",
        Coverage::NotAgentFacing("the toolbar reads the permission of its own session"),
    ),
    (
        "browser_agent_stop",
        Coverage::NotAgentFacing("the user's kill switch; an agent never revokes itself"),
    ),
    (
        "browser_agent_session_closed",
        Coverage::NotAgentFacing("prune hook of a permanently closed session"),
    ),
    (
        "browser_agent_view_set",
        Coverage::NotAgentFacing("the window mirrors its browser tabs for the agent tools"),
    ),
    (
        "browser_agent_tab_opened",
        Coverage::NotAgentFacing("the window reports a tab it opened for an agent popup"),
    ),
    (
        "browser_validate_url",
        Coverage::Covered("browser.validate-url"),
    ),
    (
        "browser_get_listening_ports",
        Coverage::Covered("browser.ports"),
    ),
    (
        "browser_register_shortcuts",
        Coverage::NotAgentFacing("webview shortcut plumbing"),
    ),
    (
        "browser_unregister_shortcuts",
        Coverage::NotAgentFacing("webview shortcut plumbing"),
    ),
    (
        "browser_webview_supported",
        Coverage::NotAgentFacing("render path probe"),
    ),
    (
        "browser_webview_open",
        Coverage::NotAgentFacing(PANEL_WEBVIEW_PLUMBING),
    ),
    (
        "browser_webview_set_state",
        Coverage::NotAgentFacing(PANEL_WEBVIEW_PLUMBING),
    ),
    (
        "browser_webview_navigate",
        Coverage::NotAgentFacing(PANEL_WEBVIEW_PLUMBING),
    ),
    (
        "browser_webview_history",
        Coverage::NotAgentFacing(PANEL_WEBVIEW_PLUMBING),
    ),
    (
        "browser_webview_focus",
        Coverage::NotAgentFacing(PANEL_WEBVIEW_PLUMBING),
    ),
    (
        "browser_webview_focus_host",
        Coverage::NotAgentFacing(PANEL_WEBVIEW_PLUMBING),
    ),
    (
        "browser_webview_hold_page_focus",
        Coverage::NotAgentFacing(PANEL_WEBVIEW_PLUMBING),
    ),
    (
        "browser_webview_release_page_focus",
        Coverage::NotAgentFacing(PANEL_WEBVIEW_PLUMBING),
    ),
    (
        "browser_webview_set_key_intercepts",
        Coverage::NotAgentFacing(PANEL_WEBVIEW_PLUMBING),
    ),
    (
        "browser_webview_release_focus",
        Coverage::NotAgentFacing(PANEL_WEBVIEW_PLUMBING),
    ),
    (
        "browser_webview_close",
        Coverage::NotAgentFacing(PANEL_WEBVIEW_PLUMBING),
    ),
    (
        "browser_webview_close_session",
        Coverage::NotAgentFacing(PANEL_WEBVIEW_PLUMBING),
    ),
    (
        "browser_webview_close_all",
        Coverage::NotAgentFacing(PANEL_WEBVIEW_PLUMBING),
    ),
    (
        "browser_webview_app_port",
        Coverage::NotAgentFacing("dev port probe for the ports chips"),
    ),
    ("port_process_info", Coverage::Covered("browser.port-info")),
    ("kill_port", Coverage::Covered("browser.kill-port")),
    (
        "get_install_source",
        Coverage::NotAgentFacing("updater plumbing"),
    ),
    ("check_system_health", Coverage::Covered("system.health")),
    (
        "get_current_release_notes",
        Coverage::Covered("updater.release-notes"),
    ),
    ("check_app_update", Coverage::Covered("updater.check")),
    (
        "check_codex_update",
        Coverage::NotAgentFacing("launch notice about the Codex CLI for the human"),
    ),
    ("download_app_update", Coverage::Covered("updater.download")),
    (
        "find_downloaded_update",
        Coverage::Covered("updater.downloaded"),
    ),
    (
        "reveal_in_downloads",
        Coverage::NotAgentFacing("opens a file manager for the human"),
    ),
    (
        "open_log_file",
        Coverage::NotAgentFacing("opens a file for the human"),
    ),
    (
        "collect_diagnostics",
        Coverage::Covered("system.diagnostics"),
    ),
];

pub const SHORTCUT_ACTIONS: &[(&str, Coverage)] = &[
    (
        "leader",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    ("toggle-sidebar", Coverage::Covered("ui.action")),
    ("toggle-sidebar-leader", Coverage::Covered("ui.action")),
    ("toggle-right-panel", Coverage::Covered("ui.action")),
    (
        "focus-left",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    (
        "focus-right",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    (
        "focus-terminal",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    (
        "focus-panel",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    ("toggle-quake", Coverage::Covered("quake.set")),
    ("open-shell-pane", Coverage::Covered("pane.open-shell")),
    ("toggle-ports", Coverage::Covered("ui.action")),
    ("toggle-notifications", Coverage::Covered("ui.action")),
    ("toggle-reading-mode", Coverage::Covered("ui.action")),
    ("toggle-markdown-preview", Coverage::Covered("ui.action")),
    (
        "nav-up",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    (
        "nav-down",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    ("session-1", Coverage::Covered("session.open")),
    ("session-2", Coverage::Covered("session.open")),
    ("session-3", Coverage::Covered("session.open")),
    ("session-4", Coverage::Covered("session.open")),
    ("session-5", Coverage::Covered("session.open")),
    ("session-6", Coverage::Covered("session.open")),
    ("session-7", Coverage::Covered("session.open")),
    ("session-8", Coverage::Covered("session.open")),
    ("session-9", Coverage::Covered("session.open")),
    ("new-session", Coverage::Covered("ui.action")),
    ("focus-worktree-gate", Coverage::Covered("worktree.list")),
    ("close-session", Coverage::Covered("ui.action")),
    ("focus-pane-left", Coverage::Covered("pane.focus")),
    ("focus-pane-right", Coverage::Covered("pane.focus")),
    ("open-tab-in-pane", Coverage::Covered("pane.split")),
    ("close-pane", Coverage::Covered("ui.action")),
    (
        "project-1",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    (
        "project-2",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    (
        "project-3",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    (
        "project-4",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    (
        "project-5",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    (
        "project-6",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    (
        "project-7",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    (
        "project-8",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    (
        "project-9",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    ("add-workspace", Coverage::Covered("ui.action")),
    ("next-tab", Coverage::Covered("ui.action")),
    ("prev-tab", Coverage::Covered("ui.action")),
    ("save-file", Coverage::Covered("ui.action")),
    ("close-tab", Coverage::Covered("ui.action")),
    ("reopen-tab", Coverage::Covered("ui.action")),
    ("open-plan", Coverage::Covered("ui.action")),
    ("open-files", Coverage::Covered("ui.action")),
    ("terminal-find", Coverage::Covered("session.search-output")),
    ("open-diff", Coverage::Covered("ui.action")),
    ("open-spec", Coverage::Covered("ui.action")),
    ("open-git", Coverage::Covered("ui.action")),
    ("open-browser", Coverage::Covered("ui.action")),
    ("open-obsidian-finder", Coverage::Covered("ui.action")),
    ("open-clickup", Coverage::Frozen),
    (
        "browser-focus-url",
        Coverage::NotAgentFacing("focus or navigation inside the window"),
    ),
    (
        "browser-agent-stop",
        Coverage::NotAgentFacing("the user's kill switch for the agent's browser access"),
    ),
    ("toggle-file-picker", Coverage::Covered("ui.action")),
    ("toggle-activity", Coverage::Covered("ui.action")),
    ("open-linear", Coverage::Covered("ui.action")),
    ("open-crosssession", Coverage::Covered("ui.action")),
    (
        "open-agent-activity",
        Coverage::NotAgentFacing("opens the activity panel for the human"),
    ),
    ("open-artifacts", Coverage::Covered("ui.action")),
    ("toggle-scratchpad", Coverage::Covered("ui.action")),
    ("obsidian-quick-capture", Coverage::Covered("ui.action")),
    ("obsidian-vault-search", Coverage::Covered("ui.action")),
    ("toggle-annotations", Coverage::Covered("ui.action")),
    ("revise-or-resolve", Coverage::Covered("ui.action")),
    (
        "toggle-translation",
        Coverage::NotAgentFacing("spends the user's model quota"),
    ),
    ("toggle-annotation-mode", Coverage::Covered("ui.action")),
    ("expand-zen", Coverage::Covered("ui.action")),
    ("fullscreen-terminal", Coverage::Covered("ui.action")),
    ("open-ide", Coverage::Covered("ui.action")),
    ("ship-session", Coverage::Covered("ui.action")),
    ("rename-branch", Coverage::Covered("ui.action")),
    ("clear-completed-tasks", Coverage::Covered("ui.action")),
    ("complete-merge", Coverage::Covered("ui.action")),
    ("push-session", Coverage::Covered("ui.action")),
    ("command-palette", Coverage::Covered("palette.set")),
    ("open-settings", Coverage::Covered("ui.action")),
    ("open-getting-started", Coverage::Covered("ui.action")),
    ("provider-status-claude", Coverage::Covered("ui.action")),
    ("provider-status-openai", Coverage::Covered("ui.action")),
    ("text-size-increase", Coverage::Covered("ui.action")),
    ("text-size-decrease", Coverage::Covered("ui.action")),
    ("text-size-reset", Coverage::Covered("ui.action")),
];

#[cfg(test)]
pub(crate) fn parse_handler_names(src: &str) -> Vec<String> {
    let Some(start) = src.find("generate_handler![") else {
        return Vec::new();
    };
    let block = &src[start + "generate_handler![".len()..];
    let block = block.split("])").next().unwrap_or(block);
    let mut names = Vec::new();
    for line in block.lines() {
        let code = line.split("//").next().unwrap_or("");
        for token in code.split(|c: char| c == ',' || c.is_whitespace()) {
            let last = token.rsplit("::").next().unwrap_or("");
            if !last.is_empty() && last.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                names.push(last.to_string());
            }
        }
    }
    names
}

#[cfg(test)]
#[path = "coverage_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "coverage_sessions_tests.rs"]
mod sessions_tests;

#[cfg(test)]
#[path = "coverage_ui_actions_tests.rs"]
mod ui_actions_tests;

#[cfg(test)]
#[path = "coverage_git_files_tests.rs"]
mod git_files_tests;

#[cfg(test)]
#[path = "coverage_integrations_tests.rs"]
mod integrations_tests;
