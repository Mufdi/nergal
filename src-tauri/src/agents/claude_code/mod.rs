//! Claude Code adapter scaffolding.
//!
//! Submodules carry the existing CC-specific logic (transcript watcher, plan
//! watcher / manager, cost extraction, transcript→tasks parser) moved from
//! the top-level `claude::` and `tasks::transcript_parser` modules. The
//! [`ClaudeCodeAdapter`] wrapper that implements [`super::AgentAdapter`]
//! lands in a follow-up commit; this module exists today only to host the
//! moved files at their new path.

pub mod adapter;
pub(crate) mod artifacts;
pub mod background;
pub mod conversation;
pub mod cost;
pub(crate) mod default_mode;
pub mod plan;
pub mod plans_path;
pub mod subagent_transcript;
pub mod tasks_parser;
pub mod transcript;

#[cfg(test)]
#[path = "artifacts_tests.rs"]
pub(crate) mod artifacts_tests;

#[cfg(test)]
#[path = "artifact_history_tests.rs"]
pub(crate) mod artifact_history_tests;

#[cfg(test)]
#[path = "artifact_history_review_tests.rs"]
mod artifact_history_review_tests;

#[cfg(test)]
#[path = "conversation_tests.rs"]
mod conversation_tests;

#[cfg(test)]
#[path = "conversation_continuation_tests.rs"]
mod conversation_continuation_tests;

#[cfg(test)]
#[path = "conversation_chain_tests.rs"]
mod conversation_chain_tests;

pub use adapter::ClaudeCodeAdapter;
pub use plans_path::resolve_cc_plans_directory;
