use super::vetted_obsidian_uri;

#[test]
fn values_that_are_not_utf_8_are_refused() {
    for uri in [
        "obsidian://open?vault=v&file=a%FF",
        "obsidian://open?vault=%C3&file=a",
        "obsidian://open?vault=v&fil%FF=a",
        "obsidian://open?vault=v&file=a#%FF",
    ] {
        assert!(vetted_obsidian_uri(uri).is_err(), "{uri}");
    }
    assert!(vetted_obsidian_uri("obsidian://open?vault=v&file=Caf%C3%A9#%C3%A9").is_ok());
}
