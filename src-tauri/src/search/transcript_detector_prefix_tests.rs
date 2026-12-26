use super::inspect;

#[test]
fn keys_of_more_providers_are_reported_without_the_mask() {
    // Short of the run rules, so that only a prefix can report it.
    let body = "abc123def456ghi789jk";
    for prefix in [
        "dop_v1_",
        "doo_v1_",
        "dor_v1_",
        "shpat_",
        "shpca_",
        "shppa_",
        "shpss_",
        "hvs.",
        "SG.",
        "rk_live_",
        "rk_test_",
        "AGE-SECRET-KEY-",
        "pk_1234_",
        "hf_",
        "pypi-",
        "https://hooks.slack.com/services/",
    ] {
        let found = inspect(&format!("deploy {prefix}{body} end")).unwrap();

        assert_eq!(found.len(), 1, "{prefix}");
    }
}

#[test]
fn what_the_mask_leaves_behind_is_not_reported() {
    for text in [
        "https://hooks.slack.com/services/*** end",
        "call hf_hub_download then deploy",
        "MSG.value and pk_live",
    ] {
        assert!(inspect(text).unwrap().is_empty(), "{text}");
    }
}
