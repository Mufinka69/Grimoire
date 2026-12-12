-- Separate authorization limits (budget/total) from unbounded actual_spent and
-- currently in-flight open_reserved amounts so overruns are preserved durably
-- and refunds of other attempts can never resurrect spent budget (R10/R11).
ALTER TABLE ai_sessions ADD COLUMN actual_spent INTEGER NOT NULL DEFAULT 0 CHECK (actual_spent >= 0);
ALTER TABLE ai_sessions ADD COLUMN open_reserved INTEGER NOT NULL DEFAULT 0 CHECK (open_reserved >= 0);

ALTER TABLE ai_consents ADD COLUMN actual_spent INTEGER NOT NULL DEFAULT 0 CHECK (actual_spent >= 0);
ALTER TABLE ai_consents ADD COLUMN open_reserved INTEGER NOT NULL DEFAULT 0 CHECK (open_reserved >= 0);

ALTER TABLE ai_attempts ADD COLUMN actual_cost INTEGER CHECK (actual_cost IS NULL OR actual_cost >= 0);

UPDATE ai_attempts
SET actual_cost = MAX(0, reserved - released)
WHERE status != 'running';

UPDATE ai_sessions
SET open_reserved = COALESCE(
        (SELECT SUM(reserved) FROM ai_attempts
         WHERE ai_attempts.session_id = ai_sessions.id AND ai_attempts.status = 'running'),
        0
    );

UPDATE ai_sessions
SET actual_spent = MAX(0, debited - open_reserved);

UPDATE ai_consents
SET open_reserved = COALESCE(
        (SELECT SUM(reserved) FROM ai_attempts
         WHERE ai_attempts.consent_id = ai_consents.id AND ai_attempts.status = 'running'),
        0
    );

UPDATE ai_consents
SET actual_spent = MAX(0, debited - open_reserved);
