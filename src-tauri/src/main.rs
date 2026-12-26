#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use clap::Parser;
use nergal::cli::{Cli, Commands, HookAction};

fn main() {
    // clap parses argv[1] as a subcommand and aborts on URLs; skipping it lets
    // tauri-plugin-{deep-link,single-instance} read the URL from env::args.
    if std::env::args()
        .nth(1)
        .is_some_and(|a| a.starts_with("nergal://"))
    {
        nergal::run();
        return;
    }

    let cli = Cli::parse();

    match cli.command {
        None => nergal::run(),

        Some(Commands::Hook { action }) => {
            // Always derive the socket path from the per-user IPC resolver
            // (same getuid()-keyed path the GUI binds). The config path is
            // only a fallback in case the resolver fails (misconfigured host).
            let socket_path = nergal::platform::hook_socket_path().unwrap_or_else(|e| {
                eprintln!("nergal: IPC dir resolver failed: {e:#}; using config path");
                nergal::config::Config::load().hook_socket_path.clone()
            });

            match action {
                HookAction::Send { args } => {
                    let agent = nergal::hooks::cli::agent_tag_from_args(&args);
                    match nergal::hooks::cli::send_hook_event(&socket_path, agent.as_deref()) {
                        Ok(
                            nergal::hooks::cli::Outcome::Sent | nergal::hooks::cli::Outcome::Quiet,
                        ) => {}
                        Err(e) => {
                            eprintln!("nergal hook send: {e:#}");
                            std::process::exit(1);
                        }
                    }
                }
                HookAction::InjectEdits => {
                    if let Err(e) = nergal::hooks::cli::inject_edits() {
                        eprintln!("nergal hook inject-edits: {e:#}");
                        std::process::exit(1);
                    }
                }
                HookAction::PlanReview => {
                    if let Err(e) = nergal::hooks::cli::plan_review(&socket_path) {
                        eprintln!("nergal hook plan-review: {e:#}");
                        std::process::exit(1);
                    }
                }
                HookAction::AskUser => {
                    if let Err(e) = nergal::hooks::cli::ask_user(&socket_path) {
                        eprintln!("nergal hook ask-user: {e:#}");
                        std::process::exit(1);
                    }
                }
                HookAction::Notification => {
                    if let Err(e) = nergal::hooks::cli::notification(&socket_path) {
                        eprintln!("nergal hook notification: {e:#}");
                        std::process::exit(1);
                    }
                }
                HookAction::Statusline { silent } => {
                    // Best-effort: a statusline feeder must never break CC's
                    // render loop, so failures are swallowed (logged inside).
                    nergal::hooks::cli::statusline(&socket_path, silent);
                }
                HookAction::Setup => {
                    if let Err(e) = nergal::setup::run() {
                        eprintln!("nergal hook setup: {e:#}");
                        std::process::exit(1);
                    }
                }
            }
        }

        Some(Commands::RescanAgents) => {
            let socket_path = nergal::platform::hook_socket_path().unwrap_or_else(|e| {
                eprintln!("nergal: IPC dir resolver failed: {e:#}; using config path");
                nergal::config::Config::load().hook_socket_path.clone()
            });
            if let Err(e) = nergal::hooks::cli::send_rescan_agents(&socket_path) {
                eprintln!("nergal rescan-agents: {e:#}");
                std::process::exit(1);
            }
        }

        Some(Commands::PostSession) => {
            if let Err(e) = nergal::obsidian::post_session::run() {
                eprintln!("nergal post-session: {e:#}");
                std::process::exit(1);
            }
        }

        Some(Commands::Ctl { argv }) => {
            std::process::exit(nergal::ctl::client::run(argv));
        }

        Some(Commands::Mcp) => {
            if let Err(e) = nergal::mcp::shim::run() {
                eprintln!("nergal mcp: {e:#}");
                std::process::exit(1);
            }
        }
    }
}

#[cfg(test)]
#[path = "main_cli_tests.rs"]
mod main_cli_tests;

#[cfg(test)]
#[path = "main_retired_subcommand_tests.rs"]
mod retired_subcommand_tests;
