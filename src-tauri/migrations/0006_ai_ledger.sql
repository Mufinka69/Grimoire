-- Durable approval and budget ledger. Consent lasts one application session (O02).
CREATE TABLE ai_sessions (
    id TEXT PRIMARY KEY NOT NULL,
    budget INTEGER NOT NULL CHECK (budget >= 0),
    debited INTEGER NOT NULL DEFAULT 0 CHECK (debited BETWEEN 0 AND budget),
    started_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    ended_at TEXT
) STRICT;

CREATE TABLE ai_consents (
    id TEXT PRIMARY KEY NOT NULL,
    conversation_id TEXT NOT NULL REFERENCES ai_conversations(id) ON DELETE CASCADE,
    session_id TEXT NOT NULL REFERENCES ai_sessions(id),
    target TEXT NOT NULL,
    credential_revision TEXT,
    authorized_sources TEXT NOT NULL,
    effective_sources TEXT NOT NULL,
    per_attempt INTEGER NOT NULL CHECK (per_attempt >= 0),
    total INTEGER NOT NULL CHECK (total >= per_attempt),
    debited INTEGER NOT NULL DEFAULT 0 CHECK (debited BETWEEN 0 AND total),
    granted_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    ended_at TEXT,
    end_reason TEXT CHECK (end_reason IN ('revoked', 'replaced', 'sessionEnd')),
    CHECK ((ended_at IS NULL) = (end_reason IS NULL))
) STRICT;

CREATE UNIQUE INDEX ai_consents_active ON ai_consents(conversation_id) WHERE ended_at IS NULL;

ALTER TABLE ai_attempts ADD COLUMN session_id TEXT REFERENCES ai_sessions(id);
ALTER TABLE ai_attempts ADD COLUMN consent_id TEXT REFERENCES ai_consents(id);
