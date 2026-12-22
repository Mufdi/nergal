use serde_json::json;

use super::support::Ig;
use crate::ctl::commands::common::multiline_detail;
use crate::ctl::commands::git_files_support::{ON, caller};
use crate::ctl::redact::visible_multiline;

#[test]
fn a_whole_text_line_is_a_block_and_holds_9000_characters_intact() {
    let text = "a".repeat(9_000);

    let line = multiline_detail("Comment", &text);

    assert!(line.block);
    assert_eq!(line.label, "Comment");
    assert_eq!(line.value.chars().count(), 9_000);
    assert_eq!(line.value, text);
}

#[test]
fn a_multi_line_comment_stays_readable() {
    let line = multiline_detail("Comment", "first\n\tsecond\nthird");

    assert_eq!(line.value, "first\n\tsecond\nthird");
    assert!(!line.value.contains("\\u{a}"));
    assert!(!line.value.contains("\\u{9}"));
}

#[test]
fn invisible_characters_are_shown_as_escapes() {
    let line = multiline_detail("Comment", "ok\u{202e}evil\u{200b}end\u{7}\r");

    assert!(line.block);
    assert!(line.value.contains("\\u{202e}"), "{}", line.value);
    assert!(line.value.contains("\\u{200b}"), "{}", line.value);
    assert!(line.value.contains("\\u{7}"), "{}", line.value);
    assert!(line.value.contains("\\u{d}"), "{}", line.value);
    assert!(!line.value.contains('\u{202e}'));
    assert!(!line.value.contains('\u{200b}'));
}

#[test]
fn visible_multiline_keeps_line_breaks_and_accents() {
    assert_eq!(
        visible_multiline("línea uno\nlínea dos\t✓"),
        "línea uno\nlínea dos\t✓"
    );
}

#[tokio::test]
async fn the_comment_dialog_carries_one_block_line_and_leaves_the_other_details_alone() {
    let ig = Ig::new(ON);
    ig.seed_team_with_states("t1", &[("s1", "Done")]);
    ig.seed_issue("t1", "i1", "FRI-1");
    ig.gf.workspace("W1");
    ig.gf.session("S1", "W1");
    ig.gf.deny();
    let text = format!("{}\nsecond line", "x".repeat(9_000));

    ig.run(
        &caller("S1"),
        "linear.comment",
        json!({"issue": "FRI-1", "text": text}),
    )
    .await;

    let prompts = ig.gf.host().confirm_prompts();
    assert_eq!(prompts.len(), 1);
    let blocks: Vec<_> = prompts[0]
        .details
        .iter()
        .filter(|line| line.block)
        .collect();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].value, text);
    assert!(
        prompts[0]
            .details
            .iter()
            .any(|line| !line.block && line.value.contains("FRI-1")),
        "the issue stays a plain detail line before the block"
    );
}

#[tokio::test]
async fn tag_characters_are_shown() {
    let ig = Ig::new(ON);
    ig.seed_team_with_states("t1", &[("s1", "Done")]);
    ig.seed_issue("t1", "i1", "FRI-1");
    ig.gf.workspace("W1");
    ig.gf.session("S1", "W1");
    ig.gf.deny();

    ig.run(
        &caller("S1"),
        "linear.comment",
        json!({"issue": "FRI-1", "text": "a\u{E0041}b\u{2060}c"}),
    )
    .await;

    let prompts = ig.gf.host().confirm_prompts();
    assert_eq!(prompts.len(), 1);
    let block = prompts[0].details.iter().find(|line| line.block).unwrap();
    assert!(block.value.contains("\\u{e0041}"), "{}", block.value);
    assert!(block.value.contains("\\u{2060}"), "{}", block.value);
    assert!(!block.value.contains('\u{E0041}'));
    assert!(!block.value.contains('\u{2060}'));
}
