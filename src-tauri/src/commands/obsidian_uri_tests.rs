use super::vetted_obsidian_uri;

fn assert_dispatched_unchanged(uris: &[&str]) {
    for uri in uris {
        assert_eq!(vetted_obsidian_uri(uri).as_deref(), Ok(*uri), "{uri}");
    }
}

fn assert_refused(uris: &[&str]) {
    let dispatched: Vec<_> = uris
        .iter()
        .filter_map(|uri| vetted_obsidian_uri(uri).ok())
        .collect();
    assert!(dispatched.is_empty(), "dispatched: {dispatched:#?}");
}

#[test]
fn open_custom_scheme_uri() {
    assert_dispatched_unchanged(&["obsidian://open?vault=My%20Vault&file=Projects%2Ffoo"]);
}

#[test]
fn links_the_app_writes_itself_are_accepted() {
    assert_dispatched_unchanged(&[
        "obsidian://open?vault=V",
        "obsidian://open?vault=V&file=ProjectNotes",
        "obsidian://open?vault=V&file=ProjectNotes#Architecture%20notes",
        "obsidian://open?vault=V&file=ProjectNotes#^abc123",
        "obsidian://open?vault=V&file=Projects%2Ffoo",
    ]);
}

#[test]
fn other_actions_and_forms_are_refused() {
    assert_refused(&[
        "obsidian://new?vault=v&name=x&content=y&overwrite=true",
        "OBSIDIAN://NEW?vault=v",
        "obsidian://OPEN?vault=v",
        "obsidian://%6Eew?vault=v",
        "obsidian://open/../new?vault=v",
        "obsidian:///open?vault=v",
        "obsidian:new?vault=v",
        "obsidian://user@open?vault=v",
        "obsidian://open:1?vault=v",
        "nergal://session/new?prompt=hi",
        "https://example.com",
    ]);
}

#[test]
fn extra_parameters_and_callbacks_are_refused() {
    assert_refused(&[
        "obsidian://open?vault=v&file=a&x-success=https%3A%2F%2Fexample.com",
        "obsidian://open?vault=v&file=a&x%2Derror=nergal%3A%2F%2Fx",
        "obsidian://open?vault=v&file=a&append=true",
        "obsidian://open?vault=v&vault=w",
        "obsidian://open?vault=v&File=a",
        "obsidian://open?file=a",
    ]);
}

#[test]
fn encoded_separators_stay_inside_the_value() {
    assert_eq!(
        vetted_obsidian_uri("OBSIDIAN://open?vault=v&file=a%26x-success%3Dfoo#&x-error=bar")
            .as_deref(),
        Ok("obsidian://open?vault=v&file=a%26x-success%3Dfoo#%26x-error%3Dbar")
    );
}
