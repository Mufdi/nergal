use serde_json::{Value, json};

use super::fake_host::{ConfirmStep, session_row};
use super::host::ConfirmOutcome;
use super::sessions_layout_support::*;
use crate::agent_skill::{SkillTarget, SkillTargets};
use crate::agents::AgentId;

fn world(control: crate::config::AgentControlConfig) -> SlEnv {
    let sl = SlEnv::new(control);
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
    sl.session("S2", "W1", "target");
    sl
}

fn script_pending(sl: &SlEnv, sessions: &[&str], workspaces: &[&str]) {
    let answers = (0..8)
        .map(|_| Ok(json!({"session_ids": sessions, "workspace_ids": workspaces})))
        .collect();
    sl.fake().script_frontend("ui.pending-deletes", answers);
}

async fn targets_of_s2(sl: &SlEnv) -> Vec<(&'static str, Value)> {
    sl.make_live("S2", AgentId::claude_code());
    let caller = session_caller("S1");
    vec![
        (
            "session.open",
            sl.run(&caller, "session.open", json!({"session_id": "S2"}))
                .await,
        ),
        (
            "ui.action",
            sl.run(
                &caller,
                "ui.action",
                json!({"id": "open-git", "session_id": "S2"}),
            )
            .await,
        ),
        (
            "pane.split",
            sl.run(&caller, "pane.split", json!({"session_id": "S2"}))
                .await,
        ),
        (
            "session.send",
            sl.run(
                &caller,
                "session.send",
                json!({"session_id": "S2", "text": "hi"}),
            )
            .await,
        ),
    ]
}

#[tokio::test]
async fn other_targets_of_a_session_being_deleted() {
    let sl = world(ON);
    script_pending(&sl, &["S2"], &[]);

    for (command, out) in targets_of_s2(&sl).await {
        assert_eq!(reason(&out), "pending_delete", "{command}: {out}");
    }
    assert!(sl.delivery.pastes().is_empty());
    assert!(sl.fake().calls_to("pane.split").is_empty());
    assert!(sl.fake().calls_to("ui.action").is_empty());
}

#[tokio::test]
async fn a_workspace_in_its_window_takes_its_sessions_with_it() {
    let sl = world(ON);
    script_pending(&sl, &[], &["W1"]);

    for (command, out) in targets_of_s2(&sl).await {
        assert_eq!(reason(&out), "pending_delete", "{command}: {out}");
    }
    assert!(sl.delivery.pastes().is_empty());
}

#[tokio::test]
async fn a_session_outside_every_grace_window_is_still_a_target() {
    let sl = world(ON);
    script_pending(&sl, &["other"], &["other"]);

    let out = sl
        .run(
            &session_caller("S1"),
            "pane.split",
            json!({"session_id": "S2"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(sl.fake().calls_to("pane.split").len(), 1);
}

#[tokio::test]
async fn the_workspace_the_window_gets_carries_the_capabilities_of_its_sessions() {
    let sl = SlEnv::new(ON);
    sl.plain_workspace("W1");
    sl.session("S1", "W1", "caller");

    let out = sl
        .run(
            &session_caller("S1"),
            "workspace.init-git",
            json!({"workspace_id": "W1"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let sent = &sl.fake().calls_to("ui.workspace-upsert")[0].args;
    let capabilities = &sent["workspace"]["sessions"][0]["agent_capabilities"];
    assert!(
        capabilities.as_array().is_some_and(|c| !c.is_empty()),
        "the sidebar would lose the resume options of every session: {sent}"
    );
}

fn approve_world() -> SlEnv {
    let sl = world(ON);
    sl.pending_request("R1", "S1", "W1");
    sl.host
        .script_approve(Ok(session_row("new-1", "W1", "feature")));
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Allow));
    sl
}

#[tokio::test]
async fn approve_shows_the_override() {
    let sl = approve_world();

    sl.run(
        &session_caller("S2"),
        "worktree.approve",
        json!({"request_id": "R1", "preset": "bypass", "prompt": "do something else"}),
    )
    .await;

    let lines = details_of(&sl.prompt_json(0));
    assert_eq!(
        detail(&lines, "Preset"),
        Some("bypass (requested: default)"),
        "{lines:?}"
    );
    assert_eq!(
        detail(&lines, "Prompt"),
        Some("do something else (requested: do the thing)")
    );
}

#[tokio::test]
async fn an_approval_without_edits_shows_the_request_as_it_is() {
    let sl = approve_world();

    sl.run(
        &session_caller("S2"),
        "worktree.approve",
        json!({"request_id": "R1"}),
    )
    .await;

    let lines = details_of(&sl.prompt_json(0));
    assert_eq!(detail(&lines, "Preset"), Some("default"));
    assert_eq!(detail(&lines, "Prompt"), Some("do the thing"));
}

async fn create_asks(agent: &str, preset: &str) -> bool {
    let sl = world(ON);
    let out = sl
        .run(
            &session_caller("S1"),
            "session.create",
            json!({
                "workspace_id": "W1", "name": "docs", "prompt": "go",
                "agent": agent, "permission_preset": preset,
            }),
        )
        .await;
    assert_eq!(out["ok"], true, "{agent} {preset}: {out}");
    !sl.fake().confirm_prompts().is_empty()
}

#[tokio::test]
async fn session_create_asks_for_the_presets_that_escalate_for_that_agent() {
    assert!(create_asks("codex", "accept-edits").await);
    assert!(create_asks("claude-code", "auto").await);
    assert!(create_asks("claude-code", "bypass").await);
    assert!(!create_asks("claude-code", "accept-edits").await);
    assert!(!create_asks("codex", "auto").await);
    assert!(!create_asks("claude-code", "plan").await);
}

#[tokio::test]
async fn the_dialog_that_session_create_opens_for_a_codex_preset_says_why() {
    let sl = world(ON);

    sl.run(
        &session_caller("S1"),
        "session.create",
        json!({"workspace_id": "W1", "name": "docs", "agent": "codex", "permission_preset": "accept-edits"}),
    )
    .await;

    let prompt = sl.prompt_json(0);
    assert!(
        prompt["why"]
            .as_str()
            .is_some_and(|why| why.contains("without approval prompts")),
        "{prompt}"
    );
}

#[tokio::test]
async fn the_delete_dialog_names_the_worktree_path() {
    let sl = world(ON);
    let mut row = session_row("S3", "W1", "feature");
    row.worktree_path = Some("/wt/feature".into());
    sl.env.ctx.with_db(|db| db.create_session(&row)).unwrap();

    sl.run(
        &session_caller("S1"),
        "session.delete",
        json!({"session_id": "S3"}),
    )
    .await;

    let lines = details_of(&sl.prompt_json(0));
    assert_eq!(detail(&lines, "Worktree"), Some("/wt/feature"), "{lines:?}");
}

#[tokio::test]
async fn tab_open_takes_no_cwd() {
    let sl = world(FREE);

    let out = sl
        .run(
            &session_caller("S1"),
            "tab.open",
            json!({"type": "file", "path": "a.md", "cwd": "/etc"}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert!(sl.fake().calls_to("tab.open").is_empty());
}

#[tokio::test]
async fn install_on_enable_through_ctl() {
    let mut sl = SlEnv::new(OFF);
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
    let root = sl.env.dir.path().join("skills-root");
    sl.env.ctx.ctl.skill_targets = Some(SkillTargets {
        claude: SkillTarget {
            dir: root.join("claude-skills"),
        },
        codex: SkillTarget {
            dir: root.join("codex-skills"),
        },
    });

    let on = sl
        .run(
            &session_caller("S1"),
            "agent-control.set",
            json!({"enabled": true}),
        )
        .await;

    assert_eq!(on["ok"], true, "{on}");
    assert_eq!(on["result"]["skill"]["claude"], "installed", "{on}");
    assert_eq!(on["result"]["skill"]["codex"], "installed", "{on}");
    assert!(root.join("claude-skills/nergal/SKILL.md").exists());
    assert!(root.join("codex-skills/nergal/SKILL.md").exists());
}

#[tokio::test]
async fn unwritable_directory() {
    let mut sl = SlEnv::new(OFF);
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
    let root = sl.env.dir.path().join("skills-root");
    std::fs::create_dir_all(&root).unwrap();
    let blocker = root.join("codex-skills");
    std::fs::write(&blocker, "a file where the directory should be").unwrap();
    sl.env.ctx.ctl.skill_targets = Some(SkillTargets {
        claude: SkillTarget {
            dir: root.join("claude-skills"),
        },
        codex: SkillTarget { dir: blocker },
    });

    let on = sl
        .run(
            &session_caller("S1"),
            "agent-control.set",
            json!({"enabled": true}),
        )
        .await;

    assert_eq!(on["ok"], true, "{on}");
    assert_eq!(on["result"]["enabled"], true, "{on}");
    assert_eq!(on["result"]["skill"]["claude"], "installed", "{on}");
    assert_eq!(on["result"]["skill"]["codex"], "failed", "{on}");
    assert!(
        root.join("claude-skills/nergal/SKILL.md").exists(),
        "the Claude Code skill is written"
    );

    let off = sl
        .run(
            &session_caller("S1"),
            "agent-control.set",
            json!({"enabled": false}),
        )
        .await;

    assert_eq!(off["result"]["skill"]["claude"], "removed", "{off}");
    assert!(!root.join("claude-skills/nergal").exists());
}

#[tokio::test]
async fn a_switch_change_with_no_skill_targets_carries_no_skill_field() {
    let sl = SlEnv::new(OFF);
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");

    let on = sl
        .run(
            &session_caller("S1"),
            "agent-control.set",
            json!({"enabled": true}),
        )
        .await;

    assert_eq!(on["ok"], true, "{on}");
    assert!(on["result"].get("skill").is_none(), "{on}");
}
