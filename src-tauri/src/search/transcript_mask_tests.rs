use super::mask;

fn assert_masks(input: &str, expected: &str) {
    assert_eq!(mask(input).unwrap(), expected, "{input:?}");
}

#[test]
fn every_secret_word_masks_its_value_with_every_separator() {
    let value = ["abc123", "def456"].concat();
    for word in [
        "password",
        "passwd",
        "passphrase",
        "pass",
        "pwd",
        "secret",
        "token",
        "key",
        "credential",
        "credentials",
    ] {
        for name in [
            word.to_string(),
            word.to_uppercase(),
            format!("db{word}"),
            format!("{word}_2"),
        ] {
            assert_masks(&format!("{name}={value} end"), &format!("{name}=*** end"));
        }
    }
    for separator in [
        "=", ":", "==", "===", "!=", "!==", ":=", "+=", "?=", "=>", ">=",
    ] {
        assert_masks(
            &format!("password {separator} {value} end"),
            &format!("password {separator} *** end"),
        );
    }
}

#[test]
fn every_known_scheme_stays_before_the_masked_value() {
    let value = ["abc123", "def456"].concat();
    for scheme in [
        "Bearer",
        "Basic",
        "Token",
        "Digest",
        "Negotiate",
        "NTLM",
        "bearer",
    ] {
        assert_masks(
            &format!("Authorization: {scheme} {value} end"),
            &format!("Authorization: {scheme} *** end"),
        );
    }
}
