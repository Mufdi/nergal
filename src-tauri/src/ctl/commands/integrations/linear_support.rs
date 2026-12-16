use std::path::{Path, PathBuf};

use serde_json::json;

use super::support::Ig;
use crate::linear::{auth, mirror, model};

pub(crate) const KEY: &str = "lin_api_example";
pub(crate) const ORG: &str = "org-1";

pub(crate) fn linear_world(control: crate::config::AgentControlConfig) -> Ig {
    let ig = Ig::new(control);
    ig.seed_team_with_states("t1", &[("s1", "Done"), ("s2", "In Progress")]);
    ig.seed_issue("t1", "i1", "FRI-1");
    ig.seed_issue("t1", "i2", "FRI-2");
    ig.gf.workspace("W1");
    ig.gf.session("S1", "W1");
    ig
}

pub(crate) fn seed_active_workspace(ig: &Ig, org_id: &str) {
    ig.gf
        .env
        .ctx
        .with_db(|db| {
            mirror::upsert_workspace(db.conn(), org_id, "Example", Some("example"), 1)?;
            mirror::set_active_org(db.conn(), Some(org_id))
        })
        .unwrap();
    ig.fake
        .secrets
        .store
        .lock()
        .unwrap()
        .insert(auth::account_for(org_id), KEY.to_string());
}

pub(crate) fn workspace_ids(ig: &Ig) -> Vec<String> {
    ig.gf
        .env
        .ctx
        .with_db(|db| mirror::list_workspaces(db.conn()))
        .unwrap()
        .into_iter()
        .map(|row| row.org_id)
        .collect()
}

pub(crate) fn active_org(ig: &Ig) -> Option<String> {
    ig.gf
        .env
        .ctx
        .with_db(|db| mirror::get_active_org(db.conn()))
        .unwrap()
}

pub(crate) fn seed_viewer(ig: &Ig, viewer_id: &str) {
    ig.gf
        .env
        .ctx
        .with_db(|db| mirror::set_viewer_id(db.conn(), viewer_id))
        .unwrap();
}

pub(crate) fn seed_cycle(ig: &Ig, team_id: &str, cycle_id: &str) {
    ig.gf
        .env
        .ctx
        .with_db(|db| {
            let cycle: model::Cycle =
                serde_json::from_value(json!({"id": cycle_id, "number": 7, "name": "Cycle 7"}))?;
            mirror::upsert_cycle(db.conn(), &cycle, team_id)
        })
        .unwrap();
}

pub(crate) fn seed_issue_with_description(
    ig: &Ig,
    team_id: &str,
    id: &str,
    identifier: &str,
    description: &str,
) {
    ig.gf
        .env
        .ctx
        .with_db(|db| {
            let issue: model::Issue = serde_json::from_value(json!({
                "id": id,
                "identifier": identifier,
                "title": "Composed issue",
                "description": description,
                "priority": 2,
                "team": {"id": team_id},
                "updatedAt": "2026-12-15T00:00:00Z",
            }))?;
            mirror::upsert_issue(db.conn(), &issue, false)
        })
        .unwrap();
}

pub(crate) fn pin_issue(ig: &Ig, session_id: &str, issue_id: &str) {
    ig.gf
        .env
        .ctx
        .with_db(|db| db.add_pinned_linear_issue(session_id, issue_id))
        .unwrap();
}

pub(crate) fn pins_of(ig: &Ig, session_id: &str) -> Vec<String> {
    ig.gf
        .env
        .ctx
        .with_db(|db| db.get_pinned_linear_issues(session_id))
        .unwrap()
}

pub(crate) fn closed_out(ig: &Ig) -> Vec<String> {
    ig.gf
        .env
        .ctx
        .with_db(|db| mirror::read_closed_out(db.conn()))
        .unwrap()
}

pub(crate) fn note_text(id: &str, status: &str, status_type: &str, body: &str) -> String {
    format!(
        "---\ntype: \"linear-issue\"\nid: \"{id}\"\naliases:\n  - \"Exported issue\"\nproject: \"Nergal\"\nlinear_status: \"{status}\"\nlinear_status_type: \"{status_type}\"\nlinear_priority: \"Low\"\nmilestone: \"4\"\nestimate: 5\nlabels:\n  - \"Feature\"\nassignee: \"ana\"\npromoted_to:\n---\n{body}"
    )
}

pub(crate) fn put_vault_note(vault: &Path, project_dir: &str, id: &str, text: &str) -> PathBuf {
    let dir = vault.join("Projects").join(project_dir).join("Linear");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{id}.md"));
    std::fs::write(&path, text).unwrap();
    path
}
