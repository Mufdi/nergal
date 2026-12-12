use super::*;
use std::ffi::OsString;

fn os(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

#[test]
fn a_title_that_looks_like_an_option_sits_after_the_double_dash() {
    let args = notify_send_args("--urgency=critical", "-t 0");
    let n = args.len();
    assert_eq!(args[n - 3], OsString::from("--"));
    assert_eq!(args[n - 2], OsString::from("--urgency=critical"));
    assert_eq!(args[n - 1], OsString::from("-t 0"));
}

#[test]
fn a_normal_title_and_body_keep_the_old_options_plus_the_double_dash() {
    assert_eq!(
        notify_send_args("Title", "Body"),
        os(&[
            "--app-name=nergal",
            "--expire-time=4000",
            "--urgency=normal",
            "--",
            "Title",
            "Body",
        ])
    );
}

#[test]
fn the_body_markup_is_escaped_with_ampersand_first() {
    assert_eq!(
        escape_notify_body("a & <b>x</b>"),
        "a &amp; &lt;b&gt;x&lt;/b&gt;"
    );
    assert_eq!(escape_notify_body("&lt;"), "&amp;lt;");
}

#[test]
fn notify_send_args_escapes_the_body_and_never_the_title() {
    let args = notify_send_args("a & <b>", "a & <b>x</b>");
    let n = args.len();
    assert_eq!(args[n - 2], OsString::from("a & <b>"));
    assert_eq!(args[n - 1], OsString::from("a &amp; &lt;b&gt;x&lt;/b&gt;"));
}
