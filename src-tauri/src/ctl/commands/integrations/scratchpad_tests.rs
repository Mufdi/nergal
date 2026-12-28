use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::scratchpad::write_checked;
use super::support::Ig;
use crate::config::AgentControlConfig;
use crate::ctl::CtlError;
use crate::ctl::commands::git_files_support::{FREE, ON, caller, reason};
use crate::scratchpad::{create_note, read_note, save_note, write_note};

const EDITORS: &str = "scratchpad.editors";

fn world(control: AgentControlConfig) -> (Ig, PathBuf) {
    let ig = Ig::new(control);
    let root = ig.fake.paths.scratchpad.clone();
    std::fs::create_dir_all(&root).unwrap();
    (ig, root)
}

fn note(root: &Path, content: &str) -> String {
    let tab = create_note(root).unwrap();
    write_note(root, &tab, content).unwrap();
    tab
}

fn answer_editors(ig: &Ig, mounted: &[&str], dirty: &[&str]) {
    let answer = json!({"mounted": mounted, "dirty": dirty});
    ig.gf.host().script_frontend(
        EDITORS,
        vec![Ok(answer.clone()), Ok(answer.clone()), Ok(answer)],
    );
}

fn fail_editors(ig: &Ig, reason: &'static str) {
    let failure = || Err(CtlError::new(reason, "scripted"));
    ig.gf
        .host()
        .script_frontend(EDITORS, vec![failure(), failure(), failure()]);
}

async fn write(ig: &Ig, tab: &str, content: &str, mode: Option<&str>) -> Value {
    let mut args = json!({"tab_id": tab, "content": content});
    if let Some(mode) = mode {
        args["mode"] = json!(mode);
    }
    ig.run(&caller("S1"), "scratchpad.write", args).await
}

fn hint_of(out: &Value) -> String {
    out["error"]["hint"]
        .as_str()
        .unwrap_or_default()
        .to_lowercase()
}

#[tokio::test]
async fn a_write_to_an_open_note_is_refused() {
    let (ig, root) = world(ON);
    let tab = note(&root, "a");
    answer_editors(&ig, &[&tab], &[]);

    let out = write(&ig, &tab, "b", None).await;

    assert_eq!(reason(&out), "note_open", "{out}");
    let hint = hint_of(&out);
    assert!(!hint.is_empty(), "the refusal carries no hint: {out}");
    for forbidden in [
        "tab.close",
        "scratchpad.close",
        "close the tab",
        "close tab",
    ] {
        assert!(
            !hint.contains(forbidden),
            "the hint suggests closing a tab ({forbidden}): {hint}"
        );
    }
    assert_eq!(read_note(&root, &tab).unwrap(), "a");
}

#[tokio::test]
async fn a_dirty_tab_is_refused() {
    let (ig, root) = world(ON);
    let tab = note(&root, "a");
    answer_editors(&ig, &[], &[&tab]);

    let out = write(&ig, &tab, "b", None).await;

    assert_eq!(reason(&out), "note_dirty", "{out}");
    assert_eq!(read_note(&root, &tab).unwrap(), "a");
}

#[tokio::test]
async fn a_frontend_timeout_refuses() {
    let (ig, root) = world(ON);
    let tab = note(&root, "a");
    fail_editors(&ig, "frontend_timeout");

    let out = write(&ig, &tab, "b", None).await;

    assert_eq!(reason(&out), "note_open", "{out}");
    assert_eq!(read_note(&root, &tab).unwrap(), "a");
}

#[tokio::test]
async fn the_frontend_unavailable_path_passes() {
    let (ig, root) = world(ON);
    let tab = note(&root, "a");
    fail_editors(&ig, "frontend_unavailable");

    let out = write(&ig, &tab, "b", None).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(read_note(&root, &tab).unwrap(), "ab");
}

#[tokio::test]
async fn a_write_asks_the_frontend_which_editors_are_mounted() {
    let (ig, root) = world(ON);
    let tab = note(&root, "a");
    answer_editors(&ig, &[], &[]);

    write(&ig, &tab, "b", None).await;

    assert!(
        !ig.gf.host().calls_to(EDITORS).is_empty(),
        "the write never asked scratchpad.editors"
    );
}

#[tokio::test]
async fn a_write_to_a_closed_note_works() {
    let (ig, root) = world(ON);
    let tab = note(&root, "a");
    answer_editors(&ig, &[], &[]);

    let out = write(&ig, &tab, "b", None).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(read_note(&root, &tab).unwrap(), "ab");
}

#[tokio::test]
async fn a_write_to_a_cached_closed_tab_shows_after_reopening() {
    let (ig, root) = world(FREE);
    let tab = note(&root, "a");
    answer_editors(&ig, &[], &[]);

    let appended = write(&ig, &tab, "b", None).await;
    let replaced = write(&ig, &tab, "c", Some("replace")).await;

    assert_eq!(appended["ok"], true, "{appended}");
    assert_eq!(replaced["ok"], true, "{replaced}");
}

#[tokio::test]
async fn an_append_over_the_size_limit_is_refused() {
    let (ig, root) = world(ON);
    let big = "x".repeat(1_048_000);
    let tab = note(&root, &big);
    answer_editors(&ig, &[], &[]);

    let out = write(&ig, &tab, &"y".repeat(1_000), None).await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(read_note(&root, &tab).unwrap().len(), 1_048_000);
}

#[tokio::test]
async fn an_append_up_to_the_size_limit_is_written() {
    let (ig, root) = world(ON);
    let tab = note(&root, &"x".repeat(1_047_576));
    answer_editors(&ig, &[], &[]);

    let out = write(&ig, &tab, &"y".repeat(1_000), None).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(read_note(&root, &tab).unwrap().len(), 1_048_576);
}

#[tokio::test]
async fn a_stale_hash_is_refused() {
    let (ig, root) = world(FREE);
    let tab = note(&root, "a");
    answer_editors(&ig, &[], &[]);
    let read = ig
        .run(&caller("S1"), "scratchpad.read", json!({"tab_id": tab}))
        .await;
    let stale = read["result"]["hash"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    write_note(&root, &tab, "changed elsewhere").unwrap();

    let out = ig
        .run(
            &caller("S1"),
            "scratchpad.write",
            json!({"tab_id": tab, "content": "b", "mode": "replace", "expected_hash": stale}),
        )
        .await;

    assert!(!stale.is_empty(), "{read}");
    assert_eq!(reason(&out), "tab_changed", "{out}");
    assert_eq!(read_note(&root, &tab).unwrap(), "changed elsewhere");
}

#[tokio::test]
async fn the_hash_of_a_read_is_accepted_by_the_next_write() {
    let (ig, root) = world(FREE);
    let tab = note(&root, "a");
    answer_editors(&ig, &[], &[]);
    let read = ig
        .run(&caller("S1"), "scratchpad.read", json!({"tab_id": tab}))
        .await;
    let hash = read["result"]["hash"]
        .as_str()
        .unwrap_or_default()
        .to_string();

    let out = ig
        .run(
            &caller("S1"),
            "scratchpad.write",
            json!({"tab_id": tab, "content": "b", "mode": "replace", "expected_hash": hash}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(read_note(&root, &tab).unwrap(), "b");
}

#[tokio::test]
async fn read_returns_hash() {
    let (ig, root) = world(ON);
    let tab = note(&root, "first");

    let first = ig
        .run(&caller("S1"), "scratchpad.read", json!({"tab_id": tab}))
        .await;
    let again = ig
        .run(&caller("S1"), "scratchpad.read", json!({"tab_id": tab}))
        .await;
    write_note(&root, &tab, "second").unwrap();
    let changed = ig
        .run(&caller("S1"), "scratchpad.read", json!({"tab_id": tab}))
        .await;

    assert_eq!(first["result"]["content"], "first", "{first}");
    let hash = |out: &Value| {
        out["result"]["hash"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    assert!(!hash(&first).is_empty(), "{first}");
    assert_eq!(hash(&first), hash(&again));
    assert_ne!(hash(&first), hash(&changed));
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn append_does_not_ask() {
    let (ig, root) = world(ON);
    let tab = note(&root, "a");
    answer_editors(&ig, &[], &[]);

    let out = write(&ig, &tab, "b", None).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert_eq!(read_note(&root, &tab).unwrap(), "ab");
}

#[tokio::test]
async fn replace_asks() {
    let (ig, root) = world(ON);
    let tab = note(&root, "a");
    answer_editors(&ig, &[], &[]);
    ig.gf.deny();

    let denied = write(&ig, &tab, "b", Some("replace")).await;

    assert_eq!(ig.gf.prompts(), 1, "{denied}");
    assert_eq!(reason(&denied), "confirmation_denied", "{denied}");
    assert_eq!(read_note(&root, &tab).unwrap(), "a");

    answer_editors(&ig, &[], &[]);
    ig.gf.allow();
    let allowed = write(&ig, &tab, "b", Some("replace")).await;

    assert_eq!(allowed["ok"], true, "{allowed}");
    assert_eq!(read_note(&root, &tab).unwrap(), "b");
}

#[tokio::test]
async fn the_replace_dialog_shows_the_whole_new_content() {
    let (ig, root) = world(ON);
    let tab = note(&root, "a");
    answer_editors(&ig, &[], &[]);
    ig.gf.deny();
    let long: String = (0..60)
        .map(|i| format!("line {i:03} of the new note\n"))
        .collect();

    write(&ig, &tab, &long, Some("replace")).await;

    let shown = ig.gf.details(0);
    assert!(
        shown
            .iter()
            .any(|(_, value)| value.contains("line 059 of the new note")),
        "the dialog cut the new content: {shown:?}"
    );
}

#[tokio::test]
async fn close_and_restore() {
    let (ig, root) = world(ON);
    let tab = note(&root, "kept text");

    let closed = ig
        .run(&caller("S1"), "scratchpad.close", json!({"tab_id": tab}))
        .await;
    let while_closed = ig.run(&caller("S1"), "scratchpad.tabs", json!({})).await;
    let restored = ig
        .run(&caller("S1"), "scratchpad.restore", json!({"tab_id": tab}))
        .await;
    let listed = ig.run(&caller("S1"), "scratchpad.tabs", json!({})).await;
    let read = ig
        .run(&caller("S1"), "scratchpad.read", json!({"tab_id": tab}))
        .await;

    assert_eq!(closed["ok"], true, "{closed}");
    assert!(!while_closed["result"].to_string().contains(&tab));
    assert_eq!(restored["ok"], true, "{restored}");
    assert!(listed["result"].to_string().contains(&tab), "{listed}");
    assert_eq!(read["result"]["content"], "kept text", "{read}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn unknown_tab() {
    let (ig, _root) = world(ON);

    for (command, args) in [
        ("scratchpad.read", json!({"tab_id": "missing"})),
        ("scratchpad.close", json!({"tab_id": "missing"})),
        ("scratchpad.restore", json!({"tab_id": "missing"})),
    ] {
        let out = ig.run(&caller("S1"), command, args).await;

        assert_eq!(reason(&out), "unknown_tab", "{command}: {out}");
    }
    answer_editors(&ig, &[], &[]);
    let write = write(&ig, "missing", "b", None).await;
    assert_eq!(reason(&write), "unknown_tab", "{write}");
}

#[tokio::test]
async fn geometry_round_trip() {
    let (ig, _root) = world(ON);
    let geometry = json!({"x": 10, "y": 20, "w": 480, "h": 360}).to_string();

    let set = ig
        .run(
            &caller("S1"),
            "scratchpad.set-geometry",
            json!({"panel_id": "scratchpad", "geometry_json": geometry, "opacity": 0.8}),
        )
        .await;
    let got = ig
        .run(
            &caller("S1"),
            "scratchpad.geometry",
            json!({"panel_id": "scratchpad"}),
        )
        .await;

    assert_eq!(set["ok"], true, "{set}");
    assert_eq!(got["result"]["geometry_json"], geometry, "{got}");
    assert_eq!(got["result"]["opacity"], 0.8, "{got}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn path_returns_the_active_and_default_paths() {
    let (ig, root) = world(ON);

    let out = ig.run(&caller("S1"), "scratchpad.path", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        out["result"]["path"],
        root.to_string_lossy().as_ref(),
        "{out}"
    );
    assert_eq!(
        out["result"]["default_path"],
        crate::scratchpad::default_scratchpad_dir()
            .to_string_lossy()
            .as_ref(),
        "{out}"
    );
}

/// Runs the agent's append of `b` to a note holding `a`, with `outside` acting between the read
/// and the write.
fn append_after(outside: impl FnOnce(&Path)) -> (PathBuf, String, Result<(), &'static str>) {
    let root = std::env::temp_dir().join(format!("nergal-scratch-agent-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    let tab = note(&root, "a");
    let file = root.join(format!("scratch-{tab}.md"));
    let answer = write_checked(&root, &tab, "b", true, None, |root, tab, text, expected| {
        outside(&file);
        save_note(root, tab, text, expected)
    })
    .unwrap();
    let answer = answer.map(|_| ()).map_err(|error| error.reason);
    (root, tab, answer)
}

#[test]
fn an_agent_write_meets_a_change_after_its_read() {
    let (root, tab, answer) = append_after(|file| std::fs::write(file, "ax").unwrap());

    assert_eq!(read_note(&root, &tab).unwrap(), "ax");
    assert_eq!(answer, Err("tab_changed"));
}

#[test]
fn an_agent_write_meets_a_deletion_after_its_read() {
    let (root, tab, answer) = append_after(|file| std::fs::remove_file(file).unwrap());

    assert!(!root.join(format!("scratch-{tab}.md")).exists());
    assert_eq!(answer, Err("tab_changed"));
}
