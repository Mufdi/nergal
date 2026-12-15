use super::validate_ref;

#[test]
fn a_hostile_ref_name_is_refused_before_any_dialog() {
    let hostile = [
        "",
        "-s",
        "--allow-unrelated-histories",
        "with space",
        "tab\there",
        "bell\u{7}x",
        "a..b",
        "a@{b",
        "a//b",
        ".hidden/x",
        "x/.hidden",
        "x.lock",
        "x.lock/y",
        "x/",
        "x.",
        "a~b",
        "a^b",
        "a:b",
        "a?b",
        "a*b",
        "a[b",
        "a\\b",
    ];

    for name in hostile {
        let error = validate_ref(name).expect_err(name);
        assert_eq!(error.reason, "invalid_args", "{name:?}");
    }
}

#[test]
fn ordinary_branch_names_are_accepted() {
    for name in ["main", "nergal/a-1", "feature/x", "release-1.2"] {
        validate_ref(name).unwrap_or_else(|e| panic!("{name}: {}", e.message));
    }
}
