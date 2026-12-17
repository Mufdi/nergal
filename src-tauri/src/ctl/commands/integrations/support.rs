use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use super::ports_fakes::FakePorts;
use crate::config::AgentControlConfig;
use crate::ctl::commands::git_files_support::Gf;
use crate::ctl::confirm_gate::ConfirmGate;
use crate::linear::{mirror, model};
use crate::mcp::CallerInfo;

pub(crate) struct Ig {
    pub gf: Gf,
    pub fake: FakePorts,
}

impl Ig {
    pub(crate) fn new(control: AgentControlConfig) -> Self {
        let mut gf = Gf::new(control);
        let fake = FakePorts::new(gf.root());
        let ports = fake.ports();
        gf.runtime(|mut ctl| {
            ctl.confirm_gate = Arc::new(ConfirmGate::with_destructive_cooldown(Duration::ZERO));
            ctl.with_ports(ports)
        });
        Self { gf, fake }
    }

    pub(crate) async fn run(&self, who: &CallerInfo, command: &str, args: Value) -> Value {
        self.gf.run(who, command, args).await
    }

    pub(crate) fn seed_team_with_states(&self, team_id: &str, states: &[(&str, &str)]) {
        self.gf
            .env
            .ctx
            .with_db(|db| {
                mirror::upsert_team(db.conn(), team_id, "Team", "TM", 1)?;
                for (id, name) in states {
                    let state: model::WorkflowState = serde_json::from_value(
                        json!({"id": id, "name": name, "type": "started", "position": 1.0}),
                    )?;
                    mirror::upsert_workflow_state(db.conn(), &state, team_id)?;
                }
                Ok(())
            })
            .unwrap();
    }

    pub(crate) fn seed_issue(&self, team_id: &str, id: &str, identifier: &str) {
        self.gf
            .env
            .ctx
            .with_db(|db| {
                let issue: model::Issue = serde_json::from_value(json!({
                    "id": id,
                    "identifier": identifier,
                    "title": "Fixture issue",
                    "priority": 2,
                    "team": {"id": team_id},
                    "updatedAt": "2026-12-15T00:00:00Z",
                }))?;
                mirror::upsert_issue(db.conn(), &issue, false)
            })
            .unwrap();
    }

    pub(crate) fn bind_issue(&self, session_id: &str, issue_id: &str) {
        self.gf
            .env
            .ctx
            .with_db(|db| db.set_active_linear_issue(session_id, Some(issue_id)))
            .unwrap();
    }

    pub(crate) fn seed_thread(&self, id: &str, first: &str, second: &str) {
        self.gf
            .env
            .ctx
            .with_db(|db| {
                db.insert_cross_session_thread(&crate::db::CrossSessionThread {
                    id: id.to_string(),
                    originator_session: first.to_string(),
                    participants: vec![first.to_string(), second.to_string()],
                    status: "active".into(),
                    max_hops: 4,
                    msg_count: 0,
                    deadline_at: None,
                    created_at: 1,
                    summary: None,
                    summarized_at: None,
                    opened_at: None,
                })
            })
            .unwrap();
    }

    pub(crate) fn seed_vault(&self, workspace_id: &str) -> std::path::PathBuf {
        let root = self.gf.root().join("vault");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("note.md"), "# Note\n").unwrap();
        let config = crate::obsidian::config::ObsidianConfig {
            vault_root: Some(root.to_string_lossy().into_owned()),
            ..crate::obsidian::config::ObsidianConfig::defaults()
        };
        self.gf
            .env
            .ctx
            .with_db(|db| db.upsert_obsidian_config(workspace_id, &config))
            .unwrap();
        root
    }

    pub(crate) fn active_issue(&self, session_id: &str) -> Option<String> {
        self.gf
            .env
            .ctx
            .with_db(|db| {
                Ok(db
                    .find_session(session_id)?
                    .and_then(|s| s.active_linear_issue_id))
            })
            .unwrap()
    }
}

pub(crate) const LINEAR_READS: [&str; 13] = [
    "linear.status",
    "linear.validate-key",
    "linear.teams",
    "linear.issues",
    "linear.issue",
    "linear.projects",
    "linear.states",
    "linear.cycles",
    "linear.closed-out",
    "linear.workspaces",
    "linear.vault-list",
    "linear.vault-read",
    "linear.verify-comment",
];

pub(crate) const OTHER_READS: [&str; 27] = [
    "obsidian.config-get",
    "obsidian.uri",
    "obsidian.pre-bootstrap",
    "obsidian.templates",
    "obsidian.pins",
    "obsidian.read-note",
    "obsidian.resolve-note",
    "obsidian.injection-tier",
    "scratchpad.path",
    "scratchpad.tabs",
    "scratchpad.read",
    "scratchpad.geometry",
    "summary.get",
    "agent.list",
    "agent.resolve",
    "agent.overrides",
    "hooks.status",
    "updater.check",
    "updater.release-notes",
    "updater.downloaded",
    "system.health",
    "system.diagnostics",
    "provider.status",
    "browser.validate-url",
    "browser.ports",
    "browser.port-info",
    "session.cost",
];

pub(crate) const EFFECTS: [&str; 63] = [
    "linear.sync",
    "linear.select-teams",
    "linear.set-active-workspace",
    "linear.bind",
    "linear.unbind",
    "linear.pin",
    "linear.unpin",
    "linear.reinject",
    "linear.set-state",
    "linear.mark-duplicate",
    "linear.set-assignee",
    "linear.set-cycle",
    "linear.mark-closed-out",
    "linear.unmark-closed-out",
    "linear.compose-prompt",
    "linear.add-workspace",
    "linear.remove-workspace",
    "linear.comment",
    "linear.close-out",
    "linear.vault-write",
    "linear.send-issue",
    "linear.spawn-worktree",
    "obsidian.config-set",
    "obsidian.create-project-note",
    "obsidian.quick-capture",
    "obsidian.pin",
    "obsidian.unpin",
    "obsidian.reinject-note",
    "scratchpad.create",
    "scratchpad.close",
    "scratchpad.restore",
    "scratchpad.set-geometry",
    "scratchpad.write",
    "summary.clear-api-key",
    "summary.set-project-disabled",
    "summary.set",
    "summary.set-api-key",
    "agent.rescan",
    "agent.override-set",
    "hooks.setup",
    "hooks.setup-codex",
    "updater.download",
    "app.restart",
    "browser.kill-port",
    "crosssession.threads",
    "crosssession.thread-messages",
    "crosssession.conversations",
    "crosssession.conversation-messages",
    "crosssession.mark-seen",
    "crosssession.unread-counts",
    "crosssession.live-sessions",
    "crosssession.send",
    "crosssession.clear",
    "session.worktree-status",
    "keymap.list",
    "keymap.set",
    "keymap.reset",
    "keymap.reset-all",
    "theme.custom-create",
    "theme.custom-update",
    "theme.custom-delete",
    "notification.history",
    "notification.clear",
];

pub(crate) const CROSSSESSION_READS: [&str; 6] = [
    "crosssession.threads",
    "crosssession.thread-messages",
    "crosssession.conversations",
    "crosssession.conversation-messages",
    "crosssession.unread-counts",
    "crosssession.live-sessions",
];

pub(crate) const EXTRA_READS: [&str; 3] = [
    "session.worktree-status",
    "keymap.list",
    "notification.history",
];

pub(crate) const FRONTEND_NAMES: [&str; 9] = [
    "keymap.list",
    "keymap.set",
    "keymap.reset",
    "keymap.reset-all",
    "theme.custom-create",
    "theme.custom-update",
    "theme.custom-delete",
    "notification.history",
    "notification.clear",
];

pub(crate) const ALWAYS: [&str; 15] = [
    "linear.add-workspace",
    "linear.remove-workspace",
    "linear.comment",
    "linear.close-out",
    "linear.vault-write",
    "obsidian.config-set",
    "summary.set-api-key",
    "hooks.setup",
    "hooks.setup-codex",
    "updater.download",
    "app.restart",
    "crosssession.clear",
    "browser.kill-port",
    "keymap.reset-all",
    "theme.custom-delete",
];

pub(crate) fn all_names() -> Vec<&'static str> {
    LINEAR_READS
        .iter()
        .chain(OTHER_READS.iter())
        .chain(EFFECTS.iter())
        .copied()
        .collect()
}

pub(crate) fn script_release(fake: &FakePorts, assets: &[&str]) {
    let listed: Vec<Value> = assets
        .iter()
        .map(|name| {
            json!({
                "name": name,
                "browser_download_url": format!(
                    "https://github.com/example-org/example-app/releases/download/v0.6.0/{name}"
                ),
                "size": 9,
            })
        })
        .collect();
    fake.http.script_json(
        "api.github.com",
        json!({
            "tag_name": "v0.6.0",
            "html_url": "https://github.com/example-org/example-app/releases/tag/v0.6.0",
            "body": "Release notes",
            "prerelease": false,
            "draft": false,
            "assets": listed,
        }),
    );
}

pub(crate) fn keys_with_uppercase(value: &Value, data_maps: &[&str], found: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                if key.chars().any(|c| c.is_ascii_uppercase()) {
                    found.push(key.clone());
                }
                if !data_maps.contains(&key.as_str()) {
                    keys_with_uppercase(inner, data_maps, found);
                }
            }
        }
        Value::Array(items) => items
            .iter()
            .for_each(|item| keys_with_uppercase(item, data_maps, found)),
        _ => {}
    }
}
