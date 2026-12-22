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

const UPDATE_CHECK: &str = "check_for_update_on_startup=false";

const RESUME_MODES: [Option<&str>; 3] = [Some("abc-uuid"), Some("continue"), Some("resume_pick")];

const EVERY_MODE: [Option<&str>; 4] = [
    None,
    Some("abc-uuid"),
    Some("continue"),
    Some("resume_pick"),
];

fn count_update_check_pairs(args: &[String]) -> usize {
    args.windows(2)
        .filter(|w| w[0] == "-c" && w[1] == UPDATE_CHECK)
        .count()
}

fn without_config_pairs(args: &[String]) -> Vec<String> {
    let mut rest = args;
    while rest.first().is_some_and(|a| a == "-c") {
        rest = &rest[2..];
    }
    rest.to_vec()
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
fn a_config_that_enables_the_tool_passes_the_flag() {
    assert_eq!(
        update_plan_args(Some("[tools.update_plan]\nenabled = true\n")),
        flag()
    );
}

#[test]
fn a_missing_or_malformed_config_enables_update_plan() {
    let cases = [
        None,
        Some(""),
        Some("model = \"gpt-5\"\n[tools.other]\nenabled = false\n[tools.update_plan]\nnote = 1\n"),
        Some("[tools.update_plan\nenabled = "),
    ];
    for config in cases {
        assert_eq!(update_plan_args(config), flag(), "{config:?}");
    }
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
fn a_fresh_launch_enables_update_plan() {
    let args = launch(None, None);
    assert_eq!(count_pairs(&args), 1, "{args:?}");
}

#[test]
fn a_resume_enables_update_plan() {
    for resume in RESUME_MODES {
        let args = launch(resume, None);
        assert_eq!(count_pairs(&args), 1, "{args:?}");
        assert!(
            position(&args, FLAG[1]) < position(&args, "resume"),
            "{args:?}"
        );
    }
}

#[test]
fn a_fresh_launch_skips_the_update_dialog() {
    let args = launch(None, None);
    assert_eq!(count_update_check_pairs(&args), 1, "{args:?}");
}

#[test]
fn a_resume_skips_the_update_dialog() {
    for resume in RESUME_MODES {
        let args = launch(resume, None);
        assert_eq!(count_update_check_pairs(&args), 1, "{args:?}");
        assert!(
            position(&args, UPDATE_CHECK) < position(&args, "resume"),
            "{args:?}"
        );
    }
}

#[test]
fn an_explicit_update_check_choice_is_left_alone() {
    for config in [
        "check_for_update_on_startup = true\n",
        "check_for_update_on_startup = false\n",
    ] {
        for resume in EVERY_MODE {
            let args = launch(resume, Some(config));
            assert!(
                !args
                    .iter()
                    .any(|a| a.starts_with("check_for_update_on_startup")),
                "{config:?} {resume:?} {args:?}"
            );
            assert_eq!(count_pairs(&args), 1, "{config:?} {resume:?} {args:?}");
        }
    }
}

#[test]
fn a_malformed_update_check_choice_still_skips_the_dialog() {
    for config in [
        "[check_for_update_on_startup\n",
        "check_for_update_on_startup = \"true\"\n",
        "[tools]\ncheck_for_update_on_startup = true\n",
    ] {
        let args = launch(None, Some(config));
        assert_eq!(count_update_check_pairs(&args), 1, "{config:?} {args:?}");
    }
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
fn an_explicit_opt_out_is_respected() {
    for config in [
        "[tools.update_plan]\nenabled = false\n",
        "tools.update_plan.enabled = false\n",
        "[tools]\nupdate_plan = { enabled = false }\n",
    ] {
        for resume in EVERY_MODE {
            let args = launch(resume, Some(config));
            assert_eq!(count_pairs(&args), 0, "{config:?} {resume:?} {args:?}");
            assert_eq!(
                count_update_check_pairs(&args),
                1,
                "{config:?} {resume:?} {args:?}"
            );
        }
    }
}

#[test]
fn the_flag_does_not_change_the_rest_of_the_argv() {
    let with = launch(Some("abc-uuid"), None);
    let without = launch(Some("abc-uuid"), Some("tools.update_plan.enabled = false"));
    assert_eq!(without_config_pairs(&with), without_config_pairs(&without));
}

type LaunchCase = (
    &'static str,
    Option<&'static str>,
    PermissionPreset,
    &'static str,
    &'static [&'static str],
);

#[test]
fn every_launch_form_keeps_its_arguments_after_the_config_pairs() {
    use PermissionPreset::{AcceptEdits, Bypass, Default};
    const NEW: &str = "codex-cli 0.173.0";
    const OLD: &str = "codex-cli 0.155.1";
    const ID: &str = "0199a1b2-0000-7000-8000-000000000001";
    let cases: [LaunchCase; 10] = [
        (
            "Fresh launch carries --no-daemon",
            None,
            Default,
            NEW,
            &["--no-daemon"],
        ),
        (
            "Resume forms carry --no-daemon: last",
            Some("continue"),
            Default,
            NEW,
            &["--no-daemon", "resume", "--last"],
        ),
        (
            "Resume forms carry --no-daemon: picker",
            Some("resume_pick"),
            Default,
            NEW,
            &["--no-daemon", "resume"],
        ),
        (
            "Resume invokes codex resume",
            Some(ID),
            Default,
            NEW,
            &["--no-daemon", "resume", ID],
        ),
        (
            "Stored thread id resumes that thread",
            Some(ID),
            Bypass,
            NEW,
            &["--no-daemon", "resume", ID],
        ),
        (
            "Manual reopen without a thread id is unchanged",
            Some("continue"),
            Bypass,
            NEW,
            &["--no-daemon", "resume", "--last"],
        ),
        (
            "Permission presets keep their flags: accept edits",
            None,
            AcceptEdits,
            NEW,
            &[
                "--no-daemon",
                "--ask-for-approval",
                "never",
                "--sandbox",
                "workspace-write",
            ],
        ),
        (
            "Permission presets keep their flags: bypass",
            None,
            Bypass,
            NEW,
            &["--no-daemon", "--dangerously-bypass-approvals-and-sandbox"],
        ),
        (
            "An older Codex gets no --no-daemon",
            None,
            Default,
            OLD,
            &[],
        ),
        (
            "An older Codex gets no --no-daemon: resume",
            Some("continue"),
            Default,
            OLD,
            &["resume", "--last"],
        ),
    ];
    for (name, resume, preset, version, expected) in cases {
        let args = codex_launch_args(resume, preset, Some(version), None);
        assert_eq!(without_config_pairs(&args), expected, "{name}");
    }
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
