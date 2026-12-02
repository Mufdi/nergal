-- Single-row table (id pinned to 1) holding the pane/tab layout as one JSON
-- document: it is always read and written whole, and a normalized shape would
-- not cover the sessions that vanish while the app is closed.
CREATE TABLE IF NOT EXISTS session_layout (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    layout     TEXT    NOT NULL,
    updated_at INTEGER NOT NULL
);
