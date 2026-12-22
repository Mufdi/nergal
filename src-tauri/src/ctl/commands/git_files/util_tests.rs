use super::*;

fn failed(message: &str) -> CtlError {
    CtlError::new("failed", message)
}

#[test]
fn a_timeout_message_of_an_effect_stays_failed() {
    let push = retag(failed("git push failed: Connection timed out"));

    assert_eq!(push.reason, "failed");
}

#[test]
fn a_timeout_message_of_a_read_becomes_command_timeout() {
    let list = retag_read(failed("gh pr list timed out"));

    assert_eq!(list.reason, "command_timeout");
}

#[test]
fn the_other_tags_apply_to_reads_and_effects() {
    assert_eq!(retag(failed("not_text: binary")).reason, "not_text");
    assert_eq!(retag_read(failed("too_large: 3 MiB")).reason, "too_large");
    assert_eq!(retag(failed("path escapes the base")).reason, "path_denied");
}
