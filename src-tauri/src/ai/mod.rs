//! Native P4 foundation. Desktop IPC and network adapters are separate steps.
mod chat;
mod context;
pub mod ocr;
pub mod provider;
pub mod secrets;

pub use chat::{Attempt, Chat, Consent, Failure, Mode, Status};
pub use context::{EvidenceSlice, Manifest, Prepared, Source, SourceRange, Target};

pub(crate) fn interrupt_attempts(db: &rusqlite::Connection) -> rusqlite::Result<usize> {
    db.execute(
        "UPDATE ai_attempts SET status = 'interrupted' WHERE status = 'running'",
        [],
    )
}
