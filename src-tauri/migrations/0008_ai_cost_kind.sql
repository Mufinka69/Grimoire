-- Distinguish provider-confirmed actual costs from conservatively retained
-- reservations on failed, interrupted, or post-start cancelled attempts (v10/v10.1).
ALTER TABLE ai_attempts ADD COLUMN cost_kind TEXT CHECK (cost_kind IS NULL OR cost_kind IN ('confirmed', 'conservative'));

ALTER TABLE ai_sessions ADD COLUMN confirmed_spent INTEGER NOT NULL DEFAULT 0 CHECK (confirmed_spent >= 0);
ALTER TABLE ai_sessions ADD COLUMN conservative_spent INTEGER NOT NULL DEFAULT 0 CHECK (conservative_spent >= 0);

ALTER TABLE ai_consents ADD COLUMN confirmed_spent INTEGER NOT NULL DEFAULT 0 CHECK (confirmed_spent >= 0);
ALTER TABLE ai_consents ADD COLUMN conservative_spent INTEGER NOT NULL DEFAULT 0 CHECK (conservative_spent >= 0);

-- Classify historical attempts fail-closed: only treat usage-based settlements
-- as 'confirmed' when the stored usage JSON is a valid object carrying an
-- authoritative final report (`final == true`) with non-negative integer
-- `inputTokens` and `outputTokens` (matching `Provider::settle_usage`), or
-- when a paid reservation was fully refunded before HTTP dispatch.
UPDATE ai_attempts
SET cost_kind = CASE
    WHEN status IN ('complete', 'limited')
         AND usage IS NOT NULL
         AND json_valid(usage) = 1
         AND json_type(usage) = 'object'
         AND json_type(usage, '$.final') = 'true'
         AND json_type(usage, '$.inputTokens') = 'integer'
         AND json_extract(usage, '$.inputTokens') >= 0
         AND json_type(usage, '$.outputTokens') = 'integer'
         AND json_extract(usage, '$.outputTokens') >= 0
         AND (
             NOT (json_valid(manifest) = 1 AND json_type(manifest) = 'object')
             OR COALESCE(json_type(manifest, '$.price_version'), '') != 'null'
         )
         THEN 'confirmed'
    WHEN actual_cost IS NOT NULL
         AND actual_cost > reserved
         AND usage IS NOT NULL
         AND json_valid(usage) = 1
         AND json_type(usage) = 'object'
         AND json_type(usage, '$.final') = 'true'
         AND json_type(usage, '$.inputTokens') = 'integer'
         AND json_extract(usage, '$.inputTokens') >= 0
         AND json_type(usage, '$.outputTokens') = 'integer'
         AND json_extract(usage, '$.outputTokens') >= 0
         THEN 'confirmed'
    WHEN status = 'cancelled' AND reserved > 0 AND released = reserved THEN 'confirmed'
    ELSE 'conservative'
END
WHERE status != 'running';

UPDATE ai_sessions
SET confirmed_spent = MIN(
        actual_spent,
        COALESCE(
            (SELECT SUM(COALESCE(actual_cost, 0)) FROM ai_attempts
             WHERE ai_attempts.session_id = ai_sessions.id AND ai_attempts.cost_kind = 'confirmed'),
            0
        )
    );

UPDATE ai_sessions
SET conservative_spent = MAX(0, actual_spent - confirmed_spent);

UPDATE ai_consents
SET confirmed_spent = MIN(
        actual_spent,
        COALESCE(
            (SELECT SUM(COALESCE(actual_cost, 0)) FROM ai_attempts
             WHERE ai_attempts.consent_id = ai_consents.id AND ai_attempts.cost_kind = 'confirmed'),
            0
        )
    );

UPDATE ai_consents
SET conservative_spent = MAX(0, actual_spent - confirmed_spent);
