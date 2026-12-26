use clap::Parser;
use clap::error::ErrorKind;

use super::Cli;

#[test]
fn the_retired_subcommand_is_refused() {
    let Err(error) = Cli::try_parse_from(["nergal", "post-session"]) else {
        panic!("`nergal post-session` still parses");
    };

    assert_eq!(error.kind(), ErrorKind::InvalidSubcommand);
    assert_eq!(error.exit_code(), 2);
    assert!(
        error.to_string().contains("unrecognized subcommand"),
        "{error}"
    );
}
