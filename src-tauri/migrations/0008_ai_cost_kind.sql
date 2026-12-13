-- Distinguish provider-confirmed actual costs from conservatively retained
-- reservations on failed, interrupted, or post-start cancelled attempts (v10).
ALTER TABLE ai_attempts ADD COLUMN cost_kind TEXT CHECK (cost_kind IS NULL OR cost_kind IN ('confirmed', 'conservative'));

ALTER TABLE ai_sessions ADD COLUMN confirmed_spent INTEGER NOT NULL DEFAULT 0 CHECK (confirmed_spent >= 0);
ALTER TABLE ai_sessions ADD COLUMN conservative_spent INTEGER NOT NULL DEFAULT 0 CHECK (conservative_spent >= 0);

ALTER TABLE ai_consents ADD COLUMN confirmed_spent INTEGER NOT NULL DEFAULT 0 CHECK (confirmed_spent >= 0);
ALTER TABLE ai_consents ADD COLUMN conservative_spent INTEGER NOT NULL DEFAULT 0 CHECK (conservative_spent >= 0);

UPDATE ai_attempts
SET cost_kind = CASE
    WHEN status IN ('complete', 'limited') AND usage IS NOT NULL THEN 'confirmed'
    WHEN status = 'cancelled' AND released = reserved THEN 'confirmed'
    ELSE 'conservative'
END
WHERE status != 'running';

UPDATE ai_sessions
SET confirmed_spent = COALESCE(
        (SELECT SUM(COALESCE(actual_cost, 0)) FROM ai_attempts
         WHERE ai_attempts.session_id = ai_sessions.id AND ai_attempts.cost_kind = 'confirmed'),
        0
    );

UPDATE ai_sessions
SET conservative_spent = MAX(0, actual_spent - confirmed_spent);

UPDATE ai_consents
SET confirmed_spent = COALESCE(
        (SELECT SUM(COALESCE(actual_cost, 0)) FROM ai_attempts
         WHERE ai_attempts.consent_id = ai_consents.id AND ai_attempts.cost_kind = 'confirmed'),
        0
    );

UPDATE ai_consents
SET conservative_spent = MAX(0, actual_spent - confirmed_spent);
