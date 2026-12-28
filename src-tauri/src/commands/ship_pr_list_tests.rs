use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};

use super::list_prs_blocking;
use crate::db::{Database, SharedDb};
use crate::worktree::GhBin;

const ROW: &str = r#""title":"t","state":"OPEN","url":"u","baseRefName":"main","headRefName":"x""#;

#[test]
fn the_pr_list_carries_the_head_commit() {
    let dir = tempfile::tempdir().unwrap();
    let gh = dir.path().join("gh");
    // Like the real `gh`, the head commit comes only when it is asked for.
    let script = format!(
        r#"#!/bin/sh
case "$*" in
  *headRefOid*) echo '[{{"number":2,{ROW},"updatedAt":"2","headRefOid":"abc123"}},{{"number":1,{ROW},"updatedAt":"1"}}]' ;;
  *) echo '[{{"number":2,{ROW},"updatedAt":"2"}},{{"number":1,{ROW},"updatedAt":"1"}}]' ;;
esac
"#
    );
    std::fs::write(&gh, script).unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    db.lock()
        .unwrap()
        .create_workspace("W1", "W1", &dir.path().to_string_lossy())
        .unwrap();

    let prs = list_prs_blocking(&db, "W1".into(), &GhBin::new(gh)).unwrap();

    let rows = serde_json::to_value(prs).unwrap();
    let heads: Vec<_> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|row| (row["number"].as_u64(), row["head_ref_oid"].as_str()))
        .collect();
    assert_eq!(heads, [(Some(2), Some("abc123")), (Some(1), Some(""))]);
}
