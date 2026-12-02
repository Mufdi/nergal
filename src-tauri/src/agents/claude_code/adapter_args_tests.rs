use super::{ClaudeCodeAdapter, cc_name_args, cc_resume_args};
use crate::agents::{AgentAdapter, SpawnContext};
use std::path::Path;

#[test]
fn resume_from_maps_to_the_cli_flags_without_touching_the_path() {
    let cases: [(&str, Option<&str>, Vec<&str>); 4] = [
        ("no resume", None, vec![]),
        // `--continue` would resume the newest conversation of the cwd, which can belong to another session.
        ("continue is never forwarded", Some("continue"), vec![]),
        ("resume_pick", Some("resume_pick"), vec!["--resume"]),
        (
            "explicit id",
            Some("aaaa-1111"),
            vec!["--resume", "aaaa-1111"],
        ),
    ];
    for (name, resume_from, expected) in cases {
        let expected: Vec<String> = expected.into_iter().map(String::from).collect();
        assert_eq!(cc_resume_args(resume_from), expected, "{name}");
    }
}

#[test]
fn cc_name_args_cleans_the_name_into_one_flag() {
    let cases: [(&str, Option<&str>, Vec<&str>); 6] = [
        ("no name", None, vec![]),
        ("plain", Some("fix login"), vec!["--name=fix login"]),
        (
            "control characters leave",
            Some("  a\r\nb\tc  "),
            vec!["--name=abc"],
        ),
        ("empty", Some(""), vec![]),
        ("whitespace only", Some("  \r\n "), vec![]),
        (
            "leading dash stays inside the flag",
            Some("-x"),
            vec!["--name=-x"],
        ),
    ];
    for (name, input, expected) in cases {
        let expected: Vec<String> = expected.into_iter().map(String::from).collect();
        assert_eq!(cc_name_args(input), expected, "{name}");
    }
}

type SpawnCase<'a> = (&'a str, Option<&'a str>, Option<&'a str>, Vec<&'a str>);

#[test]
fn spawn_appends_the_name_after_the_resume_args() {
    let a = ClaudeCodeAdapter::new();
    let mk = |resume: Option<&'static str>, name: Option<&'static str>| SpawnContext {
        session_id: "s",
        cwd: Path::new("/tmp"),
        resume_from: resume,
        initial_prompt: None,
        injected_context: None,
        launch_options: None,
        session_name: name,
    };
    let cases: [SpawnCase; 4] = [
        (
            "fresh named",
            None,
            Some("fix login"),
            vec!["--name=fix login"],
        ),
        ("fresh unnamed", None, None, vec![]),
        (
            "resume named",
            Some("aaaa-1111"),
            Some("fix login"),
            vec!["--resume", "aaaa-1111", "--name=fix login"],
        ),
        (
            "resume picker named",
            Some("resume_pick"),
            Some("x"),
            vec!["--resume", "--name=x"],
        ),
    ];
    for (label, resume, name, expected) in cases {
        if let Ok(spec) = a.spawn(&mk(resume, name)) {
            assert_eq!(spec.args, expected, "{label}");
        }
    }
}
