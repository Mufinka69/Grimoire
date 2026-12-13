//! Native P4/v9.1 AI layer: provider contracts, controlled OpenAI/Anthropic/
//! Gemini/Ollama adapters, secrets store, durable consent/budget ledger and OCR preparation.
pub mod anthropic;
mod chat;
mod context;
pub mod gemini;
mod http_stream;
pub mod ocr;
pub(crate) mod ocr_commands;
pub mod ocr_normalize;
pub mod ollama;
pub mod openai;
pub mod provider;
pub mod secrets;
pub(crate) mod secrets_commands;

#[cfg(test)]
mod adapter_tests;

pub use chat::{Attempt, Chat, Consent, CostKind, Failure, Mode, OcrAttempt, Status};
pub use context::{
    EvidenceSlice, HistorySlice, Manifest, OcrManifest, Prepared, PreparedOcr, Source, SourceRange,
    Target,
};

/// Close everything that belonged to a previous process. A running attempt may
/// already have reached the recipient, so its reservation is kept and nothing is
/// retried. Conversation consent lasts one application session (O02).
pub(crate) fn recover_after_restart(db: &rusqlite::Connection) -> rusqlite::Result<()> {
    db.execute_batch(
        "BEGIN IMMEDIATE;
         UPDATE ai_sessions
         SET actual_spent = actual_spent + COALESCE(
                 (SELECT SUM(reserved) FROM ai_attempts
                  WHERE ai_attempts.session_id = ai_sessions.id AND ai_attempts.status = 'running'),
                 0
             ),
             conservative_spent = conservative_spent + COALESCE(
                 (SELECT SUM(reserved) FROM ai_attempts
                  WHERE ai_attempts.session_id = ai_sessions.id AND ai_attempts.status = 'running'),
                 0
             ),
             open_reserved = MAX(0, open_reserved - COALESCE(
                 (SELECT SUM(reserved) FROM ai_attempts
                  WHERE ai_attempts.session_id = ai_sessions.id AND ai_attempts.status = 'running'),
                 0
             )),
             ended_at = COALESCE(ended_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         WHERE ended_at IS NULL
            OR EXISTS (SELECT 1 FROM ai_attempts WHERE ai_attempts.session_id = ai_sessions.id AND ai_attempts.status = 'running');
         UPDATE ai_consents
         SET actual_spent = actual_spent + COALESCE(
                 (SELECT SUM(reserved) FROM ai_attempts
                  WHERE ai_attempts.consent_id = ai_consents.id AND ai_attempts.status = 'running'),
                 0
             ),
             conservative_spent = conservative_spent + COALESCE(
                 (SELECT SUM(reserved) FROM ai_attempts
                  WHERE ai_attempts.consent_id = ai_consents.id AND ai_attempts.status = 'running'),
                 0
             ),
             open_reserved = MAX(0, open_reserved - COALESCE(
                 (SELECT SUM(reserved) FROM ai_attempts
                  WHERE ai_attempts.consent_id = ai_consents.id AND ai_attempts.status = 'running'),
                 0
             )),
             ended_at = COALESCE(ended_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
             end_reason = COALESCE(end_reason, 'sessionEnd')
         WHERE ended_at IS NULL
            OR EXISTS (SELECT 1 FROM ai_attempts WHERE ai_attempts.consent_id = ai_consents.id AND ai_attempts.status = 'running');
         UPDATE ai_attempts
         SET status = 'interrupted',
             failure = COALESCE(failure, 'processLost'),
             actual_cost = COALESCE(actual_cost, reserved),
             cost_kind = COALESCE(cost_kind, 'conservative')
         WHERE status = 'running';
         COMMIT;",
    )
}
