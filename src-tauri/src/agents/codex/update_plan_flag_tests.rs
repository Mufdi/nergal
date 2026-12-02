use super::*;
use crate::models::PermissionPreset;

const FLAG: [&str; 2] = ["-c", "tools.update_plan.enabled=true"];

fn flag() -> Vec<String> {
    FLAG.iter().map(|s| s.to_string()).collect()
}

fn count_pairs(args: &[String]) -> usize {
    args.windows(2)
        .filter(|w| w[0] == FLAG[0] && w[1] == FLAG[1])
        .count()
}

fn position(args: &[String], item: &str) -> Option<usize> {
    args.iter().position(|a| a == item)
}

fn launch(resume: Option<&str>, config: Option<&str>) -> Vec<String> {
    codex_launch_args(
        resume,
        PermissionPreset::Default,
        Some("codex-cli 0.173.0"),
        config,
    )
}

#[test]
fn a_missing_config_passes_the_flag() {
    assert_eq!(update_plan_args(None), flag());
}

#[test]
fn an_empty_config_passes_the_flag() {
    assert_eq!(update_plan_args(Some("")), flag());
}

#[test]
fn a_config_that_enables_the_tool_passes_the_flag() {
    assert_eq!(
        update_plan_args(Some("[tools.update_plan]\nenabled = true\n")),
        flag()
    );
}

#[test]
fn a_config_without_the_key_passes_the_flag() {
    let text = "model = \"gpt-5\"\n[tools.other]\nenabled = false\n[tools.update_plan]\nnote = 1\n";
    assert_eq!(update_plan_args(Some(text)), flag());
}

#[test]
fn a_malformed_config_passes_the_flag() {
    assert_eq!(
        update_plan_args(Some("[tools.update_plan\nenabled = ")),
        flag()
    );
}

#[test]
fn a_table_that_disables_the_tool_passes_no_flag() {
    let text = "[tools.update_plan]\nenabled = false\n";
    assert!(update_plan_args(Some(text)).is_empty());
}

#[test]
fn dotted_keys_that_disable_the_tool_pass_no_flag() {
    assert!(update_plan_args(Some("tools.update_plan.enabled = false\n")).is_empty());
}

#[test]
fn a_nested_dotted_key_under_tools_that_disables_the_tool_passes_no_flag() {
    let text = "[tools]\nupdate_plan.enabled = false\n";
    assert!(update_plan_args(Some(text)).is_empty());
}

#[test]
fn an_inline_table_that_disables_the_tool_passes_no_flag() {
    let text = "[tools]\nupdate_plan = { enabled = false }\n";
    assert!(update_plan_args(Some(text)).is_empty());
}

#[test]
fn only_a_boolean_false_counts_as_an_explicit_disable() {
    assert_eq!(
        update_plan_args(Some("[tools.update_plan]\nenabled = \"false\"\n")),
        flag()
    );
}

#[test]
fn a_fresh_launch_carries_the_flag_once() {
    let args = launch(None, None);
    assert_eq!(count_pairs(&args), 1, "{args:?}");
}

#[test]
fn a_resume_by_id_carries_the_flag_before_the_subcommand() {
    let args = launch(Some("abc-uuid"), None);
    assert_eq!(count_pairs(&args), 1, "{args:?}");
    let flag_at = position(&args, "-c").unwrap_or(usize::MAX);
    let resume_at = position(&args, "resume").unwrap_or(0);
    assert!(flag_at < resume_at, "{args:?}");
}

#[test]
fn a_resume_last_carries_the_flag_before_the_subcommand() {
    let args = launch(Some("continue"), None);
    assert_eq!(count_pairs(&args), 1, "{args:?}");
    let flag_at = position(&args, "-c").unwrap_or(usize::MAX);
    let resume_at = position(&args, "resume").unwrap_or(0);
    assert!(flag_at < resume_at, "{args:?}");
}

#[test]
fn a_resume_picker_carries_the_flag_before_the_subcommand() {
    let args = launch(Some("resume_pick"), None);
    assert_eq!(count_pairs(&args), 1, "{args:?}");
    let flag_at = position(&args, "-c").unwrap_or(usize::MAX);
    let resume_at = position(&args, "resume").unwrap_or(0);
    assert!(flag_at < resume_at, "{args:?}");
}

#[test]
fn the_flag_rides_with_the_permission_preset_flags() {
    let args = codex_launch_args(
        None,
        PermissionPreset::Bypass,
        Some("codex-cli 0.173.0"),
        None,
    );
    assert_eq!(count_pairs(&args), 1, "{args:?}");
    assert!(
        args.iter()
            .any(|a| a == "--dangerously-bypass-approvals-and-sandbox")
    );
}

#[test]
fn an_explicit_disable_removes_the_flag_from_every_launch_mode() {
    let config = Some("[tools.update_plan]\nenabled = false\n");
    for resume in [
        None,
        Some("continue"),
        Some("resume_pick"),
        Some("abc-uuid"),
    ] {
        let args = launch(resume, config);
        assert_eq!(count_pairs(&args), 0, "{resume:?} {args:?}");
        assert!(!args.iter().any(|a| a == "-c"), "{resume:?} {args:?}");
    }
}

#[test]
fn the_flag_does_not_change_the_rest_of_the_argv() {
    let with = launch(Some("abc-uuid"), None);
    let without = launch(Some("abc-uuid"), Some("tools.update_plan.enabled = false"));
    let stripped: Vec<String> = {
        let mut out = Vec::new();
        let mut i = 0;
        while i < with.len() {
            if with[i] == "-c" {
                i += 2;
                continue;
            }
            out.push(with[i].clone());
            i += 1;
        }
        out
    };
    assert_eq!(stripped, without);
}

#[test]
fn codex_home_decides_the_config_path() {
    let path = resolve_codex_config_path(Some(OsString::from("/cx")), Some(PathBuf::from("/u")));
    assert_eq!(path, Some(PathBuf::from("/cx/config.toml")));
}

#[test]
fn an_empty_codex_home_falls_back_to_the_home_directory() {
    let path = resolve_codex_config_path(Some(OsString::new()), Some(PathBuf::from("/h")));
    assert_eq!(path, Some(PathBuf::from("/h/.codex/config.toml")));
}

#[test]
fn no_codex_home_and_no_home_directory_gives_no_path() {
    assert_eq!(resolve_codex_config_path(None, None), None);
}
