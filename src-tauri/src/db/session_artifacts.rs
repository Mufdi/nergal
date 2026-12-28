use super::Database;
use anyhow::Result;
use rusqlite::params;

/// One publish as it was parsed. `page_named` without a path means a dropped page.
#[derive(Debug)]
pub(crate) struct StoredPublish {
    pub artifact_id: String,
    pub published_at: String,
    pub title: Option<String>,
    pub version: Option<String>,
    pub url: Option<String>,
    pub page_named: bool,
    pub page_path: Option<String>,
    pub ordinal: u32,
}

#[derive(Debug)]
pub(crate) struct ConversationMemory {
    pub conversation_id: String,
    pub chain: Vec<String>,
    /// Empty when the conversation has to be read again.
    pub stamp: String,
}

#[derive(Default)]
pub(crate) struct SessionMemory {
    pub conversations: Vec<ConversationMemory>,
    pub publishes: Vec<StoredPublish>,
}

impl Database {
    pub(crate) fn remember_conversation(
        &self,
        session_id: &str,
        conversation_id: &str,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO session_conversations (session_id, conversation_id)
             VALUES (?1, ?2)",
            params![session_id, conversation_id],
        )?;
        Ok(())
    }

    pub(crate) fn remembers_conversation(
        &self,
        session_id: &str,
        conversation_id: &str,
    ) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM session_conversations
             WHERE session_id = ?1 AND conversation_id = ?2)",
            params![session_id, conversation_id],
            |row| row.get(0),
        )?)
    }

    pub(crate) fn session_memory(&self, session_id: &str) -> Result<SessionMemory> {
        let conversations = self
            .conn
            .prepare(
                "SELECT conversation_id, chain, scanned_stamp FROM session_conversations
                 WHERE session_id = ?1 ORDER BY rowid",
            )?
            .query_map([session_id], |row| {
                let chain: Option<String> = row.get(1)?;
                Ok(ConversationMemory {
                    conversation_id: row.get(0)?,
                    chain: chain
                        .and_then(|json| serde_json::from_str(&json).ok())
                        .unwrap_or_default(),
                    stamp: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let publishes = self
            .conn
            .prepare(
                "SELECT artifact_id, published_at, title, version, url, page_named, page_path,
                        ordinal
                 FROM session_publishes WHERE session_id = ?1 ORDER BY rowid",
            )?
            .query_map([session_id], |row| {
                Ok(StoredPublish {
                    artifact_id: row.get(0)?,
                    published_at: row.get(1)?,
                    title: row.get(2)?,
                    version: row.get(3)?,
                    url: row.get(4)?,
                    page_named: row.get(5)?,
                    page_path: row.get(6)?,
                    ordinal: row.get(7)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(SessionMemory {
            conversations,
            publishes,
        })
    }

    /// Only adds and updates: a rescan that finds less never removes a remembered publish.
    pub(crate) fn store_scan(
        &self,
        session_id: &str,
        publishes: &[StoredPublish],
        conversations: &[ConversationMemory],
    ) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        for p in publishes {
            tx.execute(
                "INSERT INTO session_publishes (session_id, artifact_id, published_at, title,
                        version, url, page_named, page_path, ordinal)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT (session_id, artifact_id, published_at, ordinal) DO UPDATE SET
                        title = excluded.title, version = excluded.version, url = excluded.url,
                        page_named = excluded.page_named, page_path = excluded.page_path",
                params![
                    session_id,
                    p.artifact_id,
                    p.published_at,
                    p.title,
                    p.version,
                    p.url,
                    p.page_named,
                    p.page_path,
                    p.ordinal
                ],
            )?;
        }
        for c in conversations {
            tx.execute(
                "INSERT INTO session_conversations (session_id, conversation_id, chain,
                        scanned_stamp)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (session_id, conversation_id) DO UPDATE SET
                        chain = excluded.chain, scanned_stamp = excluded.scanned_stamp",
                params![
                    session_id,
                    c.conversation_id,
                    serde_json::to_string(&c.chain)?,
                    c.stamp
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}
