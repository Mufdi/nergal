use super::transcript_support::*;

const PREFIXES: [&str; 22] = [
    "lin_api_",
    "lin_oauth_",
    "sk-",
    "sk_live_",
    "sk_test_",
    "ghp_",
    "gho_",
    "ghs_",
    "ghu_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "xoxa-",
    "xoxb-",
    "xoxp-",
    "xoxr-",
    "npm_",
    "sbp_",
    "AKIA",
    "AIza",
    "ya29.",
    "xsmtpsib-",
];

fn filled(template: &str) -> String {
    template.replace("{V}", &v())
}

fn mixed(length: usize) -> String {
    "Ab1Cd2Ef3".chars().cycle().take(length).collect()
}

fn private_key(kind: &str, body: &[&str], end: bool) -> String {
    let dashes = "-".repeat(5);
    let marker = |edge: &str| format!("{dashes}{edge} {kind} {}{dashes}", "KEY");
    let mut lines = vec![marker("BEGIN")];
    lines.extend(body.iter().map(|line| line.to_string()));
    if end {
        lines.push(marker("END"));
    }
    lines.join("\n")
}

/// Every key form of the scenario, each with the part that must never show.
fn shaped_keys() -> Vec<(String, String)> {
    let mut keys: Vec<(String, String)> = PREFIXES
        .iter()
        .map(|prefix| {
            let key = format!("{prefix}{}", mixed(36));
            (key.clone(), key)
        })
        .collect();
    let jwt = format!(
        "{}{}.{}{}.{}",
        "ey",
        format_args!("J{}", mixed(17)),
        "ey",
        format_args!("J{}", mixed(20)),
        mixed(30)
    );
    keys.push((jwt.clone(), jwt));
    let run = mixed(40);
    keys.push((run.clone(), run));
    let body = mixed(48);
    keys.push((private_key("PRIVATE", &[&body], true), body));
    keys
}

fn assignments() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "export API_KEY={V} then deploy",
            "export API_KEY=*** then deploy",
        ),
        (
            r#"password="two words here" then deploy"#,
            r#"password="***" then deploy"#,
        ),
        (
            r#"{"token": "{V}"} then deploy"#,
            r#"{"token": "***"} then deploy"#,
        ),
        (
            r#"{\"token\": \"two words here\"} then deploy"#,
            r#"{\"token\": \"***\"} then deploy"#,
        ),
        (
            "Authorization: Basic {V} then deploy",
            "Authorization: Basic *** then deploy",
        ),
        (
            "Authorization: ApiKey {V} then deploy",
            "Authorization: *** then deploy",
        ),
        ("Bearer {V} then deploy", "Bearer *** then deploy"),
        (
            "https://bob:{V}@host/x then deploy",
            "https://***@host/x then deploy",
        ),
        (
            r#"if (password === "two words") then deploy"#,
            r#"if (password === "***") then deploy"#,
        ),
    ]
}

fn command_flags() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "PGPASSWORD={V} psql then deploy",
            "PGPASSWORD=*** psql then deploy",
        ),
        (
            r#"{"dbPassword": "{V}"} then deploy"#,
            r#"{"dbPassword": "***"} then deploy"#,
        ),
        ("DB_PASS=ab,{V} then deploy", "DB_PASS=*** then deploy"),
        (
            "tool --password {V} then deploy",
            "tool --password *** then deploy",
        ),
        (
            "tool --token={V} then deploy",
            "tool --token=*** then deploy",
        ),
        (
            r#"tool --api-key "two words" then deploy"#,
            r#"tool --api-key "***" then deploy"#,
        ),
        ("tool -u bob:{V} then deploy", "tool -u *** then deploy"),
        (
            "tool --user bob:{V} then deploy",
            "tool --user *** then deploy",
        ),
    ]
}

/// The messages of `table`, newest first, and the fragments a search for `deploy` gives.
async fn masked(table: &[(&str, &str)]) -> (World, Vec<String>, Vec<String>) {
    let world = World::new();
    let messages: Vec<String> = table.iter().map(|(input, _)| filled(input)).collect();
    world.messages(&messages);
    let found = world.fragments("deploy").await;
    let expected = table.iter().map(|(_, output)| output.to_string()).collect();
    (world, found, expected)
}

#[tokio::test]
async fn assignments_headers_and_addresses_are_masked() {
    let (world, found, expected) = masked(&assignments()).await;

    assert_eq!(found, expected);
    for query in ["abc123", "two words", "bob", "API_KEY=***"] {
        world.assert_nothing(query).await;
    }
}

#[tokio::test]
async fn names_and_flags_of_commands_are_masked() {
    let mut table = command_flags();
    table.push((
        "open https://host?m=a@b then deploy",
        "open https://host?m=a@b then deploy",
    ));
    table.push(("tool -u bob then deploy", "tool -u bob then deploy"));

    let (world, found, expected) = masked(&table).await;

    assert_eq!(found, expected);
    world.assert_nothing("abc123").await;
}

#[tokio::test]
async fn keys_by_their_own_shape_are_masked() {
    let world = World::new();
    let messages: Vec<String> = shaped_keys()
        .into_iter()
        .map(|(key, _)| format!("deploy {key} end"))
        .collect();
    world.messages(&messages);

    let found = fragments(
        &world
            .search_with("deploy", serde_json::json!({"max_results": 50}))
            .await,
    );

    assert_eq!(found, vec!["deploy *** end"; messages.len()]);
}

#[tokio::test]
async fn a_credential_at_the_edge_of_a_fragment_never_shows_in_part() {
    let mut cases: Vec<(String, String)> = Vec::new();
    for (input, _) in assignments().into_iter().chain(command_flags()) {
        let secret = if input.contains("{V}") {
            v()
        } else {
            "two words".to_string()
        };
        cases.push((filled(input), secret));
    }
    cases.extend(shaped_keys());
    let messages: Vec<String> = cases
        .iter()
        .map(|(message, secret)| {
            let at = message.find(secret.as_str()).unwrap();
            let gap = 230 - "deploy ".len() - 1 - at;
            let pad: String = "omega ".chars().cycle().take(gap).collect();
            format!("deploy {pad} {message}")
        })
        .collect();
    let world = World::new();
    world.messages(&messages);

    let found = world
        .search_with("deploy", serde_json::json!({"max_results": 50}))
        .await;

    let shown = fragments(&found);
    assert_eq!(shown.len(), messages.len(), "{found}");
    for fragment in &shown {
        assert!(fragment.starts_with("deploy omega"), "{fragment}");
        for (_, secret) in &cases {
            let chars: Vec<char> = secret.chars().collect();
            for window in chars.windows(6) {
                let part: String = window.iter().collect();
                assert!(!fragment.contains(&part), "{part} shows in {fragment}");
            }
        }
    }
}

#[tokio::test]
async fn forms_of_a_user_and_password_flag_are_masked() {
    let (world, found, expected) = masked(&[
        (
            "tool --user=bob:{V} then deploy",
            "tool --user=*** then deploy",
        ),
        ("tool -ubob:{V} then deploy", "tool -u*** then deploy"),
        ("tool -su bob:{V} then deploy", "tool -su *** then deploy"),
    ])
    .await;

    assert_eq!(found, expected);
    world.assert_nothing("abc123").await;
}

#[tokio::test]
async fn escaped_spaces_and_quotes_do_not_end_a_value() {
    let (world, found, expected) = masked(&[
        (
            r"tool --passphrase cd\ gh\ ef then deploy",
            "tool --passphrase *** then deploy",
        ),
        (
            r#"tool --password "ab\"cd ef" then deploy"#,
            r#"tool --password "***" then deploy"#,
        ),
        (
            r#"{\"pass\": \"ab\\\"cd ef\"} then deploy"#,
            r#"{\"pass\": \"***\"} then deploy"#,
        ),
        (
            r"tool --password 'ab\'cd ef' then deploy",
            "tool --password '***' then deploy",
        ),
        (
            "tool --password $'cd ef' then deploy",
            "tool --password $'***' then deploy",
        ),
        (
            r#"tool -e "DB_PASS=cd ef" then deploy"#,
            r#"tool -e "DB_PASS=***" then deploy"#,
        ),
        (
            r#"pass := "cd ef" then deploy"#,
            r#"pass := "***" then deploy"#,
        ),
    ])
    .await;

    assert_eq!(found, expected);
    for query in ["cd", "gh", "ef"] {
        world.assert_nothing(query).await;
    }
}

fn rsa_block(end: bool) -> String {
    let body = "Ab1/Cd2+".repeat(8);
    private_key("RSA PRIVATE", &[&body, &body], end)
}

#[tokio::test]
async fn a_private_key_after_a_name_and_a_line_break_is_masked_whole() {
    let world = World::new();
    world.messages(&[format!(
        "here is the key:\n{}\nthen deploy",
        rsa_block(true)
    )]);

    assert_eq!(
        world.fragments("deploy").await,
        ["here is the key: *** then deploy"]
    );
    world.assert_nothing("Ab1/").await;
}

#[tokio::test]
async fn an_unquoted_private_key_assignment_is_masked_whole() {
    let world = World::new();
    world.messages(&[
        format!("export PRIVATE_KEY={} then deploy", rsa_block(true)),
        format!("omega PRIVATE_KEY={} zeta", rsa_block(false)),
    ]);

    assert_eq!(
        world.fragments("deploy").await,
        ["export PRIVATE_KEY=*** then deploy"]
    );
    assert_eq!(world.fragments("omega").await, ["omega PRIVATE_KEY=***"]);
    world.assert_nothing("Ab1/").await;
    world.assert_nothing("zeta").await;
}

#[tokio::test]
async fn a_secret_name_before_a_bearer_value_masks_both_words() {
    let (world, found, expected) = masked(&[
        (
            "X-Api-Key: Bearer {V} then deploy",
            "X-Api-Key: *** then deploy",
        ),
        ("token: Bearer {V} then deploy", "token: *** then deploy"),
    ])
    .await;

    assert_eq!(found, expected);
    world.assert_nothing("abc123").await;
}

#[tokio::test]
async fn a_secret_marker_does_not_hide_the_next_one() {
    let (world, found, expected) = masked(&[
        (
            "tool --with-token --password {V} then deploy",
            "tool --with-token --password *** then deploy",
        ),
        (
            "token: password: {V} then deploy",
            "token: *** *** then deploy",
        ),
    ])
    .await;

    assert_eq!(found, expected);
    world.assert_nothing("abc123").await;
}

#[tokio::test]
async fn two_rules_that_overlap_give_one_mask() {
    let (world, found, expected) = masked(&[(
        "open https://token:{V}@host/x then deploy",
        "open https://*** then deploy",
    )])
    .await;

    assert_eq!(found, expected);
    world.assert_nothing("abc123").await;
}
