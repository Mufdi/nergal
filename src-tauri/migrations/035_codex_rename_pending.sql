-- A Codex rename can be requested while its session is not running; the flag keeps it until a
-- delivery is confirmed, since the in-memory launch entry does not survive a restart.
ALTER TABLE sessions ADD COLUMN codex_rename_pending INTEGER NOT NULL DEFAULT 0;
