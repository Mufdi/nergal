CREATE TABLE session_conversations (
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    conversation_id TEXT NOT NULL,
    chain TEXT,
    scanned_stamp TEXT,
    PRIMARY KEY (session_id, conversation_id)
);

CREATE TABLE session_publishes (
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    artifact_id TEXT NOT NULL,
    published_at TEXT NOT NULL,
    title TEXT,
    version TEXT,
    url TEXT,
    page_named INTEGER NOT NULL DEFAULT 0,
    page_path TEXT,
    ordinal INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (session_id, artifact_id, published_at, ordinal)
);
