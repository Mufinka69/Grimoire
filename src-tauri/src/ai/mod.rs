//! Native P4/v9.1 AI layer: provider contracts, controlled OpenAI/Anthropic/
//! Gemini/Ollama adapters, secrets store, durable consent/budget ledger and OCR preparation.
pub mod anthropic;
mod chat;
mod context;
pub mod gemini;
mod http_stream;
pub mod ocr;
pub(crate) mod ocr_commands;
pub mod ollama;
pub mod openai;
pub mod provider;
pub mod secrets;
pub(crate) mod secrets_commands;

#[cfg(test)]
mod adapter_tests;

pub use chat::{Attempt, Chat, Consent, Failure, Mode, OcrAttempt, Status};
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
         UPDATE ai_attempts SET status = 'interrupted',
             failure = COALESCE(failure, 'processLost')
         WHERE status = 'running';
         UPDATE ai_consents SET ended_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
             end_reason = 'sessionEnd'
         WHERE ended_at IS NULL;
         UPDATE ai_sessions SET ended_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE ended_at IS NULL;
         COMMIT;",
    )
}
