CREATE TABLE IF NOT EXISTS agent_activity (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ts_ms INTEGER NOT NULL,
    transport TEXT NOT NULL,
    caller_kind TEXT NOT NULL,
    caller_session_id TEXT,
    caller_label TEXT NOT NULL,
    command TEXT NOT NULL,
    args_summary TEXT NOT NULL,
    destructive INTEGER NOT NULL,
    confirmation TEXT NOT NULL,
    outcome TEXT NOT NULL,
    error_reason TEXT,
    duration_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_agent_activity_ts ON agent_activity(ts_ms);
