#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumeGate {
    Resume,
    StopThenResume,
    Refuse(String),
}

pub fn resume_gate(agents_json: &str, conversation_id: &str) -> ResumeGate {
    let Ok(serde_json::Value::Array(entries)) = serde_json::from_str(agents_json) else {
        return ResumeGate::Resume;
    };
    let held = entries.iter().find(|e| {
        e.get("kind").and_then(|v| v.as_str()) == Some("background")
            && e.get("sessionId").and_then(|v| v.as_str()) == Some(conversation_id)
    });
    match held {
        None => ResumeGate::Resume,
        Some(e) if e.get("status").and_then(|v| v.as_str()) == Some("busy") => {
            ResumeGate::Refuse(busy_background_error(conversation_id))
        }
        Some(_) => ResumeGate::StopThenResume,
    }
}

pub fn busy_background_error(conversation_id: &str) -> String {
    format!(
        "This session is running a turn in Claude Code's background. Wait for it to finish, or run `claude stop {conversation_id}` and open it again."
    )
}

pub fn background_check_target(is_claude_code: bool, resume_id: Option<&str>) -> Option<&str> {
    match resume_id {
        Some(id) if is_claude_code && id != "resume_pick" && id != "continue" => Some(id),
        _ => None,
    }
}

/// `claude stop` is addressed by the entry's short id from the listing; the full
/// conversation id is only the fallback when the entry carries none.
fn stop_target(agents_json: &str, conversation_id: &str) -> String {
    serde_json::from_str::<serde_json::Value>(agents_json)
        .ok()
        .and_then(|v| {
            v.as_array()?
                .iter()
                .find(|e| {
                    e.get("kind").and_then(|k| k.as_str()) == Some("background")
                        && e.get("sessionId").and_then(|k| k.as_str()) == Some(conversation_id)
                })?
                .get("id")?
                .as_str()
                .map(str::to_string)
        })
        .unwrap_or_else(|| conversation_id.to_string())
}

pub async fn release_background_copy(
    binary: &std::path::Path,
    conversation_id: &str,
) -> Result<(), String> {
    use std::time::Duration;
    let json = match run_claude(binary, &["agents", "--json"], Duration::from_secs(3)).await {
        Some(out) => out,
        None => return Ok(()),
    };
    match resume_gate(&json, conversation_id) {
        ResumeGate::Resume => Ok(()),
        ResumeGate::Refuse(msg) => Err(msg),
        ResumeGate::StopThenResume => {
            let target = stop_target(&json, conversation_id);
            if run_claude(binary, &["stop", &target], Duration::from_secs(5))
                .await
                .is_none()
            {
                tracing::warn!("claude stop failed for the background copy; resuming anyway");
                return Ok(());
            }
            let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
            while tokio::time::Instant::now() < deadline {
                match run_claude(binary, &["agents", "--json"], Duration::from_secs(3)).await {
                    Some(out) if resume_gate(&out, conversation_id) != ResumeGate::Resume => {}
                    _ => break,
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            Ok(())
        }
    }
}

/// Runs with the Nergal process env on purpose: the agent env sets
/// CLAUDE_CODE_DISABLE_AGENT_VIEW, which would make the listing refuse.
async fn run_claude(
    binary: &std::path::Path,
    args: &[&str],
    timeout: std::time::Duration,
) -> Option<String> {
    use crate::platform_spawn::NoWindow;
    let mut cmd = tokio::process::Command::new(binary);
    cmd.no_window()
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    let out = match tokio::time::timeout(timeout, cmd.output()).await {
        Ok(Ok(out)) if out.status.success() => out,
        Ok(Ok(out)) => {
            tracing::warn!("claude {args:?} exited with {}", out.status);
            return None;
        }
        Ok(Err(e)) => {
            tracing::warn!("claude {args:?} failed to run: {e}");
            return None;
        }
        Err(_) => {
            tracing::warn!("claude {args:?} timed out");
            return None;
        }
    };
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
#[path = "background_tests.rs"]
mod background_tests;
