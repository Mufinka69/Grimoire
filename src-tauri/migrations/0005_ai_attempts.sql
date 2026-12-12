CREATE TABLE ai_conversations (
    id TEXT PRIMARY KEY NOT NULL
) STRICT;

CREATE TABLE ai_attempts (
    id TEXT PRIMARY KEY NOT NULL,
    conversation_id TEXT NOT NULL REFERENCES ai_conversations(id) ON DELETE CASCADE,
    manifest TEXT NOT NULL,
    manifest_hash TEXT NOT NULL CHECK (length(manifest_hash) = 64),
    approval TEXT NOT NULL CHECK (approval IN ('manual', 'conversation')),
    authorization TEXT NOT NULL,
    authorized_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    reserved INTEGER NOT NULL CHECK (reserved >= 0),
    released INTEGER NOT NULL DEFAULT 0 CHECK (released BETWEEN 0 AND reserved),
    status TEXT NOT NULL CHECK (status IN ('running', 'complete', 'limited', 'failed', 'cancelled', 'interrupted')),
    response TEXT NOT NULL DEFAULT '',
    usage TEXT,
    failure TEXT
) STRICT;

CREATE INDEX ai_attempts_conversation ON ai_attempts(conversation_id);
