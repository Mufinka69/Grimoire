//! Native P4 foundation. Network adapters and the chat panel are separate steps.
mod chat;
mod context;
pub mod ocr;
pub mod provider;
pub mod secrets;
pub(crate) mod secrets_commands;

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
