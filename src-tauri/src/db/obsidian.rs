use super::*;

impl Database {
    // ── Obsidian Config (obsidian-bridge change, migration 008) ──

    pub fn get_obsidian_config(
        &self,
        workspace_id: &str,
    ) -> Result<Option<crate::obsidian::config::ObsidianConfig>> {
        let result = self.conn.query_row(
            "SELECT vault_root, vault_name, quick_capture_path, templates_path, \
                    render_wikilinks, search_subdir, default_pinned_note_paths \
             FROM obsidian_config WHERE workspace_id = ?1",
            [workspace_id],
            |r| {
                Ok(crate::obsidian::config::ObsidianConfig {
                    vault_root: r.get::<_, Option<String>>(0)?,
                    vault_name: r.get::<_, Option<String>>(1)?,
                    quick_capture_path: r.get::<_, Option<String>>(2)?,
                    templates_path: r.get::<_, Option<String>>(3)?,
                    render_wikilinks: r.get::<_, i64>(4)? != 0,
                    search_subdir: r.get::<_, Option<String>>(5)?,
                    default_pinned_note_paths: r
                        .get::<_, Option<String>>(6)?
                        .and_then(|s| serde_json::from_str(&s).ok())
                        .unwrap_or_default(),
                })
            },
        );
        match result {
            Ok(c) => Ok(Some(c)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn upsert_obsidian_config(
        &self,
        workspace_id: &str,
        cfg: &crate::obsidian::config::ObsidianConfig,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO obsidian_config (workspace_id, vault_root, vault_name, \
                quick_capture_path, templates_path, render_wikilinks, search_subdir, \
                default_pinned_note_paths, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
             ON CONFLICT(workspace_id) DO UPDATE SET \
                vault_root=?2, vault_name=?3, quick_capture_path=?4, templates_path=?5, \
                render_wikilinks=?6, search_subdir=?7, default_pinned_note_paths=?8, \
                updated_at=?9",
            params![
                workspace_id,
                cfg.vault_root,
                cfg.vault_name,
                cfg.quick_capture_path,
                cfg.templates_path,
                cfg.render_wikilinks as i64,
                cfg.search_subdir,
                serde_json::to_string(&cfg.default_pinned_note_paths)
                    .unwrap_or_else(|_| "[]".to_string()),
                now_secs(),
            ],
        )?;
        Ok(())
    }

    /// workspace_id → default pinned note paths, for every workspace that has
    /// any configured. Feeds the sidebar's per-workspace pin badge in one query.
    pub fn all_workspace_default_pins(
        &self,
    ) -> Result<std::collections::HashMap<String, Vec<String>>> {
        let mut stmt = self.conn.prepare(
            "SELECT workspace_id, default_pinned_note_paths FROM obsidian_config \
             WHERE default_pinned_note_paths IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })?;
        let mut out = std::collections::HashMap::new();
        for row in rows {
            let (ws, json) = row?;
            let paths: Vec<String> = json
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
            if !paths.is_empty() {
                out.insert(ws, paths);
            }
        }
        Ok(out)
    }

    pub fn delete_obsidian_config(&self, workspace_id: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM obsidian_config WHERE workspace_id = ?1",
            [workspace_id],
        )?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "obsidian_columns_tests.rs"]
mod columns_tests;
