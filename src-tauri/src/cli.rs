use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "nergal", about = "Desktop wrapper for Claude Code CLI")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Hook subcommands (used by Claude Code hooks config)
    Hook {
        #[command(subcommand)]
        action: HookAction,
    },
    /// Re-run filesystem detection for installed agents and refresh the
    /// running nergal's view of available adapters. Sends a `control`
    /// message to the hook socket; no effect if nergal is not running.
    RescanAgents,
    /// Detached background runner: drain pending session-end markers (MOC +
    /// reverse backlinks). Spawned by the app, not invoked by hand.
    PostSession,
    /// stdio MCP shim: relays JSON-RPC between an agent and the nergal MCP
    /// daemon. Registered into agent MCP configs; not invoked by hand.
    Mcp,
    /// Control the running app from a shell. The whole tail is captured raw;
    /// `ctl::client::parse_ctl_argv` owns flags and `key=value` pairs.
    #[command(disable_help_flag = true, disable_version_flag = true)]
    Ctl {
        #[arg(num_args = 0.., trailing_var_arg = true, allow_hyphen_values = true)]
        argv: Vec<String>,
    },
}

#[derive(Subcommand)]
pub enum HookAction {
    /// Forward a hook event from stdin JSON to the Unix socket
    Send {
        /// Event label (informational only, actual data comes from stdin)
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Inject plan edits into the UserPromptSubmit hook (deprecated)
    InjectEdits,
    /// Synchronous plan review for PermissionRequest[ExitPlanMode] hook
    PlanReview,
    /// Synchronous AskUserQuestion interception via GUI
    AskUser,
    /// Non-blocking Notification forwarder (permission prompts, idle prompts, …)
    Notification,
    /// statusLine reader: parse CC's session snapshot from stdin, forward it to
    /// the GUI as an AgentStatus, and echo a compact line for CC's own TUI.
    /// Cross-platform native replacement for the Linux bash+jq statusline feeder.
    Statusline {
        /// Feed Nergal's status bar only; print nothing in CC's status row.
        #[arg(long)]
        silent: bool,
    },
    /// Configure Claude Code hooks in ~/.claude/settings.json
    Setup,
}
