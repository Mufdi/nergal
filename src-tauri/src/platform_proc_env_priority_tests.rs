use super::first_env_by_priority;

const NERGAL: &str = "NERGAL_SESSION_ID";
const CLAUDE: &str = "CLAUDE_CODE_SESSION_ID";

#[test]
fn key_priority_beats_ancestor_distance() {
    // (case, ancestors nearest first, expected value)
    let cases: [(&str, &[&[&str]], Option<&str>); 6] = [
        (
            "later key listed first in the same process",
            &[&["CLAUDE_CODE_SESSION_ID=foreign", "NERGAL_SESSION_ID=own"]],
            Some("own"),
        ),
        (
            "first key on the grandparent, later key on the parent",
            &[
                &["CLAUDE_CODE_SESSION_ID=foreign"],
                &["NERGAL_SESSION_ID=own"],
            ],
            Some("own"),
        ),
        (
            "only the later key",
            &[&["PATH=/bin", "CLAUDE_CODE_SESSION_ID=claude"]],
            Some("claude"),
        ),
        (
            "empty first key falls through",
            &[&["NERGAL_SESSION_ID=", "CLAUDE_CODE_SESSION_ID=claude"]],
            Some("claude"),
        ),
        (
            "nearest ancestor wins for one key",
            &[&["NERGAL_SESSION_ID=near"], &["NERGAL_SESSION_ID=far"]],
            Some("near"),
        ),
        ("no key anywhere", &[&["PATH=/bin"], &[]], None),
    ];

    for (case, ancestors, expected) in cases {
        let chain: Vec<Vec<String>> = ancestors
            .iter()
            .map(|env| env.iter().map(|entry| entry.to_string()).collect())
            .collect();

        let found = first_env_by_priority(&chain, &[NERGAL, CLAUDE]);

        assert_eq!(found.as_deref(), expected, "{case}");
    }
}
