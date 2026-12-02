use super::{cc_launch_args, help_lists_name_flag};

type Case<'a> = (&'a str, Option<&'a str>, Option<&'a str>, Vec<&'a str>);

#[test]
fn launch_args_put_the_name_after_the_resume_args() {
    let cases: [Case; 4] = [
        ("fresh", None, Some("fix login"), vec!["--name=fix login"]),
        ("fresh unnamed", None, None, vec![]),
        (
            "resume",
            Some("aaaa-1111"),
            Some("fix login"),
            vec!["--resume", "aaaa-1111", "--name=fix login"],
        ),
        (
            "picker",
            Some("resume_pick"),
            Some("x"),
            vec!["--resume", "--name=x"],
        ),
    ];
    for (label, resume, name, expected) in cases {
        let expected: Vec<String> = expected.into_iter().map(String::from).collect();
        assert_eq!(cc_launch_args(resume, name, true), expected, "{label}");
    }
}

#[test]
fn launch_args_omit_the_name_when_the_cli_lacks_the_flag() {
    assert_eq!(
        cc_launch_args(Some("aaaa-1111"), Some("x"), false),
        vec!["--resume".to_string(), "aaaa-1111".to_string()]
    );
}

#[test]
fn help_parse_finds_the_name_flag_only_as_an_option() {
    let with = "Options:\n  -h, --help   Show help\n  -n, --name <name>   Set a display name\n";
    let without = "Options:\n  -h, --help   Show help\n  --filename <f>   A file\n  --names  x\n";
    assert!(help_lists_name_flag(with));
    assert!(!help_lists_name_flag(without));
    assert!(!help_lists_name_flag(""));
}
