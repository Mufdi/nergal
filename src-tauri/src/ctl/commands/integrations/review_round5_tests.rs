use serde_json::{Value, json};

use super::linear_support::{closed_out, linear_world, note_text, put_vault_note};
use crate::ctl::commands::git_files_support::{FREE, ON, caller};
use crate::ctl::fake_host::ConfirmStep;
use crate::ctl::host::ConfirmOutcome;

async fn close_out(ig: &super::support::Ig, args: Value) -> Value {
    ig.run(&caller("S1"), "linear.close-out", args).await
}

#[tokio::test]
async fn a_close_out_whose_key_cannot_be_read_neither_unbinds_nor_marks_closed_out() {
    let ig = linear_world(FREE);
    ig.bind_issue("S1", "i1");
    ig.fake
        .linear
        .fail_ready_with("keyring read failed: locked");

    let out = close_out(&ig, json!({"issue": "FRI-1", "comment": "wrapped up"})).await;

    assert_eq!(out["ok"], false, "{out}");
    assert_eq!(ig.active_issue("S1").as_deref(), Some("i1"));
    assert!(closed_out(&ig).is_empty());
    assert!(ig.fake.linear.posted().is_empty());
}

#[tokio::test]
async fn a_comment_whose_key_cannot_be_read_posts_nothing() {
    let ig = linear_world(FREE);
    ig.fake
        .linear
        .fail_ready_with("keyring read failed: locked");

    let out = ig
        .run(
            &caller("S1"),
            "linear.comment",
            json!({"issue": "FRI-1", "text": "ok"}),
        )
        .await;

    assert_eq!(out["ok"], false, "{out}");
    assert!(ig.fake.linear.posted().is_empty());
}

#[tokio::test]
async fn a_close_out_whose_state_stopped_being_valid_after_the_dialog_changes_nothing() {
    let ig = linear_world(ON);
    ig.bind_issue("S1", "i1");
    let ctx = ig.gf.env.ctx.clone();
    ig.gf.script(ConfirmStep::Do(
        Box::new(move || {
            ctx.with_db(|db| {
                db.conn()
                    .execute("DELETE FROM linear_workflow_states WHERE id = 's1'", [])?;
                Ok(())
            })
            .unwrap();
        }),
        ConfirmOutcome::Allow,
    ));

    let out = close_out(
        &ig,
        json!({"issue": "FRI-1", "state": "Done", "comment": "wrapped up"}),
    )
    .await;

    assert_eq!(out["ok"], false, "{out}");
    assert_eq!(ig.active_issue("S1").as_deref(), Some("i1"));
    assert!(closed_out(&ig).is_empty());
    assert!(ig.fake.linear.posted().is_empty());
    assert!(ig.fake.linear.updated().is_empty());
}

#[tokio::test]
async fn a_close_out_with_neither_state_nor_comment_does_not_need_a_readable_key() {
    let ig = linear_world(FREE);
    ig.bind_issue("S1", "i1");
    ig.fake
        .linear
        .fail_ready_with("keyring read failed: locked");

    let out = close_out(&ig, json!({"issue": "FRI-1"})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.active_issue("S1"), None);
}

#[test]
fn args_dash_on_a_terminal_refuses_with_a_usage_error() {
    let argv: Vec<String> = ["linear.add-workspace", "--args", "-"]
        .into_iter()
        .map(String::from)
        .collect();

    let refused =
        crate::ctl::client::parse_with_stdin(&argv, &mut crate::ctl::client::stdin_reader(true))
            .unwrap_err();
    let piped = crate::ctl::client::parse_with_stdin(&argv, &mut "{}".as_bytes());

    assert!(refused.0.contains("pipe"), "{refused:?}");
    assert!(piped.is_ok());
}

#[cfg(unix)]
mod vault_reads {
    use std::os::unix::fs::symlink;

    use super::*;
    use crate::linear::vault_notes::content_hash;

    fn swapped_folder() -> (
        tempfile::TempDir,
        std::path::PathBuf,
        std::path::PathBuf,
        String,
    ) {
        let base = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(base.path()).unwrap();
        let text = note_text("FRI-9", "Backlog", "backlog", "\nBody.\n");
        let note = put_vault_note(&root, "Alpha", "FRI-9", &text);
        let outside = root.join("elsewhere");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("FRI-9.md"), &text).unwrap();
        let linear = note.parent().unwrap().to_path_buf();
        std::fs::rename(&linear, root.join("Linear.real")).unwrap();
        symlink(&outside, &linear).unwrap();
        (base, root, note, text)
    }

    #[test]
    fn a_folder_swapped_for_a_link_after_the_check_is_not_read() {
        let (_base, _root, note, _text) = swapped_folder();

        let error = super::super::linear_vault::read_checked(&note, "Alpha", "FRI-9").unwrap_err();

        assert_eq!(error.reason, "path_denied", "{error:?}");
    }

    #[test]
    fn a_plain_note_is_still_read() {
        let base = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(base.path()).unwrap();
        let text = note_text("FRI-9", "Backlog", "backlog", "\nBody.\n");
        let note = put_vault_note(&root, "Alpha", "FRI-9", &text);

        let view = super::super::linear_vault::read_checked(&note, "Alpha", "FRI-9").unwrap();

        assert_eq!(view.issue.hash, content_hash(&text));
    }

    #[test]
    fn a_listing_skips_a_folder_swapped_for_a_link() {
        let (_base, root, _note, _text) = swapped_folder();

        let notes = crate::linear::vault_notes::list_notes_no_follow(&root, |_, _| true);

        assert!(notes.is_empty(), "{notes:?}");
    }

    #[test]
    fn a_listing_still_finds_a_plain_note() {
        let base = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(base.path()).unwrap();
        let text = note_text("FRI-9", "Backlog", "backlog", "\nBody.\n");
        put_vault_note(&root, "Alpha", "FRI-9", &text);

        let notes = crate::linear::vault_notes::list_notes_no_follow(&root, |_, _| true);

        assert_eq!(notes.len(), 1);
    }
}
