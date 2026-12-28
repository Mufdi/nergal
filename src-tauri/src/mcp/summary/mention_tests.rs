use std::os::unix::fs::PermissionsExt;

use super::Summarizer;
use super::agent_cli::AgentCliBackend;
use crate::agents::{HeadlessOutput, HeadlessPrintCommand};

/// Records the prompt and the variable, and answers with the prompt.
async fn sent(content: &str) -> (String, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("claude");
    let out = dir.path().display();
    let script = format!(
        "#!/bin/sh\nfor last; do :; done\nprintf '%s' \"$last\" > '{out}/prompt'\n\
         printf '%s' \"$CLAUDE_CODE_DISABLE_ATTACHMENTS\" > '{out}/flag'\nprintf '%s' \"$last\"\n"
    );
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let backend = AgentCliBackend::new(HeadlessPrintCommand {
        binary: bin.to_string_lossy().into_owned(),
        args: vec!["-p".into()],
        output: HeadlessOutput::Stdout,
    });

    let answer = backend.summarize("Do it.", "TEXT", content).await.unwrap();

    let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
    (read("prompt"), read("flag"), answer.text)
}

#[tokio::test]
async fn a_path_in_the_text_attaches_no_file() {
    let content = "@/etc/hostname\nsee @~/private.txt and\t@\"/a b\"\n+// x @./here (@/a)、@/b。@/c\u{feff}@/d";

    let (prompt, flag, answer) = sent(content).await;

    assert_eq!(flag, "1");
    let opens_a_mention = prompt
        .char_indices()
        .filter(|&(i, c)| c == '@' && !prompt[..i].ends_with(char::is_alphanumeric))
        .any(|(i, _)| !prompt[i + 1..].starts_with('\u{2060}'));
    assert!(!opens_a_mention, "{prompt:?}");
    assert!(answer.ends_with(content), "{answer:?}");
}

#[tokio::test]
async fn other_at_signs_reach_the_model_unchanged() {
    let (prompt, _, _) = sent("mail a@b.example x@/path").await;

    assert!(prompt.ends_with("mail a@b.example x@/path"));
}
