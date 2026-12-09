use super::*;

impl Database {
    // -- cross-session-messaging store (thin primitives; router/dedup/cap logic
    //    lives in `mcp::router` so it stays pure and unit-testable). --

    /// Insert a freshly created thread.
    pub fn insert_cross_session_thread(&self, t: &CrossSessionThread) -> Result<()> {
        let participants = serde_json::to_string(&t.participants)?;
        self.conn.execute(
            "INSERT INTO cross_session_threads
               (id, originator_session, participants, status, max_hops, msg_count, deadline_at, created_at, opened_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
            params![
                t.id,
                t.originator_session,
                participants,
                t.status,
                t.max_hops,
                t.msg_count,
                t.deadline_at,
                t.created_at,
            ],
        )?;
        Ok(())
    }

    fn row_to_cross_session_thread(row: &rusqlite::Row) -> rusqlite::Result<CrossSessionThread> {
        let participants_json: String = row.get(2)?;
        let participants: Vec<String> =
            serde_json::from_str(&participants_json).unwrap_or_default();
        Ok(CrossSessionThread {
            id: row.get(0)?,
            originator_session: row.get(1)?,
            participants,
            status: row.get(3)?,
            max_hops: row.get(4)?,
            msg_count: row.get(5)?,
            deadline_at: row.get(6)?,
            created_at: row.get(7)?,
            summary: row.get(8)?,
            summarized_at: row.get(9)?,
            opened_at: row.get(10)?,
        })
    }

    const CROSS_THREAD_COLS: &'static str = "id, originator_session, participants, status, max_hops, msg_count, deadline_at, created_at, summary, summarized_at, opened_at";

    pub fn get_cross_session_thread(&self, id: &str) -> Result<Option<CrossSessionThread>> {
        let sql = format!(
            "SELECT {} FROM cross_session_threads WHERE id = ?1",
            Self::CROSS_THREAD_COLS
        );
        let res = self
            .conn
            .query_row(&sql, [id], Self::row_to_cross_session_thread);
        match res {
            Ok(t) => Ok(Some(t)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn insert_cross_session_message(&self, m: &CrossSessionMessage) -> Result<()> {
        self.conn.execute(
            "INSERT INTO cross_session_messages
               (id, thread_id, from_session, to_session, body, depth, dedup_key, agent_consumed_at, human_seen_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                m.id,
                m.thread_id,
                m.from_session,
                m.to_session,
                m.body,
                m.depth,
                m.dedup_key,
                m.agent_consumed_at,
                m.human_seen_at,
                m.created_at,
            ],
        )?;
        Ok(())
    }

    /// Whether an identical (from, to, normalized-body) message already exists in
    /// the thread's current opening — the conservative exact-match dedup
    /// backstop. A reopened thread starts a fresh window so a repeated "ok"
    /// after a long gap is not swallowed.
    pub fn cross_session_dedup_exists(&self, thread_id: &str, dedup_key: &str) -> Result<bool> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM cross_session_messages
             WHERE thread_id = ?1 AND dedup_key = ?2
               AND created_at >= COALESCE(
                 (SELECT COALESCE(opened_at, created_at) FROM cross_session_threads WHERE id = ?1), 0)",
            params![thread_id, dedup_key],
            |r| r.get(0),
        )?;
        Ok(n > 0)
    }

    /// Thread id of an undelivered message with the same sender, target and
    /// dedup key, so a retried relay reuses it instead of queuing a duplicate.
    pub fn cross_session_undelivered_thread_for(
        &self,
        from: &str,
        to: &str,
        dedup_key: &str,
    ) -> Result<Option<String>> {
        let res = self.conn.query_row(
            "SELECT thread_id FROM cross_session_messages
             WHERE from_session = ?1 AND to_session = ?2 AND dedup_key = ?3 AND agent_consumed_at IS NULL
             ORDER BY created_at ASC LIMIT 1",
            params![from, to, dedup_key],
            |r| r.get(0),
        );
        match res {
            Ok(id) => Ok(Some(id)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn row_to_cross_session_message(row: &rusqlite::Row) -> rusqlite::Result<CrossSessionMessage> {
        Ok(CrossSessionMessage {
            id: row.get(0)?,
            thread_id: row.get(1)?,
            from_session: row.get(2)?,
            to_session: row.get(3)?,
            body: row.get(4)?,
            depth: row.get(5)?,
            dedup_key: row.get(6)?,
            agent_consumed_at: row.get(7)?,
            human_seen_at: row.get(8)?,
            created_at: row.get(9)?,
        })
    }

    const CROSS_MSG_COLS: &'static str = "id, thread_id, from_session, to_session, body, depth, dedup_key, agent_consumed_at, human_seen_at, created_at";

    /// Mark messages agent-consumed (delivery satisfied) at `now`. Take-on-read:
    /// called by `read_messages` and the wake. Never touches `human_seen_at`.
    /// A relay thread starts with a long fallback deadline because its target
    /// may take hours to run a first turn; consuming its message gives it the
    /// normal `deadline_secs` window from that moment.
    pub fn mark_cross_session_agent_consumed(
        &self,
        ids: &[String],
        now: u64,
        deadline_secs: u64,
    ) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        let window_end = now.saturating_add(deadline_secs);
        for id in ids {
            let changed = tx.execute(
                "UPDATE cross_session_messages SET agent_consumed_at = ?1
                 WHERE id = ?2 AND agent_consumed_at IS NULL",
                params![now, id],
            )?;
            if changed > 0 {
                tx.execute(
                    "UPDATE cross_session_threads SET deadline_at = ?1
                     WHERE id = (SELECT thread_id FROM cross_session_messages WHERE id = ?2)
                       AND deadline_at IS NOT NULL AND deadline_at > ?1",
                    params![window_end, id],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_cross_session_thread(&self, id: &str) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM cross_session_messages WHERE thread_id = ?1",
            [id],
        )?;
        tx.execute("DELETE FROM cross_session_threads WHERE id = ?1", [id])?;
        tx.commit()?;
        Ok(())
    }

    /// Takes the caller's transaction so a failed session/workspace delete rolls
    /// the thread deletion back too.
    pub(crate) fn delete_threads_of_sessions(
        &self,
        tx: &rusqlite::Transaction<'_>,
        session_ids: &[String],
    ) -> Result<Vec<String>> {
        if session_ids.is_empty() {
            return Ok(Vec::new());
        }
        let doomed: Vec<String> = self
            .cross_session_all_threads()?
            .into_iter()
            .filter(|t| t.participants.iter().any(|p| session_ids.contains(p)))
            .map(|t| t.id)
            .collect();
        Self::delete_threads_by_id(tx, &doomed)?;
        Ok(doomed)
    }

    /// Resolves the threads at delete time (inside the transaction), so one created after the
    /// UI rendered is deleted too.
    pub(crate) fn delete_threads_of_conversations(
        &self,
        keys: &std::collections::HashSet<String>,
    ) -> Result<Vec<String>> {
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let doomed: Vec<String> = self
            .cross_session_all_threads()?
            .into_iter()
            .filter(|t| keys.contains(&crate::mcp::messaging::conversation_key(&t.participants)))
            .map(|t| t.id)
            .collect();
        Self::delete_threads_by_id(&tx, &doomed)?;
        tx.commit()?;
        Ok(doomed)
    }

    pub(crate) fn cross_session_pending_thread_ids(
        &self,
    ) -> Result<std::collections::HashSet<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT thread_id FROM cross_session_messages WHERE agent_consumed_at IS NULL",
        )?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn delete_threads_by_id(
        tx: &rusqlite::Transaction<'_>,
        thread_ids: &[String],
    ) -> Result<()> {
        for id in thread_ids {
            tx.execute(
                "DELETE FROM cross_session_messages WHERE thread_id = ?1",
                [id],
            )?;
            tx.execute("DELETE FROM cross_session_threads WHERE id = ?1", [id])?;
        }
        Ok(())
    }

    /// Removes threads left behind by session deletions that predate thread
    /// cleanup. An unparsable `participants` column maps to an empty list, so
    /// the empty check also covers corrupt rows. IMMEDIATE takes the write lock
    /// up front: a deferred transaction can fail on the read-to-write upgrade
    /// when another writer commits in between.
    pub fn sweep_orphan_cross_session_threads(&self) -> Result<Vec<String>> {
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let live: std::collections::HashSet<String> = {
            let mut stmt = tx.prepare("SELECT id FROM sessions")?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let orphans: Vec<String> = self
            .cross_session_all_threads()?
            .into_iter()
            .filter(|t| {
                t.participants.is_empty() || t.participants.iter().any(|p| !live.contains(p))
            })
            .map(|t| t.id)
            .collect();
        Self::delete_threads_by_id(&tx, &orphans)?;
        tx.commit()?;
        Ok(orphans)
    }

    /// Mark every message in a thread human-seen (UI opened the thread) at `now`.
    /// Never touches `agent_consumed_at`, so the agent's delivery is never
    /// cancelled by a user glancing at the panel.
    pub fn mark_cross_session_human_seen(&self, thread_id: &str, now: u64) -> Result<()> {
        self.conn.execute(
            "UPDATE cross_session_messages SET human_seen_at = ?1
             WHERE thread_id = ?2 AND human_seen_at IS NULL",
            params![now, thread_id],
        )?;
        Ok(())
    }

    /// Threads a session participates in, newest-first. Filtered in Rust (the set
    /// is small and the participant list is JSON) to avoid a JSON1 dependency.
    pub fn cross_session_threads_for(&self, session: &str) -> Result<Vec<CrossSessionThread>> {
        let sql = format!(
            "SELECT {} FROM cross_session_threads ORDER BY created_at DESC",
            Self::CROSS_THREAD_COLS
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], Self::row_to_cross_session_thread)?;
        let mut out = Vec::new();
        for r in rows {
            let t = r?;
            if t.participants.iter().any(|p| p == session) {
                out.push(t);
            }
        }
        Ok(out)
    }

    /// All threads (any participant), newest-first — the UI history panel roster.
    pub fn cross_session_all_threads(&self) -> Result<Vec<CrossSessionThread>> {
        let sql = format!(
            "SELECT {} FROM cross_session_threads ORDER BY created_at DESC",
            Self::CROSS_THREAD_COLS
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], Self::row_to_cross_session_thread)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Every message in a thread, oldest-first (conversation order).
    pub fn cross_session_messages_for_thread(
        &self,
        thread_id: &str,
    ) -> Result<Vec<CrossSessionMessage>> {
        let sql = format!(
            "SELECT {} FROM cross_session_messages WHERE thread_id = ?1 ORDER BY created_at ASC",
            Self::CROSS_MSG_COLS
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([thread_id], Self::row_to_cross_session_message)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// The newest message of every thread that has one, in a single query. A
    /// tie on `created_at` resolves to the later rowid so the pick is stable.
    pub fn cross_session_last_messages(
        &self,
    ) -> Result<std::collections::HashMap<String, CrossSessionMessage>> {
        let sql = format!(
            "SELECT {cols} FROM cross_session_messages m
             WHERE m.rowid = (
               SELECT m2.rowid FROM cross_session_messages m2
               WHERE m2.thread_id = m.thread_id
               ORDER BY m2.created_at DESC, m2.rowid DESC LIMIT 1)",
            cols = Self::CROSS_MSG_COLS
                .split(", ")
                .map(|c| format!("m.{c}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], Self::row_to_cross_session_message)?;
        let mut out = std::collections::HashMap::new();
        for r in rows {
            let m = r?;
            out.insert(m.thread_id.clone(), m);
        }
        Ok(out)
    }

    pub fn cross_session_unseen_messages(&self) -> Result<Vec<CrossSessionMessage>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, thread_id, to_session, created_at FROM cross_session_messages
             WHERE human_seen_at IS NULL",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(CrossSessionMessage {
                id: row.get(0)?,
                thread_id: row.get(1)?,
                from_session: String::new(),
                to_session: row.get(2)?,
                body: String::new(),
                depth: 0,
                dedup_key: String::new(),
                agent_consumed_at: None,
                human_seen_at: None,
                created_at: row.get(3)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Marks the threads human-seen in one transaction and returns only those
    /// with rows that actually changed, so a repeat call is a no-op the caller
    /// can tell apart (it must not emit and re-trigger a refresh).
    pub fn mark_cross_session_threads_seen(
        &self,
        thread_ids: &[String],
        now: u64,
    ) -> Result<Vec<String>> {
        let tx = self.conn.unchecked_transaction()?;
        let mut changed = Vec::new();
        for id in thread_ids {
            let n = tx.execute(
                "UPDATE cross_session_messages SET human_seen_at = ?1
                 WHERE thread_id = ?2 AND human_seen_at IS NULL",
                params![now, id],
            )?;
            if n > 0 {
                changed.push(id.clone());
            }
        }
        tx.commit()?;
        Ok(changed)
    }

    /// Messages awaiting agent delivery for a session (`agent_consumed_at IS
    /// NULL`), oldest-first. Drives both `read_messages` and the idle-drain.
    pub fn cross_session_undelivered_for(&self, session: &str) -> Result<Vec<CrossSessionMessage>> {
        let sql = format!(
            "SELECT {} FROM cross_session_messages
             WHERE to_session = ?1 AND agent_consumed_at IS NULL ORDER BY created_at ASC",
            Self::CROSS_MSG_COLS
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([session], Self::row_to_cross_session_message)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Per-session count of messages the HUMAN has not yet seen
    /// (`human_seen_at IS NULL`), keyed by `to_session` — drives the SessionRow
    /// unread badge. Independent of `agent_consumed_at` (agent delivery).
    pub fn cross_session_human_unread_counts(
        &self,
    ) -> Result<std::collections::HashMap<String, u32>> {
        let mut stmt = self.conn.prepare(
            "SELECT to_session, COUNT(*) FROM cross_session_messages
             WHERE human_seen_at IS NULL GROUP BY to_session",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, u32>(1)?))
        })?;
        let mut map = std::collections::HashMap::new();
        for r in rows {
            let (id, n) = r?;
            map.insert(id, n);
        }
        Ok(map)
    }

    /// Active threads whose wall-clock deadline has passed — the sweeper's input.
    pub fn cross_session_threads_past_deadline(&self, now: u64) -> Result<Vec<CrossSessionThread>> {
        let sql = format!(
            "SELECT {} FROM cross_session_threads
             WHERE status = 'active' AND deadline_at IS NOT NULL AND deadline_at <= ?1",
            Self::CROSS_THREAD_COLS
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([now], Self::row_to_cross_session_thread)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }
}

pub struct CrossSessionSendInput<'a> {
    pub sender: &'a str,
    pub to: &'a str,
    pub thread_id: Option<&'a str>,
    pub new_thread_id: &'a str,
    pub message_id: &'a str,
    pub body: &'a str,
    pub dedup_key: &'a str,
    pub now: u64,
    pub deadline_secs: u64,
    pub max_hops: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrossSessionSendOutcome {
    Recorded { message_id: String, depth: u32 },
    ThreadNotFound,
    NotAParticipant,
    HopLimitReached,
    DuplicateSuppressed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossSessionSend {
    pub thread_id: String,
    pub outcome: CrossSessionSendOutcome,
    pub closed_upto: Option<u64>,
    pub reopened: bool,
}

impl Database {
    pub fn latest_pair_thread(&self, a: &str, b: &str) -> Result<Option<CrossSessionThread>> {
        let sql = format!(
            "SELECT {} FROM cross_session_threads
             WHERE json_array_length(participants) = 2
               AND EXISTS (SELECT 1 FROM json_each(participants) WHERE value = ?1)
               AND EXISTS (SELECT 1 FROM json_each(participants) WHERE value = ?2)
             ORDER BY created_at DESC, rowid DESC LIMIT 1",
            Self::CROSS_THREAD_COLS
        );
        match self
            .conn
            .query_row(&sql, params![a, b], Self::row_to_cross_session_thread)
        {
            Ok(t) => Ok(Some(t)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn reopen_cross_session_thread(&self, id: &str, now: u64, deadline_at: u64) -> Result<()> {
        self.conn.execute(
            "UPDATE cross_session_threads SET status = 'active', opened_at = ?1, deadline_at = ?2 WHERE id = ?3",
            params![now, deadline_at, id],
        )?;
        Ok(())
    }

    /// Closes the thread only if it is still active and past its deadline, in
    /// one statement, so a send that extended the deadline concurrently wins.
    /// Returns the newest message time (the summary's upper bound) when this
    /// call is the one that closed it.
    pub fn close_cross_session_thread_if_expired(&self, id: &str, now: u64) -> Result<Option<u64>> {
        let changed = self.conn.execute(
            "UPDATE cross_session_threads SET status = 'closed'
             WHERE id = ?1 AND status = 'active' AND deadline_at IS NOT NULL AND deadline_at <= ?2",
            params![id, now],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        let upto: u64 = self.conn.query_row(
            "SELECT COALESCE(
               (SELECT MAX(created_at) FROM cross_session_messages WHERE thread_id = ?1),
               (SELECT created_at FROM cross_session_threads WHERE id = ?1))",
            [id],
            |r| r.get(0),
        )?;
        Ok(Some(upto))
    }

    pub fn requeue_cross_session_messages(&self, ids: &[String]) -> Result<usize> {
        let tx = self.conn.unchecked_transaction()?;
        let mut n = 0;
        for id in ids {
            n += tx.execute(
                "UPDATE cross_session_messages SET agent_consumed_at = NULL
                 WHERE id = ?1 AND agent_consumed_at IS NOT NULL",
                [id],
            )?;
        }
        tx.commit()?;
        Ok(n)
    }

    /// Messages with `after < created_at <= upto`, oldest-first.
    pub fn cross_session_messages_between(
        &self,
        thread_id: &str,
        after: Option<u64>,
        upto: u64,
    ) -> Result<Vec<CrossSessionMessage>> {
        let sql = format!(
            "SELECT {} FROM cross_session_messages
             WHERE thread_id = ?1 AND created_at > ?2 AND created_at <= ?3
             ORDER BY created_at ASC, rowid ASC",
            Self::CROSS_MSG_COLS
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let after = after.map_or(-1, |a| a as i64);
        let rows = stmt.query_map(
            params![thread_id, after, upto],
            Self::row_to_cross_session_message,
        )?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn set_cross_session_thread_summary(
        &self,
        id: &str,
        summary: &str,
        summarized_at: u64,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE cross_session_threads SET summary = ?1, summarized_at = ?2 WHERE id = ?3",
            params![summary, summarized_at, id],
        )?;
        Ok(())
    }

    /// Resolves or creates the thread, applies expiry close / reopen, the
    /// participant, hop and dedup gates, and records the message, all in one
    /// transaction. A gate refusal keeps only the expiry close (reported in
    /// `closed_upto` so the caller can summarize); it never reopens.
    pub fn record_cross_session_send(
        &self,
        input: &CrossSessionSendInput,
    ) -> Result<CrossSessionSend> {
        self.record_cross_session_send_checked(input, true)
    }

    /// A relay passes `dedup: false`: its body may already be consumed in the pair thread, and
    /// the revived session still has to receive it. Retries stay idempotent through
    /// [`Self::cross_session_undelivered_thread_for`].
    pub fn record_cross_session_send_checked(
        &self,
        input: &CrossSessionSendInput,
        dedup: bool,
    ) -> Result<CrossSessionSend> {
        let tx = self.conn.unchecked_transaction()?;
        let now = input.now;

        let existing = match input.thread_id {
            Some(id) => match self.get_cross_session_thread(id)? {
                Some(t) => Some(t),
                None => {
                    return Ok(CrossSessionSend {
                        thread_id: id.to_string(),
                        outcome: CrossSessionSendOutcome::ThreadNotFound,
                        closed_upto: None,
                        reopened: false,
                    });
                }
            },
            None => self.latest_pair_thread(input.sender, input.to)?,
        };

        let refuse = |thread_id: String, outcome, closed_upto| CrossSessionSend {
            thread_id,
            outcome,
            closed_upto,
            reopened: false,
        };

        let mut thread = match existing {
            Some(t) => t,
            None => {
                let t = CrossSessionThread {
                    id: input.new_thread_id.to_string(),
                    originator_session: input.sender.to_string(),
                    participants: vec![input.sender.to_string()],
                    status: "active".to_string(),
                    max_hops: input.max_hops,
                    msg_count: 0,
                    deadline_at: Some(now.saturating_add(input.deadline_secs)),
                    created_at: now,
                    summary: None,
                    summarized_at: None,
                    opened_at: Some(now),
                };
                self.insert_cross_session_thread(&t)?;
                t
            }
        };

        if !thread.participants.iter().any(|p| p == input.sender) {
            return Ok(refuse(
                thread.id,
                CrossSessionSendOutcome::NotAParticipant,
                None,
            ));
        }

        let closed_upto = self.close_cross_session_thread_if_expired(&thread.id, now)?;
        if closed_upto.is_some() {
            thread.status = "closed".to_string();
        }
        let reopen = thread.status != "active";

        let target_is_new = !thread.participants.iter().any(|p| p == input.to);
        let messages = self.cross_session_messages_for_thread(&thread.id)?;
        let level_input: Vec<(String, u32)> = messages
            .iter()
            .map(|m| (m.to_session.clone(), m.depth))
            .collect();
        let level = crate::mcp::router::sender_level(
            &thread.originator_session,
            input.sender,
            &level_input,
        );
        let depth = crate::mcp::router::reach_depth(level, target_is_new);
        if crate::mcp::router::exceeds_hop_cap(depth, target_is_new, thread.max_hops) {
            tx.commit()?;
            return Ok(refuse(
                thread.id,
                CrossSessionSendOutcome::HopLimitReached,
                closed_upto,
            ));
        }

        if dedup && !reopen && self.cross_session_dedup_exists(&thread.id, input.dedup_key)? {
            tx.commit()?;
            return Ok(refuse(
                thread.id,
                CrossSessionSendOutcome::DuplicateSuppressed,
                closed_upto,
            ));
        }

        if reopen {
            self.reopen_cross_session_thread(
                &thread.id,
                now,
                now.saturating_add(input.deadline_secs),
            )?;
        }

        self.insert_cross_session_message(&CrossSessionMessage {
            id: input.message_id.to_string(),
            thread_id: thread.id.clone(),
            from_session: input.sender.to_string(),
            to_session: input.to.to_string(),
            body: input.body.to_string(),
            depth,
            dedup_key: input.dedup_key.to_string(),
            agent_consumed_at: None,
            human_seen_at: None,
            created_at: now,
        })?;

        if target_is_new {
            thread.participants.push(input.to.to_string());
        }
        self.conn.execute(
            "UPDATE cross_session_threads
             SET participants = ?1, status = 'active', msg_count = msg_count + 1,
                 deadline_at = MAX(COALESCE(deadline_at, 0), ?2)
             WHERE id = ?3",
            params![
                serde_json::to_string(&thread.participants)?,
                now.saturating_add(input.deadline_secs),
                thread.id
            ],
        )?;
        tx.commit()?;

        Ok(CrossSessionSend {
            thread_id: thread.id,
            outcome: CrossSessionSendOutcome::Recorded {
                message_id: input.message_id.to_string(),
                depth,
            },
            closed_upto,
            reopened: reopen,
        })
    }
}

#[cfg(test)]
#[path = "cross_session_relay_deadline_tests.rs"]
mod relay_deadline_tests;

#[cfg(test)]
#[path = "cross_session_requeue_tests.rs"]
mod requeue_tests;

#[cfg(test)]
#[path = "cross_session_turn_clear_tests.rs"]
mod turn_clear_tests;

#[cfg(test)]
#[path = "cross_session_wake_reserve_tests.rs"]
mod wake_reserve_tests;

#[cfg(test)]
#[path = "cross_session_thread_lifecycle_tests.rs"]
mod thread_lifecycle_tests;

#[cfg(test)]
#[path = "cross_session_delete_tests.rs"]
mod delete_tests;

#[cfg(test)]
#[path = "cross_session_delete_review_tests.rs"]
mod delete_review_tests;
