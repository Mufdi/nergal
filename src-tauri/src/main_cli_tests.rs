use clap::Parser;

use super::{Cli, Commands, HookAction};

#[test]
fn send_stop_agent_codex_reaches_the_args() {
    let cli = Cli::try_parse_from(["nergal", "hook", "send", "stop", "--agent", "codex"]).unwrap();
    let Some(Commands::Hook {
        action: HookAction::Send { args },
    }) = cli.command
    else {
        panic!("expected hook send");
    };
    assert_eq!(args, ["stop", "--agent", "codex"]);
    assert_eq!(
        nergal::hooks::cli::agent_tag_from_args(&args),
        Some("codex".to_string())
    );
}
