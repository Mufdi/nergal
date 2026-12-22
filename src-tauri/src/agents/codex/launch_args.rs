use std::ffi::OsString;
use std::path::PathBuf;

const ENABLE_FLAG: [&str; 2] = ["-c", "tools.update_plan.enabled=true"];
/// Codex's update dialog holds the session until answered, so a launch prompt never arrives.
const SKIP_UPDATE_CHECK_FLAG: [&str; 2] = ["-c", "check_for_update_on_startup=false"];

/// Codex defaults `tools.update_plan.enabled` to false, so without the flag no plan reaches the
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

/// The user's own boolean, which a command-line `-c` would silently beat.
pub(crate) fn update_check_choice(config_text: Option<&str>) -> Option<bool> {
    config_text?
        .parse::<toml::Table>()
        .ok()?
        .get("check_for_update_on_startup")?
        .as_bool()
}

pub(crate) fn resolve_codex_config_path(
    codex_home: Option<OsString>,
    home: Option<PathBuf>,
) -> Option<PathBuf> {
    super::setup::resolve_codex_home(codex_home, home).map(|dir| dir.join("config.toml"))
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
    if update_check_choice(config_text).is_none() {
        args.extend(SKIP_UPDATE_CHECK_FLAG.map(String::from));
    }
    args.extend(super::adapter::codex_args(resume_from, preset, version));
    args
}

#[cfg(test)]
#[path = "update_plan_flag_tests.rs"]
mod tests;
