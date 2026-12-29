use std::collections::HashMap;

use super::Database;
use anyhow::Result;
use rusqlite::params;

impl Database {
    /// Save the digest of a viewed file, or remove its mark when there is none.
    pub(crate) fn set_viewed_file(
        &self,
        session_id: &str,
        path: &str,
        digest: Option<&str>,
    ) -> Result<()> {
        match digest {
            Some(digest) => self.conn.execute(
                "INSERT INTO viewed_files (session_id, path, digest) VALUES (?1, ?2, ?3)
                 ON CONFLICT (session_id, path) DO UPDATE SET digest = excluded.digest",
                params![session_id, path, digest],
            )?,
            None => self.conn.execute(
                "DELETE FROM viewed_files WHERE session_id = ?1 AND path = ?2",
                params![session_id, path],
            )?,
        };
        Ok(())
    }

    /// The marks of a session: path to digest.
    pub(crate) fn viewed_files(&self, session_id: &str) -> Result<HashMap<String, String>> {
        Ok(self
            .conn
            .prepare("SELECT path, digest FROM viewed_files WHERE session_id = ?1")?
            .query_map([session_id], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Save the digest of a viewed pull request file, or remove its mark when
    /// there is none.
    pub(crate) fn set_viewed_pr_file(
        &self,
        workspace_id: &str,
        pr_number: u32,
        path: &str,
        digest: Option<&str>,
    ) -> Result<()> {
        match digest {
            Some(digest) => self.conn.execute(
                "INSERT INTO viewed_pr_files (workspace_id, pr_number, path, digest)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (workspace_id, pr_number, path)
                 DO UPDATE SET digest = excluded.digest",
                params![workspace_id, pr_number, path, digest],
            )?,
            None => self.conn.execute(
                "DELETE FROM viewed_pr_files
                 WHERE workspace_id = ?1 AND pr_number = ?2 AND path = ?3",
                params![workspace_id, pr_number, path],
            )?,
        };
        Ok(())
    }

    /// The marks of a pull request: path to digest.
    pub(crate) fn viewed_pr_files(
        &self,
        workspace_id: &str,
        pr_number: u32,
    ) -> Result<HashMap<String, String>> {
        Ok(self
            .conn
            .prepare(
                "SELECT path, digest FROM viewed_pr_files
                 WHERE workspace_id = ?1 AND pr_number = ?2",
            )?
            .query_map(params![workspace_id, pr_number], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?
            .collect::<rusqlite::Result<_>>()?)
    }
}
