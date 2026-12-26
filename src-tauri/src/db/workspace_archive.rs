use super::*;

impl Database {
    pub fn set_workspace_archived(&self, id: &str, archived: bool) -> Result<()> {
        let rows = self.conn.execute(
            "UPDATE workspaces SET archived_at = ?1 WHERE id = ?2",
            params![archived.then(now_secs), id],
        )?;
        anyhow::ensure!(rows == 1, "workspace not found");
        Ok(())
    }

    /// Restores and reads in one transaction: a failed read must not leave the workspace in
    /// neither list. It goes last, where the window puts it.
    pub fn restore_workspace(&self, id: &str) -> Result<Workspace> {
        let tx = self.conn.unchecked_transaction()?;
        self.set_workspace_archived(id, false)?;
        self.conn.execute(
            "UPDATE workspaces SET sort_order = (SELECT MAX(sort_order) + 1 FROM workspaces)
             WHERE id = ?1",
            [id],
        )?;
        let workspace = self
            .get_workspaces()?
            .into_iter()
            .find(|w| w.id == id)
            .ok_or_else(|| anyhow::anyhow!("workspace not found"))?;
        tx.commit()?;
        Ok(workspace)
    }

    pub fn get_archived_workspaces(&self) -> Result<Vec<Workspace>> {
        self.read_workspaces("WHERE archived_at IS NOT NULL")
    }

    pub fn get_all_workspaces(&self) -> Result<Vec<Workspace>> {
        self.read_workspaces("")
    }

    pub fn workspace_archived(&self, id: &str) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM workspaces WHERE id = ?1 AND archived_at IS NOT NULL)",
            [id],
            |r| r.get(0),
        )?)
    }

    pub fn session_archived(&self, id: &str) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sessions s JOIN workspaces w ON w.id = s.workspace_id
             WHERE s.id = ?1 AND w.archived_at IS NOT NULL)",
            [id],
            |r| r.get(0),
        )?)
    }
}

#[cfg(test)]
#[path = "workspace_archive_tests.rs"]
mod tests;
