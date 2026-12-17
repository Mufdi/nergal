use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use super::linear_support::{
    KEY, ORG, closed_out, linear_world, note_text, put_vault_note, seed_active_workspace,
};
use super::support::Ig;
use crate::agents::AgentId;
use crate::agents::state::OwnerKey;
use crate::config::AgentControlConfig;
use crate::ctl::commands::git_files_support::{FREE, ON, caller, reason};
use crate::ctl::fake_host::{ConfirmStep, session_row};
use crate::ctl::host::ConfirmOutcome;
use crate::linear::vault_notes::content_hash;
use crate::linear::{mirror, model};
use crate::mcp::DaemonContext;
use crate::mcp::delivery::{EmitHandle, NotReady, SessionDelivery, SettleCallback};
use crate::models::{LaunchOptions, PermissionPreset};

const ORIGINAL: &str = "ORIGINAL-ISSUE-TEXT";
const INJECTED: &str = "INJECTED-AFTER-THE-DIALOG";

#[derive(Default)]
struct Wire {
    reason: Mutex<Option<NotReady>>,
    pastes: Mutex<Vec<(String, String)>>,
}

impl Wire {
    fn pasted(&self) -> Vec<(String, String)> {
        self.pastes.lock().unwrap().clone()
    }
}

impl SessionDelivery for Wire {
    fn wake_idle(
        &self,
        session_id: &str,
        note: &str,
        on_settled: SettleCallback,
    ) -> anyhow::Result<()> {
        self.pastes
            .lock()
            .unwrap()
            .push((session_id.to_string(), note.to_string()));
        on_settled(true);
        Ok(())
    }

    fn ready_for_wake(&self, _session_id: &str) -> Option<OwnerKey> {
        Some(OwnerKey::Completed)
    }

    fn not_ready_reason(&self, _session_id: &str) -> Option<NotReady> {
        *self.reason.lock().unwrap()
    }

    fn emit(&self, _event: &str, _payload: Value) {}

    fn emit_handle(&self) -> EmitHandle {
        Box::new(|_, _| {})
    }
}

fn live(ig: &Ig, id: &str) {
    ig.gf
        .env
        .ctx
        .agents
        .register_session(id, AgentId::claude_code());
    ig.gf.env.ctx.agents.mark_live(id, &format!("pty-{id}"));
}

fn set_description(ctx: &DaemonContext, description: &str) {
    ctx.with_db(|db| {
        let issue: model::Issue = serde_json::from_value(json!({
            "id": "abc-690",
            "identifier": "FRI-690",
            "title": "Composed issue",
            "description": description,
            "priority": 2,
            "team": {"id": "t1"},
            "updatedAt": "2026-12-15T00:00:00Z",
        }))?;
        mirror::upsert_issue(db.conn(), &issue, false)
    })
    .unwrap();
}

fn prompt_world(control: AgentControlConfig) -> (Ig, Arc<Wire>) {
    let mut ig = linear_world(control);
    ig.seed_issue("t1", "abc-690", "FRI-690");
    set_description(&ig.gf.env.ctx, ORIGINAL);
    ig.gf.session("S2", "W1");
    live(&ig, "S2");
    let wire = Arc::new(Wire::default());
    ig.gf.env.ctx.delivery = wire.clone();
    (ig, wire)
}

fn bypassed_session(ig: &Ig, id: &str) {
    let mut row = session_row(id, "W1", id);
    row.launch_options = Some(LaunchOptions {
        permission_preset: PermissionPreset::Bypass,
        ..Default::default()
    });
    ig.gf.env.ctx.with_db(|db| db.create_session(&row)).unwrap();
    live(ig, id);
}

fn linear_events(ig: &Ig) -> usize {
    ig.gf
        .domain_events()
        .iter()
        .filter(|event| event["domain"] == "linear")
        .count()
}

async fn comment(ig: &Ig, text: &str) -> Value {
    ig.run(
        &caller("S1"),
        "linear.comment",
        json!({"issue": "FRI-1", "text": text}),
    )
    .await
}

async fn close_out(ig: &Ig, args: Value) -> Value {
    ig.run(&caller("S1"), "linear.close-out", args).await
}

fn switch_workspace_during_the_dialog(ig: &Ig) {
    seed_active_workspace(ig, ORG);
    ig.gf
        .env
        .ctx
        .with_db(|db| mirror::upsert_workspace(db.conn(), "org-2", "Other", Some("other"), 2))
        .unwrap();
    let ctx = ig.gf.env.ctx.clone();
    ig.gf.script(ConfirmStep::Do(
        Box::new(move || {
            ctx.with_db(|db| mirror::set_active_org(db.conn(), Some("org-2")))
                .unwrap();
        }),
        ConfirmOutcome::Allow,
    ));
}

#[tokio::test]
async fn a_comment_with_no_key_answers_no_linear_key_and_posts_nothing() {
    let ig = linear_world(FREE);
    ig.fake.linear.fail_with("no active Linear workspace");

    let out = comment(&ig, "ok").await;

    assert_eq!(reason(&out), "no_linear_key", "{out}");
    assert!(ig.fake.linear.posted().is_empty());
    assert_eq!(linear_events(&ig), 0, "a failed call refreshes nothing");
}

#[tokio::test]
async fn a_close_out_with_no_key_neither_unbinds_nor_marks_closed_out() {
    let ig = linear_world(FREE);
    ig.bind_issue("S1", "i1");
    ig.fake.linear.fail_with("no active Linear workspace");

    let with_comment = close_out(&ig, json!({"issue": "FRI-1", "comment": "wrapped up"})).await;
    let with_state = close_out(&ig, json!({"issue": "FRI-1", "state": "Done"})).await;

    assert_eq!(reason(&with_comment), "no_linear_key", "{with_comment}");
    assert_eq!(reason(&with_state), "no_linear_key", "{with_state}");
    assert_eq!(ig.active_issue("S1").as_deref(), Some("i1"));
    assert!(closed_out(&ig).is_empty());
    assert!(ig.fake.linear.posted().is_empty());
    assert_eq!(linear_events(&ig), 0);
}

#[tokio::test]
async fn a_close_out_with_neither_state_nor_comment_still_closes_without_a_key() {
    let ig = linear_world(FREE);
    ig.bind_issue("S1", "i1");
    ig.fake.linear.fail_with("no active Linear workspace");

    let out = close_out(&ig, json!({"issue": "FRI-1"})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.active_issue("S1"), None);
}

#[tokio::test]
async fn close_out_returns_the_timestamp_the_core_stored_with_the_comment() {
    let ig = linear_world(FREE);
    ig.bind_issue("S1", "i1");
    ig.fake.linear.slow(Duration::from_millis(1_100));

    let out = close_out(
        &ig,
        json!({"issue": "FRI-1", "state": "Done", "comment": "wrapped up"}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    let stored: i64 = ig
        .gf
        .env
        .ctx
        .with_db(|db| {
            Ok(db.conn().query_row(
                "SELECT created_at FROM linear_comments WHERE issue_id = 'i1'",
                [],
                |row| row.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(out["result"]["posted_at"], stored, "{out}");
}

#[tokio::test]
async fn sync_select_teams_and_send_issue_refresh_the_open_panel() {
    let (ig, _wire) = prompt_world(ON);
    seed_active_workspace(&ig, ORG);

    let before = linear_events(&ig);
    let synced = ig.run(&caller("S1"), "linear.sync", json!({})).await;
    let after_sync = linear_events(&ig);
    let selected = ig
        .run(
            &caller("S1"),
            "linear.select-teams",
            json!({"team_ids": ["t1"]}),
        )
        .await;
    let after_select = linear_events(&ig);
    let sent = ig
        .run(
            &caller("S1"),
            "linear.send-issue",
            json!({"session_id": "S2", "issue": "FRI-690"}),
        )
        .await;
    let after_send = linear_events(&ig);

    assert_eq!(synced["ok"], true, "{synced}");
    assert_eq!(selected["ok"], true, "{selected}");
    assert_eq!(sent["ok"], true, "{sent}");
    assert_eq!(after_sync, before + 1, "sync");
    assert_eq!(after_select, after_sync + 1, "select-teams");
    assert_eq!(after_send, after_select + 1, "send-issue");
}

#[tokio::test]
async fn a_mirror_edited_after_the_dialog_does_not_change_the_text_sent() {
    let (ig, wire) = prompt_world(ON);
    bypassed_session(&ig, "T-bypass");
    let ctx = ig.gf.env.ctx.clone();
    ig.gf.script(ConfirmStep::Do(
        Box::new(move || set_description(&ctx, INJECTED)),
        ConfirmOutcome::Allow,
    ));

    let out = ig
        .run(
            &caller("S1"),
            "linear.send-issue",
            json!({"session_id": "T-bypass", "issue": "FRI-690"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let pasted = wire.pasted();
    assert_eq!(pasted.len(), 1, "{pasted:?}");
    assert!(pasted[0].1.contains(ORIGINAL), "{}", pasted[0].1);
    assert!(!pasted[0].1.contains(INJECTED), "{}", pasted[0].1);
}

#[tokio::test]
async fn a_mirror_edited_after_the_dialog_does_not_change_the_first_prompt_of_a_worktree() {
    let (ig, _wire) = prompt_world(ON);
    ig.gf
        .host()
        .set_build(|req| Ok(session_row("built-x", &req.workspace_id, "FRI-690")));
    let ctx = ig.gf.env.ctx.clone();
    ig.gf.script(ConfirmStep::Do(
        Box::new(move || set_description(&ctx, INJECTED)),
        ConfirmOutcome::Allow,
    ));

    let out = ig
        .run(
            &caller("S1"),
            "linear.spawn-worktree",
            json!({"workspace_id": "W1", "issue": "FRI-690", "permission_preset": "bypass"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let builds = ig.gf.host().build_calls();
    assert_eq!(builds.len(), 1);
    assert!(builds[0].prompt.contains(ORIGINAL), "{}", builds[0].prompt);
    assert!(!builds[0].prompt.contains(INJECTED), "{}", builds[0].prompt);
}

#[tokio::test]
async fn a_comment_does_not_follow_a_workspace_switch_made_after_the_dialog() {
    let ig = linear_world(ON);
    switch_workspace_during_the_dialog(&ig);

    let out = comment(&ig, "ok").await;

    assert_eq!(reason(&out), "changed", "{out}");
    assert!(ig.fake.linear.posted().is_empty());
}

#[tokio::test]
async fn a_close_out_does_not_follow_a_workspace_switch_made_after_the_dialog() {
    let ig = linear_world(ON);
    ig.bind_issue("S1", "i1");
    switch_workspace_during_the_dialog(&ig);

    let out = close_out(&ig, json!({"issue": "FRI-1", "comment": "wrapped up"})).await;

    assert_eq!(reason(&out), "changed", "{out}");
    assert!(ig.fake.linear.posted().is_empty());
    assert_eq!(ig.active_issue("S1").as_deref(), Some("i1"));
    assert!(closed_out(&ig).is_empty());
}

#[tokio::test]
async fn the_comment_and_close_out_dialogs_name_the_workspace() {
    let ig = linear_world(ON);
    ig.bind_issue("S1", "i1");
    seed_active_workspace(&ig, ORG);

    let posted = comment(&ig, "ok").await;
    let closed = close_out(&ig, json!({"issue": "FRI-1", "comment": "wrapped up"})).await;

    assert_eq!(posted["ok"], true, "{posted}");
    assert_eq!(closed["ok"], true, "{closed}");
    for prompt in 0..2 {
        let shown = ig.gf.details(prompt);
        assert!(
            shown.contains(&("Workspace".to_string(), "Example".to_string())),
            "dialog {prompt}: {shown:?}"
        );
    }
}

#[tokio::test]
async fn reinject_into_another_session_waits_for_a_clean_idle_input() {
    let (ig, wire) = prompt_world(ON);
    *wire.reason.lock().unwrap() = Some(NotReady::Running);

    let busy = ig
        .run(
            &caller("S1"),
            "linear.reinject",
            json!({"session_id": "S2", "issue": "FRI-690"}),
        )
        .await;
    let own = ig
        .run(
            &caller("S1"),
            "linear.reinject",
            json!({"session_id": "S1", "issue": "FRI-690"}),
        )
        .await;
    *wire.reason.lock().unwrap() = None;
    let idle = ig
        .run(
            &caller("S1"),
            "linear.reinject",
            json!({"session_id": "S2", "issue": "FRI-690"}),
        )
        .await;

    assert_eq!(reason(&busy), "not_ready", "{busy}");
    assert_eq!(
        own["ok"], true,
        "{own}: the caller's own session is not checked"
    );
    assert_eq!(idle["ok"], true, "{idle}");
    let pastes = ig.fake.pty.pastes.lock().unwrap().clone();
    assert_eq!(
        pastes
            .iter()
            .map(|paste| paste.0.as_str())
            .collect::<Vec<_>>(),
        vec!["S1", "S2"],
        "the busy session got no paste"
    );
}

#[tokio::test]
async fn the_add_workspace_dialog_says_the_organization_is_known_only_after_allow() {
    let ig = linear_world(ON);
    ig.fake.linear.script_organization(ORG, "Example");

    let out = ig
        .run(
            &caller("S1"),
            "linear.add-workspace",
            json!({"api_key": KEY}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["name"], "Example", "{out}");
    let shown = ig.gf.details(0);
    assert!(
        shown
            .iter()
            .any(|(label, value)| label == "Workspace" && value.contains("after you click Allow")),
        "{shown:?}"
    );
    let rows = ig.gf.env.rows();
    let added = rows
        .iter()
        .find(|row| row.command == "linear.add-workspace")
        .unwrap();
    assert!(
        added.args_summary.contains("Example") && added.args_summary.contains(ORG),
        "{}",
        added.args_summary
    );
    assert!(!added.args_summary.contains(KEY), "{}", added.args_summary);
}

#[test]
fn args_dash_reads_the_json_object_from_stdin() {
    let argv: Vec<String> = ["linear.add-workspace", "--args", "-"]
        .iter()
        .map(|part| part.to_string())
        .collect();
    let mut stdin = std::io::Cursor::new(format!("{{\"api_key\": \"{KEY}\"}}"));

    let parsed = crate::ctl::client::parse_with_stdin(&argv, &mut stdin).unwrap();

    assert_eq!(parsed.command, "linear.add-workspace");
    assert_eq!(parsed.args, json!({"api_key": KEY}));
    assert!(!argv.iter().any(|part| part.contains(KEY)));
}

#[test]
fn args_dash_refuses_stdin_that_is_not_a_json_object() {
    let argv: Vec<String> = ["linear.add-workspace", "--args", "-"]
        .iter()
        .map(|part| part.to_string())
        .collect();

    for stdin in ["not json", "[1, 2]", ""] {
        let mut cursor = std::io::Cursor::new(stdin.to_string());
        let error = crate::ctl::client::parse_with_stdin(&argv, &mut cursor).unwrap_err();
        assert!(error.0.contains("--args"), "{stdin}: {}", error.0);
    }
}

#[test]
fn inline_args_still_work_and_never_touch_stdin() {
    let argv: Vec<String> = ["settings.get", "--args", "{\"key\": \"a\"}"]
        .iter()
        .map(|part| part.to_string())
        .collect();
    let mut stdin = std::io::Cursor::new("ignored".to_string());

    let parsed = crate::ctl::client::parse_with_stdin(&argv, &mut stdin).unwrap();

    assert_eq!(parsed.args, json!({"key": "a"}));
    assert_eq!(stdin.position(), 0);
}

#[test]
fn the_add_workspace_help_recommends_stdin_for_the_key() {
    let spec = crate::ctl::registry::find("linear.add-workspace").unwrap();

    let schema = spec.to_json().to_string();

    assert!(schema.contains("--args -"), "{schema}");
}

#[tokio::test]
async fn select_teams_refuses_an_unknown_team_and_leaves_the_selection_alone() {
    let ig = linear_world(ON);
    seed_active_workspace(&ig, ORG);

    let out = ig
        .run(
            &caller("S1"),
            "linear.select-teams",
            json!({"team_ids": ["t1", "nope"]}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert!(
        out["error"]["message"].to_string().contains("nope"),
        "{out}"
    );
    assert_eq!(ig.fake.linear.restart_count(), 0);
    let stored = ig
        .gf
        .env
        .ctx
        .with_db(|db| mirror::get_sync_state(db.conn()))
        .unwrap()
        .selected_team_ids;
    assert!(stored.is_empty(), "{stored:?}");
}

#[tokio::test]
async fn select_teams_collapses_a_repeated_team() {
    let ig = linear_world(ON);
    seed_active_workspace(&ig, ORG);

    let out = ig
        .run(
            &caller("S1"),
            "linear.select-teams",
            json!({"team_ids": ["t1", "t1", "t1"]}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["selected_team_ids"], json!(["t1"]), "{out}");
}

#[test]
fn the_send_issue_help_does_not_claim_the_command_prefix_rule() {
    let spec = crate::ctl::registry::find("linear.send-issue").unwrap();

    let shown = spec.to_json().to_string();

    assert!(!shown.contains("starts like a command"), "{shown}");
    assert!(shown.contains("without approval prompts"), "{shown}");
}

#[tokio::test]
async fn a_spawn_over_an_oversized_block_gets_its_own_hint_not_an_error_about_prompt() {
    let (ig, _wire) = prompt_world(ON);
    set_description(&ig.gf.env.ctx, &"x".repeat(17_000));

    let out = ig
        .run(
            &caller("S1"),
            "linear.spawn-worktree",
            json!({"workspace_id": "W1", "issue": "FRI-690"}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert!(
        !out["error"]["message"].to_string().contains("`prompt`"),
        "{out}"
    );
    let hint = out["error"]["hint"].as_str().unwrap_or_default();
    assert!(hint.contains("session.create-worktree"), "{out}");
    assert!(ig.gf.host().build_calls().is_empty());
}

#[test]
fn the_vault_write_never_runs_on_the_read_pool() {
    let source = include_str!("linear_vault.rs");
    let start = source.find("async fn write_note(").unwrap();
    let end = source[start..]
        .find("pub(super) fn write_checked(")
        .unwrap()
        + start;

    let body = &source[start..end];

    assert!(body.contains("effect(None"));
    assert!(
        !body.contains("read_ctl(") && !body.contains("db_read("),
        "the write step shares the effect thread with its path check"
    );
}

fn vault_world(control: AgentControlConfig) -> (Ig, PathBuf) {
    let ig = Ig::new(control);
    ig.gf.workspace("W1");
    ig.gf.session("S1", "W1");
    let vault = ig.seed_vault("W1");
    (ig, vault)
}

async fn vault_call(ig: &Ig, command: &str, project_dir: &str, extra: Value) -> Value {
    let mut args = json!({"workspace_id": "W1", "project_dir": project_dir, "issue": "FRI-9"});
    for (key, value) in extra.as_object().cloned().unwrap_or_default() {
        args[key] = value;
    }
    ig.run(&caller("S1"), command, args).await
}

fn outside_note(ig: &Ig, text: &str) -> PathBuf {
    let linear = ig.gf.root().join("outside").join("X").join("Linear");
    std::fs::create_dir_all(&linear).unwrap();
    let path = linear.join("FRI-9.md");
    std::fs::write(&path, text).unwrap();
    path
}

#[cfg(unix)]
#[tokio::test]
async fn a_projects_folder_that_is_a_link_out_of_the_vault_reaches_no_note() {
    let (ig, vault) = vault_world(FREE);
    let text = note_text("FRI-9", "Backlog", "backlog", "\nOutside.\n");
    let target = outside_note(&ig, &text);
    std::os::unix::fs::symlink(ig.gf.root().join("outside"), vault.join("Projects")).unwrap();

    let listed = ig
        .run(
            &caller("S1"),
            "linear.vault-list",
            json!({"workspace_id": "W1"}),
        )
        .await;
    let opened = vault_call(&ig, "linear.vault-read", "X", json!({})).await;
    let written = vault_call(
        &ig,
        "linear.vault-write",
        "X",
        json!({"body": "x", "expected_hash": content_hash(&text)}),
    )
    .await;

    assert_eq!(reason(&listed), "path_denied", "{listed}");
    assert_eq!(reason(&opened), "path_denied", "{opened}");
    assert_eq!(reason(&written), "path_denied", "{written}");
    assert_eq!(std::fs::read_to_string(target).unwrap(), text);
}

#[tokio::test]
async fn a_note_under_an_agent_config_folder_is_not_writable() {
    let (ig, vault) = vault_world(FREE);
    let text = note_text("FRI-9", "Backlog", "backlog", "\nOld.\n");
    let path = put_vault_note(&vault, ".claude", "FRI-9", &text);

    let written = vault_call(
        &ig,
        "linear.vault-write",
        ".claude",
        json!({"body": "x", "expected_hash": content_hash(&text)}),
    )
    .await;

    assert_eq!(reason(&written), "path_denied", "{written}");
    assert_eq!(std::fs::read_to_string(path).unwrap(), text);
}

#[cfg(unix)]
#[tokio::test]
async fn a_vault_behind_a_link_the_user_chose_still_works() {
    let (ig, vault) = vault_world(FREE);
    let text = note_text("FRI-9", "Backlog", "backlog", "\nOld.\n");
    let path = put_vault_note(&vault, "Alpha", "FRI-9", &text);
    let linked = ig.gf.root().join("vault-link");
    std::os::unix::fs::symlink(&vault, &linked).unwrap();
    let config = crate::obsidian::config::ObsidianConfig {
        vault_root: Some(linked.to_string_lossy().into_owned()),
        ..crate::obsidian::config::ObsidianConfig::defaults()
    };
    ig.gf
        .env
        .ctx
        .with_db(|db| db.upsert_obsidian_config("W1", &config))
        .unwrap();

    let opened = vault_call(&ig, "linear.vault-read", "Alpha", json!({})).await;
    let written = vault_call(
        &ig,
        "linear.vault-write",
        "Alpha",
        json!({"body": "new", "expected_hash": content_hash(&text)}),
    )
    .await;

    assert_eq!(opened["ok"], true, "{opened}");
    assert_eq!(written["ok"], true, "{written}");
    assert!(std::fs::read_to_string(path).unwrap().ends_with("new"));
}

#[cfg(unix)]
#[test]
fn a_folder_swapped_for_a_link_after_the_check_leaves_the_target_untouched() {
    let base = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(base.path()).unwrap();
    let text = note_text("FRI-9", "Backlog", "backlog", "\nOld.\n");
    let note = put_vault_note(&root, "Alpha", "FRI-9", &text);
    let outside = root.join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("FRI-9.md"), &text).unwrap();
    let linear = note.parent().unwrap().to_path_buf();
    std::fs::rename(&linear, root.join("Linear.real")).unwrap();
    std::os::unix::fs::symlink(&outside, &linear).unwrap();

    let error = super::linear_vault::write_checked(
        &note,
        "FRI-9",
        "pwned",
        &content_hash(&text),
        &Default::default(),
    )
    .unwrap_err();

    assert_eq!(error.reason, "path_denied", "{error:?}");
    assert_eq!(
        std::fs::read_to_string(outside.join("FRI-9.md")).unwrap(),
        text
    );
    assert_eq!(
        std::fs::read_to_string(root.join("Linear.real").join("FRI-9.md")).unwrap(),
        text
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_note_that_became_a_link_is_not_followed() {
    let (ig, vault) = vault_world(FREE);
    let text = note_text("FRI-9", "Backlog", "backlog", "\nOld.\n");
    let path = put_vault_note(&vault, "Alpha", "FRI-9", &text);
    let target = outside_note(&ig, &text);
    std::fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(&target, &path).unwrap();

    let written = vault_call(
        &ig,
        "linear.vault-write",
        "Alpha",
        json!({"body": "x", "expected_hash": content_hash(&text)}),
    )
    .await;

    assert_eq!(reason(&written), "path_denied", "{written}");
    assert_eq!(std::fs::read_to_string(target).unwrap(), text);
}
