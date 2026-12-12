use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use uuid::Uuid;

use super::context::{self, Prepared, SourceRange, Target};
use super::provider::{
    AuthorizedRequest, Cancellation, DeterministicProvider, Event, Execution, Provider,
    ProviderError, StopReason,
};

const MAX_PENDING_APPROVALS: usize = 64;
const MAX_CONSENTS: usize = 64;
const MAX_ACTIVE: usize = 16;
const MAX_RESPONSE_BYTES: usize = 64 * 1024;

#[derive(Debug)]
pub enum Failure {
    InvalidInput,
    NotFound,
    Storage,
    ContextLimit,
    Unapproved,
    Cancelled,
    Budget,
    Duplicate,
    Busy,
    Provider(ProviderError),
}

impl From<rusqlite::Error> for Failure {
    fn from(_: rusqlite::Error) -> Self {
        Self::Storage
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Manual { approval: Uuid },
    Conversation { consent: Uuid },
}

#[derive(Serialize)]
pub struct Consent {
    pub conversation: Uuid,
    pub target: Target,
    pub sources: Vec<SourceRange>,
    pub per_attempt_microusd: u64,
    pub total_microusd: u64,
}

struct Grant {
    id: Uuid,
    scope: Consent,
    debited: u64,
    authorized_sources: Vec<SourceRange>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Running,
    Complete,
    Limited,
    Failed,
    Cancelled,
    Interrupted,
}

impl Status {
    fn read(value: &str) -> Result<Self, Failure> {
        match value {
            "running" => Ok(Self::Running),
            "complete" => Ok(Self::Complete),
            "limited" => Ok(Self::Limited),
            "failed" => Ok(Self::Failed),
            "cancelled" => Ok(Self::Cancelled),
            "interrupted" => Ok(Self::Interrupted),
            _ => Err(Failure::Storage),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Complete => "complete",
            Self::Limited => "limited",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
        }
    }
}

#[derive(Serialize)]
pub struct Attempt {
    pub id: Uuid,
    pub status: Status,
    pub approved_manifest_hash: String,
    pub reserved_microusd: u64,
    pub released_microusd: u64,
    pub response: String,
    pub usage: Option<serde_json::Value>,
    pub failure: Option<String>,
}

struct Approval {
    conversation: Uuid,
    hash: String,
}

struct Active {
    conversation: Uuid,
    cancel: Arc<Cancellation>,
    debit: u64,
    consent: Option<Uuid>,
    sources: Vec<SourceRange>,
}

struct Gate {
    remaining: u64,
    manual: HashMap<Uuid, Approval>,
    grants: HashMap<Uuid, Grant>,
    active: HashMap<Uuid, Active>,
}

/// One gate per active profile session. Only the controlled adapter is accepted
/// until the real transport and credential checks have their own integration.
pub struct Chat<'db> {
    db: &'db Mutex<Connection>,
    provider: DeterministicProvider,
    session: Uuid,
    gate: Mutex<Gate>,
}

impl<'db> Chat<'db> {
    pub fn new(
        db: &'db Mutex<Connection>,
        provider: DeterministicProvider,
        budget_microusd: u64,
    ) -> Self {
        Self {
            db,
            provider,
            session: Uuid::new_v4(),
            gate: Mutex::new(Gate {
                remaining: budget_microusd,
                manual: HashMap::new(),
                grants: HashMap::new(),
                active: HashMap::new(),
            }),
        }
    }

    pub fn create_conversation(&self) -> Result<Uuid, Failure> {
        let id = Uuid::new_v4();
        self.db.lock().map_err(|_| Failure::Storage)?.execute(
            "INSERT INTO ai_conversations (id) VALUES (?1)",
            [id.to_string()],
        )?;
        Ok(id)
    }

    pub fn prepare(
        &self,
        conversation: Uuid,
        model_id: &str,
        question: String,
        selection: Vec<SourceRange>,
        history: &[Uuid],
        output_cap: u32,
    ) -> Result<Prepared, Failure> {
        let model = self
            .provider
            .models()
            .iter()
            .find(|model| model.model_id == model_id && model.execution == Execution::Local)
            .ok_or(Failure::InvalidInput)?;
        let target = Target {
            provider: model.provider_id.clone(),
            recipient: model.recipient_id.clone(),
            model: model.model_id.clone(),
        };
        let mut manifest = {
            let db = self.db.lock().map_err(|_| Failure::Storage)?;
            context::select(
                &db,
                conversation,
                target,
                question,
                selection,
                history,
                output_cap,
            )?
        };
        let estimate = loop {
            let request = manifest.to_request();
            manifest.policy_version = request.system_policy().version().into();
            match self.provider.estimate(&request) {
                Ok(estimate) if estimate.input_tokens <= 8_000 => break estimate,
                Ok(_) | Err(ProviderError::ContextLimit) => {
                    if !manifest.omit_oldest_history() {
                        return Err(Failure::ContextLimit);
                    }
                }
                Err(error) => return Err(Failure::Provider(error)),
            }
        };
        if estimate.currency.as_deref() != Some("USD") {
            return Err(Failure::Budget);
        }
        manifest.input_tokens_estimate = estimate.input_tokens;
        manifest.cost_estimate_microusd = estimate.cost_estimate;
        manifest.reserved_microusd = estimate.budget_debit.ok_or(Failure::Budget)?;
        if manifest.reserved_microusd > i64::MAX as u64 {
            return Err(Failure::Budget);
        }
        manifest.price_version = estimate.price_version;
        manifest.seal(self.session)
    }

    pub fn approve(&self, prepared: &Prepared) -> Result<Uuid, Failure> {
        self.check_session(prepared)?;
        let mut gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        if prepared.cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        if let Some((id, _)) = gate
            .manual
            .iter()
            .find(|(_, approval)| approval.hash == prepared.hash)
        {
            return Ok(*id);
        }
        let db = self.db.lock().map_err(|_| Failure::Storage)?;
        if already_admitted(&db, prepared.manifest.attempt)? {
            return Err(Failure::Duplicate);
        }
        if gate.manual.len() >= MAX_PENDING_APPROVALS {
            return Err(Failure::Busy);
        }
        let id = Uuid::new_v4();
        gate.manual.insert(
            id,
            Approval {
                conversation: prepared.manifest.conversation,
                hash: prepared.hash.clone(),
            },
        );
        Ok(id)
    }

    /// The caller explicitly replaces any previous consent for this conversation.
    pub fn allow_conversation(&self, scope: Consent) -> Result<Uuid, Failure> {
        if scope.sources.len() > 32
            || scope.sources.iter().any(|range| range.start >= range.end)
            || scope.per_attempt_microusd > scope.total_microusd
        {
            return Err(Failure::InvalidInput);
        }
        let mut gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        if !gate.grants.contains_key(&scope.conversation) && gate.grants.len() >= MAX_CONSENTS {
            return Err(Failure::Busy);
        }
        gate.revoke(scope.conversation);
        let id = Uuid::new_v4();
        gate.grants.insert(
            scope.conversation,
            Grant {
                id,
                authorized_sources: scope.sources.clone(),
                scope,
                debited: 0,
            },
        );
        Ok(id)
    }

    /// A narrower scope preserves the ledger and invalidates broader pending data.
    pub fn narrow(
        &self,
        conversation: Uuid,
        consent: Uuid,
        sources: Vec<SourceRange>,
    ) -> Result<(), Failure> {
        if sources.len() > 32 || sources.iter().any(|range| range.start >= range.end) {
            return Err(Failure::InvalidInput);
        }
        let mut gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        let grant = gate
            .grants
            .get_mut(&conversation)
            .filter(|grant| grant.id == consent)
            .ok_or(Failure::Unapproved)?;
        if sources
            .iter()
            .any(|range| !grant.scope.sources.iter().any(|old| old.contains(range)))
        {
            return Err(Failure::Unapproved);
        }
        for active in gate
            .active
            .values()
            .filter(|active| active.conversation == conversation)
        {
            if active
                .sources
                .iter()
                .any(|need| !sources.iter().any(|allowed| allowed.contains(need)))
            {
                active.cancel.cancel();
            }
        }
        gate.grants
            .get_mut(&conversation)
            .expect("grant under gate")
            .scope
            .sources = sources;
        gate.manual
            .retain(|_, approval| approval.conversation != conversation);
        Ok(())
    }

    /// Revoke pending sends, end conversation consent, and cancel active streams.
    pub fn revoke(&self, conversation: Uuid) -> Result<(), Failure> {
        self.gate
            .lock()
            .map_err(|_| Failure::Storage)?
            .revoke(conversation);
        Ok(())
    }

    pub fn cancel(&self, prepared: &Prepared) -> Result<(), Failure> {
        self.check_session(prepared)?;
        let mut gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        prepared.cancel.cancel();
        gate.manual
            .retain(|_, approval| approval.hash != prepared.hash);
        Ok(())
    }

    pub fn send(&self, prepared: &Prepared, mode: Mode) -> Result<Attempt, Failure> {
        let cancel = self.admit(prepared, mode)?;
        self.execute(prepared, &cancel)
    }

    fn execute(&self, prepared: &Prepared, cancel: &Cancellation) -> Result<Attempt, Failure> {
        let id = prepared.manifest.attempt;
        let result = self.stream(prepared, cancel);
        let mut gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        if let Some(active) = gate.active.remove(&id)
            && matches!(result, Ok(true))
        {
            gate.remaining += active.debit;
            if let Some(grant) = gate
                .grants
                .get_mut(&active.conversation)
                .filter(|grant| Some(grant.id) == active.consent)
            {
                grant.debited -= active.debit;
            }
        }
        drop(gate);
        result?;
        self.attempt(prepared.manifest.conversation, id)
    }

    pub fn attempt(&self, conversation: Uuid, id: Uuid) -> Result<Attempt, Failure> {
        let db = self.db.lock().map_err(|_| Failure::Storage)?;
        let row = db
            .query_row(
                "SELECT status, manifest_hash, reserved, released, response, usage, failure
             FROM ai_attempts WHERE id = ?1 AND conversation_id = ?2",
                params![id.to_string(), conversation.to_string()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get(4)?,
                        row.get::<_, Option<String>>(5)?,
                        row.get(6)?,
                    ))
                },
            )
            .optional()?;
        let (
            status,
            approved_manifest_hash,
            reserved_microusd,
            released_microusd,
            response,
            usage,
            failure,
        ) = row.ok_or(Failure::NotFound)?;
        let usage = usage
            .map(|json| serde_json::from_str(&json))
            .transpose()
            .map_err(|_| Failure::Storage)?;
        Ok(Attempt {
            id,
            status: Status::read(&status)?,
            approved_manifest_hash,
            reserved_microusd: u64::try_from(reserved_microusd).map_err(|_| Failure::Storage)?,
            released_microusd: u64::try_from(released_microusd).map_err(|_| Failure::Storage)?,
            response,
            usage,
            failure,
        })
    }

    pub fn recent_attempts(&self, conversation: Uuid, limit: u32) -> Result<Vec<Uuid>, Failure> {
        if !(1..=64).contains(&limit) {
            return Err(Failure::InvalidInput);
        }
        let db = self.db.lock().map_err(|_| Failure::Storage)?;
        let mut query = db.prepare(
            "SELECT id FROM ai_attempts WHERE conversation_id = ?1 ORDER BY rowid DESC LIMIT ?2",
        )?;
        let ids = query.query_map(params![conversation.to_string(), limit], |row| {
            row.get::<_, String>(0)
        })?;
        ids.map(|id| Uuid::parse_str(&id?).map_err(|_| Failure::Storage))
            .collect()
    }

    pub fn approved_manifest(
        &self,
        conversation: Uuid,
        attempt: Uuid,
    ) -> Result<context::Manifest, Failure> {
        let db = self.db.lock().map_err(|_| Failure::Storage)?;
        let row: Option<(String, String)> = db.query_row(
            "SELECT manifest, manifest_hash FROM ai_attempts WHERE id = ?1 AND conversation_id = ?2",
            params![attempt.to_string(), conversation.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?;
        let (json, hash) = row.ok_or(Failure::NotFound)?;
        context::read_manifest(&json, &hash)
    }

    pub fn authorization(
        &self,
        conversation: Uuid,
        attempt: Uuid,
    ) -> Result<serde_json::Value, Failure> {
        let db = self.db.lock().map_err(|_| Failure::Storage)?;
        let row: Option<(String, String, String)> = db
            .query_row(
                "SELECT authorization, authorized_at, manifest_hash FROM ai_attempts
             WHERE id = ?1 AND conversation_id = ?2",
                params![attempt.to_string(), conversation.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let (proof, at, hash) = row.ok_or(Failure::NotFound)?;
        let approval: serde_json::Value =
            serde_json::from_str(&proof).map_err(|_| Failure::Storage)?;
        Ok(serde_json::json!({ "approval": approval, "authorizedAt": at, "manifestHash": hash }))
    }

    fn check_session(&self, prepared: &Prepared) -> Result<(), Failure> {
        if prepared.session != self.session {
            return Err(Failure::Unapproved);
        }
        Ok(())
    }

    fn admit(&self, prepared: &Prepared, mode: Mode) -> Result<Arc<Cancellation>, Failure> {
        self.check_session(prepared)?;
        let manifest = &prepared.manifest;
        let mut gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        if prepared.cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        let db = self.db.lock().map_err(|_| Failure::Storage)?;
        if already_admitted(&db, manifest.attempt)? {
            return Err(Failure::Duplicate);
        }
        if gate.active.len() >= MAX_ACTIVE {
            return Err(Failure::Busy);
        }
        let debit = manifest.reserved_microusd;
        let (approval, proof, consent) = match mode {
            Mode::Manual { approval } => {
                if !gate
                    .manual
                    .get(&approval)
                    .is_some_and(|entry| entry.hash == prepared.hash)
                {
                    return Err(Failure::Unapproved);
                }
                (
                    "manual",
                    serde_json::json!({ "mode": "manual", "id": approval }),
                    None,
                )
            }
            Mode::Conversation { consent } => {
                let grant = gate
                    .grants
                    .get(&manifest.conversation)
                    .filter(|grant| grant.id == consent)
                    .ok_or(Failure::Unapproved)?;
                if grant.scope.target != manifest.target
                    || !manifest.permitted_by(&grant.scope.sources)
                {
                    return Err(Failure::Unapproved);
                }
                if debit > grant.scope.per_attempt_microusd
                    || debit > grant.scope.total_microusd - grant.debited
                {
                    return Err(Failure::Budget);
                }
                let proof = serde_json::json!({ "mode": "conversation", "id": consent,
                    "authorizedSources": grant.authorized_sources, "effectiveScope": grant.scope });
                ("conversation", proof, Some(consent))
            }
        };
        let remaining = gate.remaining.checked_sub(debit).ok_or(Failure::Budget)?;
        // Serialize revocation, the durable attempt, and reservation before invoking any adapter.
        db.execute(
            "INSERT INTO ai_attempts (id, conversation_id, manifest, manifest_hash, approval, authorization, reserved, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'running')",
            params![manifest.attempt.to_string(), manifest.conversation.to_string(),
                prepared.json, prepared.hash, approval, proof.to_string(), i64::try_from(debit).map_err(|_| Failure::Budget)?],
        )?;
        gate.remaining = remaining;
        gate.manual.retain(|_, entry| entry.hash != prepared.hash);
        if matches!(mode, Mode::Conversation { .. }) {
            gate.grants
                .get_mut(&manifest.conversation)
                .expect("grant under gate")
                .debited += debit;
        }
        let cancel = Arc::clone(&prepared.cancel);
        gate.active.insert(
            manifest.attempt,
            Active {
                conversation: manifest.conversation,
                cancel: Arc::clone(&cancel),
                debit,
                consent,
                sources: manifest.provenance().cloned().collect(),
            },
        );
        Ok(cancel)
    }

    fn stream(&self, prepared: &Prepared, cancel: &Cancellation) -> Result<bool, Failure> {
        let attempt = prepared.manifest.attempt.to_string();
        let mut sink = Sink::new(self.db, &attempt);
        self.provider.generate(
            &AuthorizedRequest::new(prepared.manifest.to_request()),
            cancel,
            &mut |event| {
                if let Err(error) = sink.record(event) {
                    sink.error = Some(error);
                    cancel.cancel();
                }
            },
        );
        sink.finish()
    }
}

fn already_admitted(db: &Connection, attempt: Uuid) -> Result<bool, Failure> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM ai_attempts WHERE id = ?1)",
        [attempt.to_string()],
        |row| row.get(0),
    )?)
}

impl Gate {
    fn revoke(&mut self, conversation: Uuid) {
        self.grants.remove(&conversation);
        self.manual
            .retain(|_, entry| entry.conversation != conversation);
        for active in self
            .active
            .values()
            .filter(|active| active.conversation == conversation)
        {
            active.cancel.cancel();
        }
    }
}

struct Sink<'a> {
    db: &'a Mutex<Connection>,
    attempt: &'a str,
    bytes: usize,
    started: bool,
    sequence: Option<u32>,
    status: Option<Status>,
    failure: Option<&'static str>,
    error: Option<Failure>,
}

impl<'a> Sink<'a> {
    fn new(db: &'a Mutex<Connection>, attempt: &'a str) -> Self {
        Self {
            db,
            attempt,
            bytes: 0,
            started: false,
            sequence: None,
            status: None,
            failure: None,
            error: None,
        }
    }

    fn record(&mut self, event: Event) -> Result<(), Failure> {
        if self.status.is_some() || self.error.is_some() {
            return Ok(());
        }
        match event {
            Event::Started => self.started = true,
            Event::TextDelta { seq, text } => {
                if self.sequence.is_some_and(|previous| seq <= previous)
                    || text.len() > MAX_RESPONSE_BYTES - self.bytes
                {
                    self.status = Some(Status::Failed);
                    self.failure = Some("invalidStream");
                    return Ok(());
                }
                self.db.lock().map_err(|_| Failure::Storage)?.execute(
                    "UPDATE ai_attempts SET response = response || ?1 WHERE id = ?2 AND status = 'running'",
                    params![text, self.attempt])?;
                self.bytes += text.len();
                self.sequence = Some(seq);
            }
            Event::Usage(usage) => {
                self.started = true;
                let json = serde_json::json!({"inputTokens": usage.input_tokens,
                    "outputTokens": usage.output_tokens, "imageUnits": usage.image_units, "final": usage.final_report});
                self.db.lock().map_err(|_| Failure::Storage)?.execute(
                    "UPDATE ai_attempts SET usage = ?1 WHERE id = ?2 AND status = 'running'",
                    params![json.to_string(), self.attempt],
                )?;
            }
            Event::Finished(reason) => {
                self.status = Some(match reason {
                    StopReason::Complete => Status::Complete,
                    StopReason::OutputLimit => Status::Limited,
                })
            }
            Event::Failed(error) => {
                self.status = Some(Status::Failed);
                self.failure = Some(error.code());
            }
            Event::Cancelled => self.status = Some(Status::Cancelled),
            Event::OcrDraft(_) => {
                self.status = Some(Status::Failed);
                self.failure = Some("invalidStream");
            }
        }
        Ok(())
    }

    fn finish(self) -> Result<bool, Failure> {
        if let Some(error) = self.error {
            if let Ok(db) = self.db.lock() {
                let _ = db.execute(
                    "UPDATE ai_attempts SET status = 'interrupted', failure = 'storage'
                     WHERE id = ?1 AND status = 'running'",
                    [self.attempt],
                );
            }
            return Err(error);
        }
        let status = self.status.unwrap_or(Status::Failed);
        let failure = if self.status.is_none() {
            Some("incompleteStream")
        } else {
            self.failure
        };
        let release = status == Status::Cancelled && !self.started && self.bytes == 0;
        self.db.lock().map_err(|_| Failure::Storage)?.execute(
            "UPDATE ai_attempts SET status = ?1, failure = ?2,
             released = CASE WHEN ?3 THEN reserved ELSE released END
             WHERE id = ?4 AND status = 'running'",
            params![status.as_str(), failure, release, self.attempt],
        )?;
        Ok(release)
    }
}

#[cfg(test)]
mod tests;
