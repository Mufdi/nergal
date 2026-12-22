const LAUNCHER_IDENTITY_ENV: [&str; 16] = [
    "CLAUDECODE",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_BRIDGE_SESSION_ID",
    "CLAUDE_PID",
    "AI_AGENT",
    "CLAUDE_EFFORT",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_CODE_CHILD_NOTES_DIR",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_STARTER_READS_FOLDER_SETTINGS",
    "NERGAL_SESSION_ID",
    "NERGAL_AGENT_ID",
];

/// Nergal started from a Claude Code shell would hand that session's identity to every child.
pub(crate) fn clear() {
    for key in LAUNCHER_IDENTITY_ENV {
        // SAFETY: called by the first statement of `run()`, before any thread exists that could
        // be reading the environment.
        unsafe {
            std::env::remove_var(key);
        }
    }
}

#[cfg(test)]
#[path = "launcher_env_tests.rs"]
mod tests;
