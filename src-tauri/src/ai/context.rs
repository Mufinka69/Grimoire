use std::{cmp::Reverse, collections::HashSet, sync::Arc};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::chat::Failure;
use super::ocr::Image;
use super::provider::{
    Cancellation, Evidence, EvidenceContent, HistoryRole, HistoryTurn, Input, Request,
};

const MAX_SOURCES: usize = 32;
const MAX_HISTORY: usize = 16;
const MAX_CONTEXT_BYTES: usize = 32 * 1024;

#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Source {
    Note {
        note_id: Uuid,
        revision: Uuid,
    },
    Pdf {
        document: Uuid,
        version: String,
        extraction: u32,
        page: u32,
    },
    PdfAnchor {
        document: Uuid,
        version: String,
        anchor_id: Uuid,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct SourceRange {
    pub source: Source,
    pub start: usize,
    pub end: usize,
}

impl SourceRange {
    pub(super) fn contains(&self, range: &Self) -> bool {
        self.source == range.source && self.start <= range.start && self.end >= range.end
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Target {
    pub provider: String,
    pub recipient: String,
    pub model: String,
}

#[derive(Serialize, Deserialize)]
pub struct EvidenceSlice {
    pub key: String,
    pub range: SourceRange,
    pub text: String,
    pub sha256: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct HistorySlice {
    pub attempt: Uuid,
    pub question: String,
    pub response: String,
    pub provenance: Vec<SourceRange>,
}

#[derive(Serialize, Deserialize)]
pub struct Manifest {
    pub attempt: Uuid,
    pub conversation: Uuid,
    pub target: Target,
    #[serde(default)]
    pub model_version: Option<String>,
    pub policy_version: String,
    pub question: String,
    pub evidence: Vec<EvidenceSlice>,
    history: Vec<HistorySlice>,
    pub omitted_history: Vec<Uuid>,
    pub output_cap: u32,
    pub input_tokens_estimate: u32,
    pub cost_estimate_microusd: Option<u64>,
    pub reserved_microusd: u64,
    pub price_version: Option<String>,
}

pub struct Prepared {
    pub(super) session: Uuid,
    pub(super) cancel: Arc<Cancellation>,
    pub(super) manifest: Manifest,
    pub(super) json: String,
    pub(super) hash: String,
}

impl Prepared {
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }
    pub fn hash(&self) -> &str {
        &self.hash
    }
}

impl Manifest {
    /// Inspect the exact prior turns included in this manifest before approval.
    pub fn history(&self) -> &[HistorySlice] {
        &self.history
    }

    /// Resolve a candidate citation against the exact text approved for this attempt.
    pub fn citation(&self, key: &str, quote: &str) -> Option<&SourceRange> {
        if quote.trim().is_empty() {
            return None;
        }
        self.evidence
            .iter()
            .find(|slice| slice.key == key && slice.text.contains(quote))
            .map(|slice| &slice.range)
    }

    pub(super) fn provenance(&self) -> impl Iterator<Item = &SourceRange> {
        self.evidence
            .iter()
            .map(|slice| &slice.range)
            .chain(self.history.iter().flat_map(|turn| &turn.provenance))
    }

    pub(super) fn permitted_by(&self, ranges: &[SourceRange]) -> bool {
        self.provenance()
            .all(|requested| ranges.iter().any(|allowed| allowed.contains(requested)))
    }

    pub(super) fn to_request(&self) -> Request {
        let history = self
            .history
            .iter()
            .flat_map(|turn| {
                [
                    HistoryTurn {
                        role: HistoryRole::User,
                        text: turn.question.clone(),
                    },
                    HistoryTurn {
                        role: HistoryRole::Assistant,
                        text: turn.response.clone(),
                    },
                ]
            })
            .collect();
        let evidence = self
            .evidence
            .iter()
            .map(|slice| Evidence {
                key: slice.key.clone(),
                content: EvidenceContent::Text(slice.text.clone()),
            })
            .collect();
        Request {
            attempt_id: self.attempt.to_string(),
            provider_id: self.target.provider.clone(),
            recipient_id: self.target.recipient.clone(),
            model_id: self.target.model.clone(),
            output_cap: self.output_cap,
            input: Input::Explain {
                question: self.question.clone(),
                history,
                evidence,
            },
        }
    }

    pub(super) fn omit_oldest_history(&mut self) -> bool {
        if self.history.is_empty() {
            return false;
        }
        self.omitted_history.push(self.history.remove(0).attempt);
        true
    }

    pub(super) fn seal(self, session: Uuid) -> Result<Prepared, Failure> {
        let json = serde_json::to_string(&self).map_err(|_| Failure::Storage)?;
        let hash = digest(&json);
        Ok(Prepared {
            session,
            cancel: Arc::new(Cancellation::default()),
            manifest: self,
            json,
            hash,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrManifest {
    pub attempt: Uuid,
    pub conversation: Uuid,
    pub target: Target,
    #[serde(default)]
    pub model_version: Option<String>,
    pub policy_version: String,
    pub schema_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_version: Option<String>,
    pub image_sha256: String,
    pub media_type: String,
    pub width: u32,
    pub height: u32,
    pub byte_length: usize,
    pub output_cap: u32,
    pub input_tokens_estimate: u32,
    pub image_units_estimate: Option<u32>,
    pub cost_estimate_microusd: Option<u64>,
    pub reserved_microusd: u64,
    pub price_version: Option<String>,
}

pub struct PreparedOcr {
    pub(super) session: Uuid,
    pub(super) cancel: Arc<Cancellation>,
    pub(super) manifest: OcrManifest,
    pub(super) image: Image,
    pub(super) json: String,
    pub(super) hash: String,
}

impl PreparedOcr {
    pub fn manifest(&self) -> &OcrManifest {
        &self.manifest
    }

    pub fn hash(&self) -> &str {
        &self.hash
    }

    pub(super) fn to_request(&self) -> Request {
        Request {
            attempt_id: self.manifest.attempt.to_string(),
            provider_id: self.manifest.target.provider.clone(),
            recipient_id: self.manifest.target.recipient.clone(),
            model_id: self.manifest.target.model.clone(),
            output_cap: self.manifest.output_cap,
            input: Input::Transcribe {
                image: self.image.clone(),
            },
        }
    }
}

impl OcrManifest {
    pub(super) fn seal(self, session: Uuid, image: Image) -> Result<PreparedOcr, Failure> {
        let json = serde_json::to_string(&self).map_err(|_| Failure::Storage)?;
        let hash = digest(&json);
        Ok(PreparedOcr {
            session,
            cancel: Arc::new(Cancellation::default()),
            manifest: self,
            image,
            json,
            hash,
        })
    }
}

pub(super) fn read_target(json: &str, hash: &str) -> Result<Target, Failure> {
    if digest(json) != hash {
        return Err(Failure::Storage);
    }
    #[derive(Deserialize)]
    struct Envelope {
        target: Target,
    }
    serde_json::from_str::<Envelope>(json)
        .map(|envelope| envelope.target)
        .map_err(|_| Failure::Storage)
}

pub(super) fn read_manifest(json: &str, hash: &str) -> Result<Manifest, Failure> {
    if digest(json) != hash {
        return Err(Failure::Storage);
    }
    serde_json::from_str(json).map_err(|_| Failure::Storage)
}

fn read_chat_manifest(json: &str, hash: &str) -> Result<Option<Manifest>, Failure> {
    if digest(json) != hash {
        return Err(Failure::Storage);
    }
    if let Ok(manifest) = serde_json::from_str::<Manifest>(json) {
        return Ok(Some(manifest));
    }
    if serde_json::from_str::<OcrManifest>(json).is_ok() {
        return Ok(None);
    }
    Err(Failure::Storage)
}

fn digest(text: &str) -> String {
    crate::storage::hex_digest(&Sha256::digest(text.as_bytes()))
}

pub(super) fn select(
    db: &Connection,
    conversation: Uuid,
    target: Target,
    question: String,
    selection: Vec<SourceRange>,
    history_ids: &[Uuid],
    output_cap: u32,
) -> Result<Manifest, Failure> {
    if selection.len() > MAX_SOURCES
        || history_ids.len() > MAX_HISTORY
        || question.trim().is_empty()
        || question.len() > MAX_CONTEXT_BYTES
        || output_cap == 0
        || output_cap > 2_000
    {
        return Err(Failure::InvalidInput);
    }
    let exists: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM ai_conversations WHERE id = ?1)",
        [conversation.to_string()],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(Failure::NotFound);
    }
    let mut budget = MAX_CONTEXT_BYTES - question.len();
    let mut evidence = Vec::<EvidenceSlice>::new();
    for range in &selection {
        if evidence.iter().any(|slice| slice.range == *range) {
            continue;
        }
        let text = source_text(db, &range.source)?;
        let slice = text
            .get(range.start..range.end)
            .filter(|text| !text.trim().is_empty())
            .ok_or(Failure::InvalidInput)?;
        budget = budget
            .checked_sub(slice.len())
            .ok_or(Failure::ContextLimit)?;
        evidence.push(EvidenceSlice {
            key: format!("S{}", evidence.len() + 1),
            range: range.clone(),
            text: slice.to_owned(),
            sha256: digest(slice),
        });
    }
    let (history, omitted_history) =
        select_history(db, conversation, history_ids, &selection, budget)?;
    Ok(Manifest {
        attempt: Uuid::new_v4(),
        conversation,
        target,
        model_version: None,
        policy_version: String::new(),
        question,
        evidence,
        history,
        omitted_history,
        output_cap,
        input_tokens_estimate: 0,
        cost_estimate_microusd: None,
        reserved_microusd: 0,
        price_version: None,
    })
}

pub(super) fn source_text(db: &Connection, source: &Source) -> Result<String, Failure> {
    let text = match source {
        Source::Note { note_id, revision } => db.query_row(
            "SELECT latex FROM note_revisions JOIN notes ON notes.id=note_id WHERE notes.trashed=0 AND note_id = ?1 AND rev = ?2",
            params![note_id.to_string(), revision.to_string()], |row| row.get(0)).optional()?,
        Source::Pdf { document, version, extraction, page } => db.query_row(
            "SELECT p.text FROM pdf_pages p JOIN pdf_index i USING (document_id)
             JOIN documents d ON d.id = p.document_id
             WHERE d.trashed=0 AND p.document_id = ?1 AND d.asset_hash = ?2 AND i.extraction_version = ?3 AND p.page = ?4",
            params![document.to_string(), version, extraction, page], |row| row.get(0)).optional()?,
        Source::PdfAnchor { document, version, anchor_id } => db.query_row(
            "SELECT a.quote FROM pdf_anchors a
             JOIN pdf_anchor_groups g ON g.operation_id = a.group_id
             JOIN documents d ON d.id=g.document_id WHERE d.trashed=0 AND g.document_id = ?1 AND g.asset_hash = ?2 AND a.id = ?3",
            params![document.to_string(), version, anchor_id.to_string()], |row| row.get(0)).optional()?,
    };
    text.ok_or(Failure::NotFound)
}

fn select_history(
    db: &Connection,
    conversation: Uuid,
    ids: &[Uuid],
    selection: &[SourceRange],
    mut budget: usize,
) -> Result<(Vec<HistorySlice>, Vec<Uuid>), Failure> {
    let mut included = Vec::new();
    let mut omitted = Vec::new();
    let mut seen = HashSet::new();
    let mut candidates = Vec::new();
    let mut query = db.prepare(
        "SELECT rowid, manifest, manifest_hash, response FROM ai_attempts
         WHERE id = ?1 AND conversation_id = ?2 AND status IN ('complete', 'limited')",
    )?;
    for id in ids.iter().copied().filter(|id| seen.insert(*id)) {
        let row: Option<(i64, String, String, String)> = query
            .query_row(params![id.to_string(), conversation.to_string()], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .optional()?;
        let Some((ordinal, json, hash, response)) = row else {
            omitted.push(id);
            continue;
        };
        let Some(prior) = read_chat_manifest(&json, &hash)? else {
            omitted.push(id);
            continue;
        };
        if prior.permitted_by(selection) {
            candidates.push((ordinal, id, prior, response));
        } else {
            omitted.push(id);
        }
    }
    // Allocate optional context to the newest eligible turns first.
    candidates.sort_unstable_by_key(|(ordinal, _, _, _)| Reverse(*ordinal));
    for (_, id, prior, response) in candidates {
        let Some(remaining) = budget.checked_sub(prior.question.len() + response.len()) else {
            omitted.push(id);
            continue;
        };
        budget = remaining;
        let mut provenance = Vec::new();
        for range in prior.provenance() {
            if !provenance.contains(range) {
                provenance.push(range.clone());
            }
        }
        included.push(HistorySlice {
            attempt: id,
            provenance,
            question: prior.question,
            response,
        });
    }
    included.reverse();
    Ok((included, omitted))
}
