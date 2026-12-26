use std::future::Future;
use std::time::Duration;

use super::launch_args::{codex_config_text, update_check_choice};
use crate::platform_spawn::NoWindow;

const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/openai/codex/releases/latest";
/// About ten times a real Codex release answer, which lists some 200 assets.
const MAX_RELEASE_BYTES: usize = 4 * 1024 * 1024;

fn version_triple(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.split('.').map(|part| part.parse::<u64>().ok());
    let triple = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(triple)
}

pub(crate) fn newer_codex_release(installed: &str, tag: &str) -> Option<String> {
    let current = installed
        .split_whitespace()
        .find(|token| token.starts_with(|c: char| c.is_ascii_digit()))?;
    let latest = version_triple(tag.strip_prefix("rust-v")?)?;
    let (major, minor, patch) = latest;
    (latest > version_triple(current)?).then(|| format!("{major}.{minor}.{patch}"))
}

pub(crate) async fn find_codex_update<F, Fut>(
    installed: Option<&str>,
    config_text: Option<&str>,
    fetch_tag: F,
) -> Option<String>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<String, String>>,
{
    let installed = installed?;
    if update_check_choice(config_text) == Some(false) {
        return None;
    }
    match fetch_tag().await {
        Ok(tag) => newer_codex_release(installed, &tag),
        Err(error) => {
            tracing::debug!("codex release lookup failed: {error}");
            None
        }
    }
}

async fn installed_version() -> Option<String> {
    let binary = which::which("codex").ok()?;
    let mut cmd = tokio::process::Command::new(binary);
    cmd.no_window()
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    let out = tokio::time::timeout(Duration::from_secs(5), cmd.output())
        .await
        .ok()?
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
}

async fn fetch_latest_tag() -> Result<String, String> {
    let client = crate::http_client::builder()
        .user_agent(crate::updater::USER_AGENT)
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| format!("http client: {e}"))?;
    let mut resp = client
        .get(LATEST_RELEASE_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| e.to_string())?;
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        if body.len() + chunk.len() > MAX_RELEASE_BYTES {
            return Err("release answer is too large".to_string());
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice::<Release>(&body)
        .map(|release| release.tag_name)
        // The serde error quotes the remote value, up to the whole body.
        .map_err(|_| "unreadable release answer".to_string())
}

#[tauri::command]
pub async fn check_codex_update() -> Option<String> {
    let installed = installed_version().await;
    find_codex_update(
        installed.as_deref(),
        codex_config_text().as_deref(),
        fetch_latest_tag,
    )
    .await
}

#[cfg(test)]
#[path = "update_check_tests.rs"]
mod tests;
