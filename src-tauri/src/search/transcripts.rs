//! Short, masked fragments of Claude Code conversations for `search.global`.

use std::ops::Range;
use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Value, json};

pub(crate) struct TranscriptRequest {
    pub root: PathBuf,
    pub text: String,
}

impl TranscriptRequest {
    pub(crate) fn new(root: PathBuf, text: &str) -> Self {
        Self {
            root,
            text: text.to_string(),
        }
    }
}

pub(crate) fn search(
    _request: &TranscriptRequest,
    _expired: &dyn Fn() -> bool,
    _detector: &dyn Fn(&str) -> anyhow::Result<Vec<Range<usize>>>,
) -> anyhow::Result<Value> {
    Ok(json!({"results": [], "total": 0, "searched": 0, "eligible": 0, "truncated": false}))
}

/// The whole answer of a call that began at `started`: the hits of the other scopes and the
/// transcript part, which gets the time that is left.
pub(crate) fn answer(
    hits: Value,
    request: &TranscriptRequest,
    _started: Instant,
    detector: &dyn Fn(&str) -> anyhow::Result<Vec<Range<usize>>>,
) -> anyhow::Result<Value> {
    let transcripts = search(request, &|| false, detector)?;
    Ok(json!({"hits": hits, "transcripts": transcripts}))
}

#[cfg(test)]
#[path = "transcripts_tests.rs"]
mod tests;
