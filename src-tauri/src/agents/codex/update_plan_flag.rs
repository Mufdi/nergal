use std::ffi::OsString;
use std::path::PathBuf;

const ENABLE_FLAG: [&str; 2] = ["-c", "tools.update_plan.enabled=true"];

/// Codex 0.152+ ships `update_plan` disabled, so without the flag no plan ever reaches the
/// hooks. Only an explicit boolean `false` in the user's config opts out.
pub(crate) fn update_plan_args(config_text: Option<&str>) -> Vec<String> {
    let opted_out = config_text
        .and_then(|text| text.parse::<toml::Table>().ok())
        .and_then(|table| {
            table
                .get("tools")?
                .get("update_plan")?
                .get("enabled")?
                .as_bool()
        })
        == Some(false);
    if opted_out {
        Vec::new()
    } else {
        ENABLE_FLAG.iter().map(|s| (*s).to_string()).collect()
    }
}

pub(crate) fn resolve_codex_config_path(
    codex_home: Option<OsString>,
    home: Option<PathBuf>,
) -> Option<PathBuf> {
    match codex_home.filter(|v| !v.is_empty()) {
        Some(dir) => Some(PathBuf::from(dir).join("config.toml")),
        None => home.map(|h| h.join(".codex").join("config.toml")),
    }
}

pub(crate) fn codex_config_text() -> Option<String> {
    let path = resolve_codex_config_path(std::env::var_os("CODEX_HOME"), dirs::home_dir())?;
    std::fs::read_to_string(path).ok()
}

pub(crate) fn codex_launch_args(
    resume_from: Option<&str>,
    preset: crate::models::PermissionPreset,
    version: Option<&str>,
    config_text: Option<&str>,
) -> Vec<String> {
    let mut args = update_plan_args(config_text);
    args.extend(super::adapter::codex_args(resume_from, preset, version));
    args
}

#[cfg(test)]
#[path = "update_plan_flag_tests.rs"]
mod tests;
