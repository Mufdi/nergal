use std::ffi::OsString;
use std::path::PathBuf;

pub(crate) fn update_plan_args(_config_text: Option<&str>) -> Vec<String> {
    Vec::new()
}

pub(crate) fn resolve_codex_config_path(
    _codex_home: Option<OsString>,
    _home: Option<PathBuf>,
) -> Option<PathBuf> {
    None
}

pub(crate) fn codex_launch_args(
    resume_from: Option<&str>,
    preset: crate::models::PermissionPreset,
    version: Option<&str>,
    _config_text: Option<&str>,
) -> Vec<String> {
    super::adapter::codex_args(resume_from, preset, version)
}

#[cfg(test)]
#[path = "update_plan_flag_tests.rs"]
mod tests;
