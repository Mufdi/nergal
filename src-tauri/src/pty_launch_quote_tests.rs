use super::{build_launch_command, posix_maybe_quote};
use crate::config::ShellKind;
use std::path::Path;

#[test]
fn whitelisted_arguments_stay_unquoted() {
    for arg in [
        "--resume",
        "aaaa-1111",
        "--permission-mode",
        "workspace-write",
        "--name=abc",
        "/usr/bin/claude",
        "a.b_c:d@e%f+g,h=i-j",
    ] {
        assert_eq!(posix_maybe_quote(arg), arg);
    }
}

#[test]
fn anything_outside_the_whitelist_is_single_quoted() {
    for arg in [
        "fix*bug", "a?b", "a[1]", "~x", "#1", "a{b,c}", "hi!", "fix^bug", "=foo", "a b", "a\nb", "",
    ] {
        assert_eq!(posix_maybe_quote(arg), format!("'{arg}'"), "{arg:?}");
    }
}

#[test]
fn a_hostile_name_renders_as_one_literal_word() {
    let cmd = build_launch_command(
        ShellKind::Posix,
        "/w",
        None,
        Path::new("claude"),
        &["--name=fix*bug #1 ~x {a,b} !! $(id) 'q'".to_string()],
        None,
    );
    assert_eq!(
        cmd,
        " cd '/w' && claude '--name=fix*bug #1 ~x {a,b} !! $(id) '\\''q'\\'''\n"
    );
}
