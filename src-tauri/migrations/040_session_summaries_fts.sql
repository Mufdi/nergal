-- The index keeps its own copy of the text: session_summaries has a text primary
-- key, so VACUUM may renumber its rowid and an external-content table would then
-- point at other sessions.
DROP TRIGGER IF EXISTS session_summaries_fts_insert;
DROP TRIGGER IF EXISTS session_summaries_fts_update;
DROP TRIGGER IF EXISTS session_summaries_fts_delete;
DROP TABLE IF EXISTS session_summaries_fts;

CREATE VIRTUAL TABLE session_summaries_fts USING fts5(
    session_id UNINDEXED,
    summary,
    tokenize = 'unicode61 remove_diacritics 2'
);

INSERT INTO session_summaries_fts (session_id, summary)
    SELECT session_id, summary FROM session_summaries;

-- Triggers, not Rust: summaries are also deleted by foreign-key cascades.
CREATE TRIGGER session_summaries_fts_insert AFTER INSERT ON session_summaries BEGIN
    INSERT INTO session_summaries_fts (session_id, summary)
        VALUES (new.session_id, new.summary);
END;

CREATE TRIGGER session_summaries_fts_update AFTER UPDATE OF summary ON session_summaries BEGIN
    DELETE FROM session_summaries_fts WHERE session_id = old.session_id;
    INSERT INTO session_summaries_fts (session_id, summary)
        VALUES (new.session_id, new.summary);
END;

CREATE TRIGGER session_summaries_fts_delete AFTER DELETE ON session_summaries BEGIN
    DELETE FROM session_summaries_fts WHERE session_id = old.session_id;
END;
