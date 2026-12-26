use std::path::PathBuf;

use serde::Serialize;

use crate::ctl::bridge::check_respond_origin;

#[derive(Debug, Serialize)]
pub struct GuideSkillPaths {
    claude: Option<String>,
    codex: Option<String>,
}

#[tauri::command]
pub async fn install_guide_skill(webview: tauri::Webview) -> Result<GuideSkillPaths, String> {
    check_respond_origin(webview.label())?;
    let paths = tauri::async_runtime::spawn_blocking(|| {
        crate::agent_skill::production_targets()
            .map(|targets| crate::agent_skill::install_guide(&targets))
    })
    .await
    .map_err(|e| format!("installing the guide skill: {e}"))?
    .ok_or("the home directory is unknown")?;
    let text = |path: Option<PathBuf>| path.map(|p| p.to_string_lossy().into_owned());
    Ok(GuideSkillPaths {
        claude: text(paths.claude),
        codex: text(paths.codex),
    })
}
