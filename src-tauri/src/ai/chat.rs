use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::Serialize;
use uuid::Uuid;

use super::context::{self, OcrManifest, Prepared, PreparedOcr, SourceRange, Target};
use super::ocr::{self, Image, OcrDraft};
use super::provider::{
    AuthorizedRequest, Cancellation, DeterministicProvider, Event, Execution, Input, ModelSpec,
    Provider, ProviderError, ProviderRegistry, Request, StopReason, Usage,
};
use super::secrets::{Credential, CredentialError, CredentialGate, CredentialScope};

const MAX_PENDING_APPROVALS: usize = 64;
const MAX_CONSENTS: usize = 64;
const MAX_ACTIVE: usize = 16;
const MAX_SCOPE_SOURCES: usize = 32;
const MAX_RESPONSE_BYTES: usize = 64 * 1024;
const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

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
    Credential(CredentialError),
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

#[derive(Clone, Serialize)]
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
    credential_revision: Option<Uuid>,
    actual_spent: u64,
    open_reserved: u64,
    authorized_sources: Vec<SourceRange>,
}

impl Grant {
    fn committed(&self) -> u64 {
        self.actual_spent.saturating_add(self.open_reserved)
    }

    /// Checks whether a new attempt can be admitted under this conversation's
    /// limits without risk of arithmetic underflow even after an overrun (R10).
    fn can_admit(&self, debit: u64, is_remote: bool) -> bool {
        if debit > self.scope.per_attempt_microusd {
            return false;
        }
        let committed = self.committed();
        if committed > self.scope.total_microusd {
            return false;
        }
        if (debit > 0 || is_remote) && self.actual_spent >= self.scope.total_microusd {
            return false;
        }
        committed
            .checked_add(debit)
            .is_some_and(|next| next <= self.scope.total_microusd)
    }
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

/// Distinguishes provider-confirmed actual spend from conservatively retained
/// reservations when an attempt fails, is interrupted, or is cancelled after
/// HTTP dispatch without an authoritative final usage report.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CostKind {
    Confirmed,
    #[default]
    Conservative,
}

impl CostKind {
    fn read(value: &str) -> Result<Self, Failure> {
        match value {
            "confirmed" => Ok(Self::Confirmed),
            "conservative" => Ok(Self::Conservative),
            _ => Err(Failure::Storage),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Confirmed => "confirmed",
            Self::Conservative => "conservative",
        }
    }
}

/// A stored attempt. `response` is partial unless the status is complete or limited.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attempt {
    pub id: Uuid,
    pub target: Target,
    pub status: Status,
    pub approved_manifest_hash: String,
    pub reserved_microusd: u64,
    pub released_microusd: u64,
    pub actual_cost_microusd: Option<u64>,
    pub cost_kind: Option<CostKind>,
    pub response: String,
    pub usage: Option<serde_json::Value>,
    pub failure: Option<String>,
}

pub struct OcrAttempt {
    pub attempt: Attempt,
    pub draft: Option<OcrDraft>,
}

struct Approval {
    conversation: Uuid,
    hash: String,
    credential_revision: Option<Uuid>,
}

struct Active {
    conversation: Uuid,
    cancel: Arc<Cancellation>,
    debit: u64,
    consent: Option<Uuid>,
    sources: Vec<SourceRange>,
}

struct Gate {
    budget: u64,
    storage_failed: bool,
    actual_spent: u64,
    open_reserved: u64,
    manual: HashMap<Uuid, Approval>,
    grants: HashMap<Uuid, Grant>,
    active: HashMap<Uuid, Active>,
}

impl Gate {
    fn committed(&self) -> u64 {
        self.actual_spent.saturating_add(self.open_reserved)
    }

    #[cfg(test)]
    fn remaining(&self) -> u64 {
        self.budget.saturating_sub(self.committed())
    }

    /// Checks session budget admission without unchecked subtraction (R10/R11).
    /// When actual_spent already meets or exceeds `budget`, paid/remote attempts
    /// are strictly refused regardless of any later refunds on other attempts.
    fn can_admit(&self, debit: u64, is_remote: bool) -> bool {
        if self.storage_failed && is_remote {
            return false;
        }
        let committed = self.committed();
        if committed > self.budget {
            return debit == 0 && !is_remote;
        }
        if (debit > 0 || is_remote) && self.actual_spent >= self.budget {
            return false;
        }
        committed
            .checked_add(debit)
            .is_some_and(|next| next <= self.budget)
    }
}

struct Authorization {
    approval: &'static str,
    proof: serde_json::Value,
    consent: Option<Uuid>,
}

enum DbHandle<'db> {
    Borrowed(&'db Mutex<Connection>),
    Owned(Arc<Mutex<Connection>>),
}

impl DbHandle<'_> {
    fn as_ref(&self) -> &Mutex<Connection> {
        match self {
            Self::Borrowed(db) => db,
            Self::Owned(db) => db,
        }
    }

    fn lock(&self) -> std::sync::LockResult<std::sync::MutexGuard<'_, Connection>> {
        self.as_ref().lock()
    }
}

/// One gate per active profile session.
///
/// Lock order: `gate`, then `db`. The ledger in SQLite is the durable record of
/// every approved budget and reservation; the in-memory gate serializes them.
pub struct Chat<'db, P: Provider = DeterministicProvider> {
    db: DbHandle<'db>,
    provider: P,
    allow_remote: bool,
    credentials: Option<Arc<dyn CredentialGate>>,
    session: Uuid,
    gate: Mutex<Gate>,
}

impl<'db> Chat<'db, DeterministicProvider> {
    /// Opens a local-only budget session backed by the deterministic adapter.
    pub fn new(
        db: &'db Mutex<Connection>,
        provider: DeterministicProvider,
        budget_microusd: u64,
    ) -> Result<Self, Failure> {
        Self::open(
            DbHandle::Borrowed(db),
            provider,
            false,
            None,
            budget_microusd,
        )
    }
}

impl<'db> Chat<'db, ProviderRegistry> {
    /// Opens a multi-provider session routed by full `Target` with mandatory
    /// native credential resolution for every remote model. Kept `pub(in crate::ai)`
    /// so `CredentialGate` never leaks outside the native AI trust boundary.
    #[allow(dead_code, reason = "wired by desktop chat/OCR commands after O03")]
    pub(in crate::ai) fn with_registry(
        db: &'db Mutex<Connection>,
        registry: ProviderRegistry,
        credentials: Arc<dyn CredentialGate>,
        budget_microusd: u64,
    ) -> Result<Self, Failure> {
        Self::open(
            DbHandle::Borrowed(db),
            registry,
            true,
            Some(credentials),
            budget_microusd,
        )
    }
}

impl Chat<'static, ProviderRegistry> {
    /// One shared paid OCR session per native application process.
    pub(in crate::ai) fn with_remote_registry_owned(
        db: Arc<Mutex<Connection>>,
        registry: ProviderRegistry,
        credentials: Arc<dyn CredentialGate>,
        budget_microusd: u64,
    ) -> Result<Self, Failure> {
        Self::open(
            DbHandle::Owned(db),
            registry,
            true,
            Some(credentials),
            budget_microusd,
        )
    }

    /// Opens a strictly local-only (0 USD, `allow_remote = false`, no credentials)
    /// multi-provider session owning its SQLite WAL connection for native local
    /// Ollama OCR IPC commands.
    pub(in crate::ai) fn with_local_registry_owned(
        db: Arc<Mutex<Connection>>,
        registry: ProviderRegistry,
    ) -> Result<Self, Failure> {
        Self::open(DbHandle::Owned(db), registry, false, None, 0)
    }
}

impl<'db, P: Provider> Chat<'db, P> {
    fn open(
        db: DbHandle<'db>,
        provider: P,
        allow_remote: bool,
        credentials: Option<Arc<dyn CredentialGate>>,
        budget_microusd: u64,
    ) -> Result<Self, Failure> {
        let session = Uuid::new_v4();
        db.lock().map_err(|_| Failure::Storage)?.execute(
            "INSERT INTO ai_sessions (id, budget) VALUES (?1, ?2)",
            params![session.to_string(), to_sql(budget_microusd)?],
        )?;
        Ok(Self {
            db,
            provider,
            allow_remote,
            credentials,
            session,
            gate: Mutex::new(Gate {
                budget: budget_microusd,
                storage_failed: false,
                actual_spent: 0,
                open_reserved: 0,
                manual: HashMap::new(),
                grants: HashMap::new(),
                active: HashMap::new(),
            }),
        })
    }

    #[cfg(test)]
    pub(crate) fn with_provider(
        db: &'db Mutex<Connection>,
        provider: P,
        budget_microusd: u64,
    ) -> Result<Self, Failure> {
        Self::open(
            DbHandle::Borrowed(db),
            provider,
            false,
            None,
            budget_microusd,
        )
    }

    #[allow(dead_code, reason = "wired with the chat commands of T26")]
    pub(in crate::ai) fn with_credentials(mut self, credentials: Arc<dyn CredentialGate>) -> Self {
        self.credentials = Some(credentials);
        self
    }

    pub(in crate::ai) fn remaining_budget(&self) -> Result<u64, Failure> {
        let gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        Ok(if gate.storage_failed {
            0
        } else {
            gate.budget.saturating_sub(gate.committed())
        })
    }

    pub fn create_conversation(&self) -> Result<Uuid, Failure> {
        let id = Uuid::new_v4();
        self.db.lock().map_err(|_| Failure::Storage)?.execute(
            "INSERT INTO ai_conversations (id) VALUES (?1)",
            [id.to_string()],
        )?;
        Ok(id)
    }

    fn model(&self, target: &Target) -> Result<&ModelSpec, Failure> {
        let spec = self
            .provider
            .models()
            .iter()
            .find(|model| {
                model.provider_id == target.provider
                    && model.recipient_id == target.recipient
                    && model.model_id == target.model
            })
            .ok_or(Failure::InvalidInput)?;
        if spec.execution == Execution::Remote && (!self.allow_remote || !spec.requires_credential)
        {
            return Err(Failure::InvalidInput);
        }
        Ok(spec)
    }

    fn unique_target(&self, model_id: &str) -> Result<Target, Failure> {
        let mut matches = self.provider.models().iter().filter(|model| {
            model.model_id == model_id
                && (model.execution == Execution::Local
                    || (self.allow_remote && model.requires_credential))
        });
        let first = matches.next().ok_or(Failure::InvalidInput)?;
        if matches.next().is_some() {
            return Err(Failure::InvalidInput);
        }
        Ok(Target {
            provider: first.provider_id.clone(),
            recipient: first.recipient_id.clone(),
            model: first.model_id.clone(),
        })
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
        let target = self.unique_target(model_id)?;
        self.prepare_target(
            conversation,
            &target,
            question,
            selection,
            history,
            output_cap,
        )
    }

    /// Prepares a chat manifest for an explicit `(provider, recipient, model)` target.
    pub fn prepare_target(
        &self,
        conversation: Uuid,
        target: &Target,
        question: String,
        selection: Vec<SourceRange>,
        history: &[Uuid],
        output_cap: u32,
    ) -> Result<Prepared, Failure> {
        let model = self.model(target)?;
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
        manifest.model_version = model.model_version.clone();
        manifest.input_tokens_estimate = estimate.input_tokens;
        manifest.cost_estimate_microusd = estimate.cost_estimate;
        manifest.reserved_microusd = estimate.budget_debit.ok_or(Failure::Budget)?;
        to_sql(manifest.reserved_microusd).map_err(|_| Failure::Budget)?;
        manifest.price_version = estimate.price_version;
        manifest.seal(self.session)
    }

    /// Prepares an OCR attempt bound to exact image bytes. Raw image bytes stay
    /// in memory and are never stored in `ai_attempts`; only the SHA-256 and
    /// dimensions are recorded in the manifest.
    pub fn prepare_ocr(
        &self,
        conversation: Uuid,
        model_id: &str,
        image: Image,
        output_cap: u32,
    ) -> Result<PreparedOcr, Failure> {
        let target = self.unique_target(model_id)?;
        self.prepare_ocr_target(conversation, &target, image, output_cap)
    }

    /// Prepares an OCR attempt for an explicit `(provider, recipient, model)` target.
    pub fn prepare_ocr_target(
        &self,
        conversation: Uuid,
        target: &Target,
        image: Image,
        output_cap: u32,
    ) -> Result<PreparedOcr, Failure> {
        if output_cap == 0 || output_cap > 6_144 {
            return Err(Failure::InvalidInput);
        }
        let model = self.model(target)?;
        {
            let db = self.db.lock().map_err(|_| Failure::Storage)?;
            let exists: bool = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM ai_conversations WHERE id = ?1)",
                [conversation.to_string()],
                |row| row.get(0),
            )?;
            if !exists {
                return Err(Failure::NotFound);
            }
        }
        let attempt = Uuid::new_v4();
        let target = Target {
            provider: model.provider_id.clone(),
            recipient: model.recipient_id.clone(),
            model: model.model_id.clone(),
        };
        let request = Request {
            attempt_id: attempt.to_string(),
            provider_id: target.provider.clone(),
            recipient_id: target.recipient.clone(),
            model_id: target.model.clone(),
            output_cap,
            input: Input::Transcribe {
                image: image.clone(),
            },
        };
        let estimate = self
            .provider
            .estimate(&request)
            .map_err(Failure::Provider)?;
        if estimate.currency.as_deref() != Some("USD") {
            return Err(Failure::Budget);
        }
        let reserved_microusd = estimate.budget_debit.ok_or(Failure::Budget)?;
        to_sql(reserved_microusd).map_err(|_| Failure::Budget)?;
        let (width, height) = image.dimensions();
        let manifest = OcrManifest {
            attempt,
            conversation,
            target,
            model_version: model.model_version.clone(),
            policy_version: request.system_policy().version().into(),
            schema_version: ocr::SCHEMA_VERSION.into(),
            request_version: (model.execution == Execution::Remote)
                .then(|| ocr::CLOUD_REQUEST_VERSION.into()),
            image_sha256: image.sha256().to_owned(),
            media_type: image.media_type().as_str().into(),
            width,
            height,
            byte_length: image.bytes().len(),
            output_cap,
            input_tokens_estimate: estimate.input_tokens,
            image_units_estimate: estimate.image_units,
            cost_estimate_microusd: estimate.cost_estimate,
            reserved_microusd,
            price_version: estimate.price_version,
        };
        manifest.seal(self.session, image)
    }

    /// OCR always requires explicit one-shot manual approval (O02), bound to the
    /// manifest hash and current credential revision when applicable.
    pub fn approve_ocr(&self, prepared: &PreparedOcr) -> Result<Uuid, Failure> {
        let credential_revision = self
            .credential_for(&prepared.manifest.target)?
            .map(|c| c.revision().id());
        self.approve_hash(
            prepared.session,
            &prepared.cancel,
            prepared.manifest.attempt,
            prepared.manifest.conversation,
            &prepared.hash,
            credential_revision,
        )
    }

    pub fn cancel_ocr(&self, prepared: &PreparedOcr) -> Result<(), Failure> {
        if prepared.session != self.session {
            return Err(Failure::Unapproved);
        }
        let mut gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        prepared.cancel.cancel();
        gate.manual
            .retain(|_, approval| approval.hash != prepared.hash);
        Ok(())
    }

    /// Dispatches an OCR attempt under manual approval only (O02). Conversation
    /// consent never covers images or OCR.
    pub fn send_ocr(&self, prepared: &PreparedOcr, approval: Uuid) -> Result<OcrAttempt, Failure> {
        self.precheck_ocr(prepared, approval)?;
        let credential = self.credential_for(&prepared.manifest.target)?;
        let cancel = self.admit_ocr(prepared, approval, credential.as_ref())?;
        self.execute_ocr(prepared, &cancel, credential)
    }

    pub fn approve(&self, prepared: &Prepared) -> Result<Uuid, Failure> {
        let credential_revision = self
            .credential_for(&prepared.manifest.target)?
            .map(|c| c.revision().id());
        self.approve_hash(
            prepared.session,
            &prepared.cancel,
            prepared.manifest.attempt,
            prepared.manifest.conversation,
            &prepared.hash,
            credential_revision,
        )
    }

    fn approve_hash(
        &self,
        session: Uuid,
        cancel: &Cancellation,
        attempt: Uuid,
        conversation: Uuid,
        hash: &str,
        credential_revision: Option<Uuid>,
    ) -> Result<Uuid, Failure> {
        if session != self.session {
            return Err(Failure::Unapproved);
        }
        let mut gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        if let Some((id, existing)) = gate
            .manual
            .iter()
            .find(|(_, approval)| approval.hash == hash)
        {
            if existing.credential_revision == credential_revision {
                return Ok(*id);
            }
            return Err(Failure::Unapproved);
        }
        let db = self.db.lock().map_err(|_| Failure::Storage)?;
        if already_admitted(&db, attempt)? {
            return Err(Failure::Duplicate);
        }
        if gate.manual.len() >= MAX_PENDING_APPROVALS {
            return Err(Failure::Busy);
        }
        let id = Uuid::new_v4();
        gate.manual.insert(
            id,
            Approval {
                conversation,
                hash: hash.to_owned(),
                credential_revision,
            },
        );
        Ok(id)
    }

    /// The caller explicitly replaces any previous consent for this conversation.
    /// The scope, credential revision (for keyed models) and both limits are
    /// durable before the consent can be used.
    pub fn allow_conversation(&self, scope: Consent) -> Result<Uuid, Failure> {
        if !valid_sources(&scope.sources) || scope.per_attempt_microusd > scope.total_microusd {
            return Err(Failure::InvalidInput);
        }
        self.model(&scope.target)?;
        let credential_revision = self
            .credential_for(&scope.target)?
            .map(|credential| credential.revision().id());
        let per_attempt = to_sql(scope.per_attempt_microusd)?;
        let total = to_sql(scope.total_microusd)?;
        let target = serde_json::to_string(&scope.target).map_err(|_| Failure::Storage)?;
        let sources = serde_json::to_string(&scope.sources).map_err(|_| Failure::Storage)?;
        let mut gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        if !gate.grants.contains_key(&scope.conversation) && gate.grants.len() >= MAX_CONSENTS {
            return Err(Failure::Busy);
        }
        let id = Uuid::new_v4();
        {
            let mut db = self.db.lock().map_err(|_| Failure::Storage)?;
            let tx = db.transaction()?;
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM ai_conversations WHERE id = ?1)",
                [scope.conversation.to_string()],
                |row| row.get(0),
            )?;
            if !exists {
                return Err(Failure::NotFound);
            }
            end_consents(&tx, scope.conversation, "replaced")?;
            tx.execute(
                "INSERT INTO ai_consents (id, conversation_id, session_id, target,
                     credential_revision, authorized_sources, effective_sources, per_attempt, total)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8)",
                params![
                    id.to_string(),
                    scope.conversation.to_string(),
                    self.session.to_string(),
                    target,
                    credential_revision.map(|rev| rev.to_string()),
                    sources,
                    per_attempt,
                    total
                ],
            )?;
            tx.commit()?;
        }
        gate.revoke(scope.conversation);
        gate.grants.insert(
            scope.conversation,
            Grant {
                id,
                credential_revision,
                authorized_sources: scope.sources.clone(),
                scope,
                actual_spent: 0,
                open_reserved: 0,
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
        if !valid_sources(&sources) {
            return Err(Failure::InvalidInput);
        }
        let json = serde_json::to_string(&sources).map_err(|_| Failure::Storage)?;
        let mut gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        let grant = gate
            .grants
            .get(&conversation)
            .filter(|grant| grant.id == consent)
            .ok_or(Failure::Unapproved)?;
        if sources
            .iter()
            .any(|range| !grant.scope.sources.iter().any(|old| old.contains(range)))
        {
            return Err(Failure::Unapproved);
        }
        // Stop broader work running under this consent first; a storage failure
        // must not leave it running, while unrelated manual/OCR attempts continue.
        for active in gate
            .active
            .values()
            .filter(|active| active.conversation == conversation && active.consent == Some(consent))
        {
            if active
                .sources
                .iter()
                .any(|need| !sources.iter().any(|allowed| allowed.contains(need)))
            {
                active.cancel.cancel();
            }
        }
        let stored = self.db.lock().ok().and_then(|db| {
            db.execute(
                "UPDATE ai_consents SET effective_sources = ?1 WHERE id = ?2 AND ended_at IS NULL",
                params![json, consent.to_string()],
            )
            .ok()
        });
        if stored != Some(1) {
            // Without a durable narrower scope the consent cannot stay usable.
            gate.revoke(conversation);
            let _ = self.end_stored_consents(conversation, "revoked");
            return Err(Failure::Storage);
        }
        gate.grants
            .get_mut(&conversation)
            .expect("grant under gate")
            .scope
            .sources = sources;
        Ok(())
    }

    /// Revoke pending sends, end conversation consent, and cancel active streams.
    /// Holds `gate` across the SQLite update so concurrent `allow_conversation`
    /// cannot interleave and have its fresh consent closed by a stale revoke.
    pub fn revoke(&self, conversation: Uuid) -> Result<(), Failure> {
        let mut gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        gate.revoke(conversation);
        self.end_stored_consents(conversation, "revoked")
    }

    fn end_stored_consents(&self, conversation: Uuid, reason: &str) -> Result<(), Failure> {
        let db = self.db.lock().map_err(|_| Failure::Storage)?;
        end_consents(&db, conversation, reason)?;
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

    /// Reads the credential only for an otherwise admissible attempt, then admits
    /// it with that exact snapshot. A store failure leaves no attempt or reservation.
    pub fn send(&self, prepared: &Prepared, mode: Mode) -> Result<Attempt, Failure> {
        self.precheck(prepared, mode)?;
        let credential = self.credential_for(&prepared.manifest.target)?;
        let cancel = self.admit(prepared, mode, credential.as_ref())?;
        self.execute(prepared, &cancel, credential)
    }

    fn credential_for(&self, target: &Target) -> Result<Option<Credential>, Failure> {
        if !self.model(target)?.requires_credential {
            return Ok(None);
        }
        let scope = CredentialScope::new(&target.provider, &target.recipient)
            .map_err(Failure::Credential)?;
        let gate = self
            .credentials
            .as_ref()
            .ok_or(Failure::Credential(CredentialError::Unavailable))?;
        gate.credential(&scope)
            .map(Some)
            .map_err(Failure::Credential)
    }

    fn execute(
        &self,
        prepared: &Prepared,
        cancel: &Cancellation,
        credential: Option<Credential>,
    ) -> Result<Attempt, Failure> {
        let id = prepared.manifest.attempt;
        let mut guard = ActiveGuard::new(&self.gate, self.db.as_ref(), id);
        match self.stream(prepared, cancel, credential, &mut guard) {
            Ok(settlement) => {
                let mut gate = self.gate.lock().map_err(|_| Failure::Storage)?;
                if let Some(active) = gate.active.remove(&id) {
                    apply_gate_settlement(&mut gate, &active, settlement);
                }
                guard.disarm();
                drop(gate);
                self.attempt(prepared.manifest.conversation, id)
            }
            Err(error) => {
                // Keep the reservation intact and let ActiveGuard release the
                // active slot and mark any still-running row interrupted.
                guard.set_failure("storage");
                drop(guard);
                Err(error)
            }
        }
    }

    pub fn attempt(&self, conversation: Uuid, id: Uuid) -> Result<Attempt, Failure> {
        let db = self.db.lock().map_err(|_| Failure::Storage)?;
        let row = db
            .query_row(
                "SELECT status, manifest, manifest_hash, reserved, released, actual_cost, cost_kind, response, usage, failure
                 FROM ai_attempts WHERE id = ?1 AND conversation_id = ?2",
                params![id.to_string(), conversation.to_string()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, Option<i64>>(5)?,
                        row.get::<_, Option<String>>(6)?,
                        row.get(7)?,
                        row.get::<_, Option<String>>(8)?,
                        row.get(9)?,
                    ))
                },
            )
            .optional()?;
        let (
            status,
            manifest,
            hash,
            reserved,
            released,
            actual_cost,
            cost_kind,
            response,
            usage,
            failure,
        ) = row.ok_or(Failure::NotFound)?;
        let target = context::read_target(&manifest, &hash)?;
        let usage = usage
            .map(|json| serde_json::from_str(&json))
            .transpose()
            .map_err(|_| Failure::Storage)?;
        let actual_cost_microusd = actual_cost
            .map(u64::try_from)
            .transpose()
            .map_err(|_| Failure::Storage)?;
        let cost_kind = cost_kind.as_deref().map(CostKind::read).transpose()?;
        Ok(Attempt {
            id,
            target,
            status: Status::read(&status)?,
            approved_manifest_hash: hash,
            reserved_microusd: u64::try_from(reserved).map_err(|_| Failure::Storage)?,
            released_microusd: u64::try_from(released).map_err(|_| Failure::Storage)?,
            actual_cost_microusd,
            cost_kind,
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

    pub fn approved_ocr_manifest(
        &self,
        conversation: Uuid,
        attempt: Uuid,
    ) -> Result<OcrManifest, Failure> {
        let db = self.db.lock().map_err(|_| Failure::Storage)?;
        let row: Option<(String, String)> = db.query_row(
            "SELECT manifest, manifest_hash FROM ai_attempts WHERE id = ?1 AND conversation_id = ?2",
            params![attempt.to_string(), conversation.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?;
        let (json, hash) = row.ok_or(Failure::NotFound)?;
        if context::read_target(&json, &hash).is_err() {
            return Err(Failure::Storage);
        }
        serde_json::from_str(&json).map_err(|_| Failure::Storage)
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

    /// The same checks as admission, without reserving anything.
    fn precheck(&self, prepared: &Prepared, mode: Mode) -> Result<(), Failure> {
        self.check_session(prepared)?;
        let gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        if prepared.cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        {
            let db = self.db.lock().map_err(|_| Failure::Storage)?;
            if already_admitted(&db, prepared.manifest.attempt)? {
                return Err(Failure::Duplicate);
            }
        }
        let is_remote = self.model(&prepared.manifest.target)?.execution == Execution::Remote;
        self.authorize(&gate, prepared, mode, None, is_remote)?;
        if !gate.can_admit(prepared.manifest.reserved_microusd, is_remote) {
            return Err(Failure::Budget);
        }
        if gate.active.len() >= MAX_ACTIVE {
            return Err(Failure::Busy);
        }
        Ok(())
    }

    fn precheck_ocr(&self, prepared: &PreparedOcr, approval: Uuid) -> Result<(), Failure> {
        if prepared.session != self.session {
            return Err(Failure::Unapproved);
        }
        let gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        if prepared.cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        {
            let db = self.db.lock().map_err(|_| Failure::Storage)?;
            if already_admitted(&db, prepared.manifest.attempt)? {
                return Err(Failure::Duplicate);
            }
        }
        if !gate
            .manual
            .get(&approval)
            .is_some_and(|entry| entry.hash == prepared.hash)
        {
            return Err(Failure::Unapproved);
        }
        let is_remote = self.model(&prepared.manifest.target)?.execution == Execution::Remote;
        if !gate.can_admit(prepared.manifest.reserved_microusd, is_remote) {
            return Err(Failure::Budget);
        }
        if gate.active.len() >= MAX_ACTIVE {
            return Err(Failure::Busy);
        }
        Ok(())
    }

    fn admit_ocr(
        &self,
        prepared: &PreparedOcr,
        approval: Uuid,
        credential: Option<&Credential>,
    ) -> Result<Arc<Cancellation>, Failure> {
        if prepared.session != self.session {
            return Err(Failure::Unapproved);
        }
        let manifest = &prepared.manifest;
        if self.model(&manifest.target)?.requires_credential != credential.is_some() {
            return Err(Failure::Credential(CredentialError::Missing));
        }
        let mut gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        if prepared.cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        let mut db = self.db.lock().map_err(|_| Failure::Storage)?;
        if already_admitted(&db, manifest.attempt)? {
            return Err(Failure::Duplicate);
        }
        let actual_revision = credential.map(|c| c.revision().id());
        if !gate.manual.get(&approval).is_some_and(|entry| {
            entry.hash == prepared.hash && entry.credential_revision == actual_revision
        }) {
            return Err(Failure::Unapproved);
        }
        if gate.active.len() >= MAX_ACTIVE {
            return Err(Failure::Busy);
        }
        let debit = manifest.reserved_microusd;
        let is_remote = self.model(&manifest.target)?.execution == Execution::Remote;
        if !gate.can_admit(debit, is_remote) {
            return Err(Failure::Budget);
        }
        let proof = serde_json::json!({
            "mode": "manual",
            "id": approval,
            "task": "transcribe",
            "imageSha256": manifest.image_sha256,
            "sessionId": self.session.to_string(),
            "reservedMicrousd": debit,
            "credentialRevision": credential.map(|c| c.revision().id().to_string()),
        });
        let tx = db.transaction()?;
        tx.execute(
            "INSERT INTO ai_attempts (id, conversation_id, manifest, manifest_hash, approval,
                 authorization, reserved, status, session_id, consent_id)
             VALUES (?1, ?2, ?3, ?4, 'manual', ?5, ?6, 'running', ?7, NULL)",
            params![
                manifest.attempt.to_string(),
                manifest.conversation.to_string(),
                prepared.json,
                prepared.hash,
                proof.to_string(),
                to_sql(debit)?,
                self.session.to_string(),
            ],
        )?;
        let require_unexhausted: i64 = i64::from(debit > 0 || is_remote);
        if tx.execute(
            "UPDATE ai_sessions
             SET open_reserved = open_reserved + ?1,
                 debited = MIN(budget, actual_spent + open_reserved + ?1)
             WHERE id = ?2 AND ended_at IS NULL
               AND (?3 = 0 OR (actual_spent < budget AND actual_spent + open_reserved + ?1 <= budget))",
            params![to_sql(debit)?, self.session.to_string(), require_unexhausted],
        )? != 1
        {
            return Err(Failure::Budget);
        }
        tx.commit()?;
        gate.open_reserved = gate.open_reserved.saturating_add(debit);
        gate.manual.retain(|_, entry| entry.hash != prepared.hash);
        let cancel = Arc::clone(&prepared.cancel);
        gate.active.insert(
            manifest.attempt,
            Active {
                conversation: manifest.conversation,
                cancel: Arc::clone(&cancel),
                debit,
                consent: None,
                sources: Vec::new(),
            },
        );
        Ok(cancel)
    }

    fn execute_ocr(
        &self,
        prepared: &PreparedOcr,
        cancel: &Cancellation,
        credential: Option<Credential>,
    ) -> Result<OcrAttempt, Failure> {
        let id = prepared.manifest.attempt;
        let attempt_id = id.to_string();
        let mut guard = ActiveGuard::new(&self.gate, self.db.as_ref(), id);
        let mut sink = OcrSink::new(
            self.db.as_ref(),
            &attempt_id,
            &prepared.manifest.image_sha256,
            self.model(&prepared.manifest.target)?.execution == Execution::Remote,
        );
        self.provider.generate(
            &AuthorizedRequest::with_credential(prepared.to_request(), credential),
            cancel,
            &mut |event| {
                if let Err(error) = sink.record(event) {
                    sink.error = Some(error);
                    cancel.cancel();
                } else if sink.failure == Some("invalidStream") {
                    cancel.cancel();
                }
            },
        );
        let settled = sink.usage.as_ref().and_then(|usage| {
            self.provider.settle_usage(
                &prepared.manifest.target.provider,
                &prepared.manifest.target.recipient,
                &prepared.manifest.target.model,
                usage,
            )
        });
        guard.note_cost(settled.as_ref());
        match sink.finish(prepared.manifest.reserved_microusd, settled) {
            Ok((settlement, draft)) => {
                let mut gate = self.gate.lock().map_err(|_| Failure::Storage)?;
                if let Some(active) = gate.active.remove(&id) {
                    apply_gate_settlement(&mut gate, &active, settlement);
                }
                guard.disarm();
                drop(gate);
                let attempt = self.attempt(prepared.manifest.conversation, id)?;
                Ok(OcrAttempt { attempt, draft })
            }
            Err(error) => {
                guard.set_failure("storage");
                drop(guard);
                Err(error)
            }
        }
    }

    fn authorize(
        &self,
        gate: &Gate,
        prepared: &Prepared,
        mode: Mode,
        credential_revision: Option<Option<Uuid>>,
        is_remote: bool,
    ) -> Result<Authorization, Failure> {
        let manifest = &prepared.manifest;
        let debit = manifest.reserved_microusd;
        match mode {
            Mode::Manual { approval } => {
                let Some(entry) = gate
                    .manual
                    .get(&approval)
                    .filter(|entry| entry.hash == prepared.hash)
                else {
                    return Err(Failure::Unapproved);
                };
                if let Some(actual_revision) = credential_revision
                    && entry.credential_revision != actual_revision
                {
                    return Err(Failure::Unapproved);
                }
                Ok(Authorization {
                    approval: "manual",
                    proof: serde_json::json!({
                        "mode": "manual",
                        "id": approval,
                        "approvedCredentialRevision": entry.credential_revision.map(|id| id.to_string()),
                    }),
                    consent: None,
                })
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
                if let Some(actual_revision) = credential_revision
                    && grant.credential_revision != actual_revision
                {
                    return Err(Failure::Unapproved);
                }
                if !grant.can_admit(debit, is_remote) {
                    return Err(Failure::Budget);
                }
                Ok(Authorization {
                    approval: "conversation",
                    proof: serde_json::json!({ "mode": "conversation", "id": consent,
                        "authorizedSources": grant.authorized_sources,
                        "effectiveScope": grant.scope,
                        "consentCredentialRevision": grant.credential_revision.map(|id| id.to_string()),
                        "consentActualSpentBeforeMicrousd": grant.actual_spent,
                        "consentOpenReservedBeforeMicrousd": grant.open_reserved }),
                    consent: Some(consent),
                })
            }
        }
    }

    fn admit(
        &self,
        prepared: &Prepared,
        mode: Mode,
        credential: Option<&Credential>,
    ) -> Result<Arc<Cancellation>, Failure> {
        self.check_session(prepared)?;
        let manifest = &prepared.manifest;
        let model = self.model(&manifest.target)?;
        if model.requires_credential != credential.is_some() {
            return Err(Failure::Credential(CredentialError::Missing));
        }
        let is_remote = model.execution == Execution::Remote;
        let mut gate = self.gate.lock().map_err(|_| Failure::Storage)?;
        if prepared.cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        let mut db = self.db.lock().map_err(|_| Failure::Storage)?;
        if already_admitted(&db, manifest.attempt)? {
            return Err(Failure::Duplicate);
        }
        let credential_revision = credential.map(|credential| credential.revision().id());
        let Authorization {
            approval,
            mut proof,
            consent,
        } = self.authorize(&gate, prepared, mode, Some(credential_revision), is_remote)?;
        if gate.active.len() >= MAX_ACTIVE {
            return Err(Failure::Busy);
        }
        let debit = manifest.reserved_microusd;
        if !gate.can_admit(debit, is_remote) {
            return Err(Failure::Budget);
        }
        proof["sessionId"] = self.session.to_string().into();
        proof["reservedMicrousd"] = debit.into();
        proof["credentialRevision"] = credential
            .map(|credential| credential.revision().id().to_string())
            .into();
        // One transaction records the attempt, its proof and both ledger debits
        // before any adapter call. A failed condition rolls everything back.
        let tx = db.transaction()?;
        // A source may have moved to trash while approval was pending.
        for slice in &manifest.evidence {
            context::source_text(&tx, &slice.range.source)?;
        }
        tx.execute(
            "INSERT INTO ai_attempts (id, conversation_id, manifest, manifest_hash, approval,
                 authorization, reserved, status, session_id, consent_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'running', ?8, ?9)",
            params![
                manifest.attempt.to_string(),
                manifest.conversation.to_string(),
                prepared.json,
                prepared.hash,
                approval,
                proof.to_string(),
                to_sql(debit)?,
                self.session.to_string(),
                consent.map(|id| id.to_string()),
            ],
        )?;
        let require_unexhausted: i64 = i64::from(debit > 0 || is_remote);
        if tx.execute(
            "UPDATE ai_sessions
             SET open_reserved = open_reserved + ?1,
                 debited = MIN(budget, actual_spent + open_reserved + ?1)
             WHERE id = ?2 AND ended_at IS NULL
               AND (?3 = 0 OR (actual_spent < budget AND actual_spent + open_reserved + ?1 <= budget))",
            params![to_sql(debit)?, self.session.to_string(), require_unexhausted],
        )? != 1
        {
            return Err(Failure::Budget);
        }
        if let Some(consent) = consent
            && tx.execute(
                "UPDATE ai_consents
                 SET open_reserved = open_reserved + ?1,
                     debited = MIN(total, actual_spent + open_reserved + ?1)
                 WHERE id = ?2 AND conversation_id = ?3 AND ended_at IS NULL
                   AND per_attempt >= ?1
                   AND (?4 = 0 OR (actual_spent < total AND actual_spent + open_reserved + ?1 <= total))",
                params![
                    to_sql(debit)?,
                    consent.to_string(),
                    manifest.conversation.to_string(),
                    require_unexhausted,
                ],
            )? != 1
        {
            return Err(Failure::Budget);
        }
        tx.commit()?;
        gate.open_reserved = gate.open_reserved.saturating_add(debit);
        gate.manual.retain(|_, entry| entry.hash != prepared.hash);
        if let Some(consent) = consent {
            let grant = gate
                .grants
                .get_mut(&manifest.conversation)
                .filter(|grant| grant.id == consent)
                .expect("grant under gate");
            grant.open_reserved = grant.open_reserved.saturating_add(debit);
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

    fn stream(
        &self,
        prepared: &Prepared,
        cancel: &Cancellation,
        credential: Option<Credential>,
        guard: &mut ActiveGuard<'_>,
    ) -> Result<BudgetSettlement, Failure> {
        let attempt = prepared.manifest.attempt.to_string();
        let mut sink = Sink::new(self.db.as_ref(), &attempt);
        self.provider.generate(
            &AuthorizedRequest::with_credential(prepared.manifest.to_request(), credential),
            cancel,
            &mut |event| {
                if let Err(error) = sink.record(event) {
                    sink.error = Some(error);
                    cancel.cancel();
                } else if sink.failure == Some("invalidStream") {
                    cancel.cancel();
                }
            },
        );
        let settled = sink.usage.as_ref().and_then(|usage| {
            self.provider.settle_usage(
                &prepared.manifest.target.provider,
                &prepared.manifest.target.recipient,
                &prepared.manifest.target.model,
                usage,
            )
        });
        guard.note_cost(settled.as_ref());
        sink.finish(prepared.manifest.reserved_microusd, settled)
    }
}

fn to_sql(amount: u64) -> Result<i64, Failure> {
    i64::try_from(amount).map_err(|_| Failure::InvalidInput)
}

fn valid_sources(sources: &[SourceRange]) -> bool {
    sources.len() <= MAX_SCOPE_SOURCES && sources.iter().all(|range| range.start < range.end)
}

fn end_consents(db: &Connection, conversation: Uuid, reason: &str) -> rusqlite::Result<usize> {
    db.execute(
        &format!(
            "UPDATE ai_consents SET ended_at = {NOW}, end_reason = ?2
             WHERE conversation_id = ?1 AND ended_at IS NULL"
        ),
        params![conversation.to_string(), reason],
    )
}

fn already_admitted(db: &Connection, attempt: Uuid) -> Result<bool, Failure> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM ai_attempts WHERE id = ?1)",
        [attempt.to_string()],
        |row| row.get(0),
    )?)
}

/// Atomically closes one open reservation (`reserved`) and records its exact
/// durable `committed_cost` (which may be 0 on pre-start cancel, < reserved on
/// surplus refund, == reserved on uncertain/failed attempt, or > reserved on
/// authoritative overrun) in both session and consent ledgers (R10/R11).
fn settle_ledger(
    tx: &Transaction<'_>,
    attempt: &str,
    reserved: i64,
    committed_cost: i64,
    cost_kind: CostKind,
) -> rusqlite::Result<()> {
    let (confirmed_delta, conservative_delta) = match cost_kind {
        CostKind::Confirmed => (committed_cost, 0),
        CostKind::Conservative => (0, committed_cost),
    };
    tx.execute(
        "UPDATE ai_sessions
         SET actual_spent = actual_spent + ?2,
             confirmed_spent = confirmed_spent + ?3,
             conservative_spent = conservative_spent + ?4,
             open_reserved = MAX(0, open_reserved - ?1),
             debited = MIN(budget, actual_spent + ?2 + MAX(0, open_reserved - ?1))
         WHERE id = (SELECT session_id FROM ai_attempts WHERE id = ?5)",
        params![
            reserved,
            committed_cost,
            confirmed_delta,
            conservative_delta,
            attempt
        ],
    )?;
    tx.execute(
        "UPDATE ai_consents
         SET actual_spent = actual_spent + ?2,
             confirmed_spent = confirmed_spent + ?3,
             conservative_spent = conservative_spent + ?4,
             open_reserved = MAX(0, open_reserved - ?1),
             debited = MIN(total, actual_spent + ?2 + MAX(0, open_reserved - ?1))
         WHERE id = (SELECT consent_id FROM ai_attempts WHERE id = ?5)",
        params![
            reserved,
            committed_cost,
            confirmed_delta,
            conservative_delta,
            attempt
        ],
    )?;
    Ok(())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct BudgetSettlement {
    released: u64,
    committed_cost: u64,
    cost_kind: CostKind,
}

fn apply_gate_settlement(gate: &mut Gate, active: &Active, settlement: BudgetSettlement) {
    gate.open_reserved = gate.open_reserved.saturating_sub(active.debit);
    gate.actual_spent = gate.actual_spent.saturating_add(settlement.committed_cost);
    if let Some(grant) = gate
        .grants
        .get_mut(&active.conversation)
        .filter(|grant| Some(grant.id) == active.consent)
    {
        grant.open_reserved = grant.open_reserved.saturating_sub(active.debit);
        grant.actual_spent = grant.actual_spent.saturating_add(settlement.committed_cost);
    }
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

/// Cleans up `gate.active` and marks an unfinished attempt interrupted if a
/// provider adapter unwinds via panic or final SQLite persistence fails.
/// Never releases budget reservations.
struct ActiveGuard<'a> {
    gate: &'a Mutex<Gate>,
    db: &'a Mutex<Connection>,
    attempt: Uuid,
    failure: &'static str,
    armed: bool,
    known_cost: u64,
}

impl<'a> ActiveGuard<'a> {
    fn new(gate: &'a Mutex<Gate>, db: &'a Mutex<Connection>, attempt: Uuid) -> Self {
        Self {
            gate,
            db,
            attempt,
            failure: "internalError",
            armed: true,
            known_cost: 0,
        }
    }

    fn set_failure(&mut self, failure: &'static str) {
        self.failure = failure;
    }

    fn note_cost(&mut self, reported: Option<&super::provider::ReportedCost>) {
        self.known_cost = reported.map_or(0, |cost| cost.microusd);
    }

    fn disarm(mut self) {
        self.armed = false;
    }
}

impl Drop for ActiveGuard<'_> {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        if let Ok(mut gate) = self.gate.lock()
            && let Some(active) = gate.active.remove(&self.attempt)
        {
            gate.storage_failed = true;
            apply_gate_settlement(
                &mut gate,
                &active,
                BudgetSettlement {
                    released: 0,
                    committed_cost: active.debit.max(self.known_cost),
                    cost_kind: CostKind::Conservative,
                },
            );
        }
        mark_interrupted(
            self.db,
            &self.attempt.to_string(),
            self.failure,
            self.known_cost,
        );
    }
}

fn mark_interrupted(db: &Mutex<Connection>, attempt: &str, failure: &str, known_cost: u64) {
    if let Ok(mut db) = db.lock()
        && let Ok(tx) = db.transaction()
    {
        let reserved: Option<i64> = tx
            .query_row(
                "SELECT reserved FROM ai_attempts WHERE id = ?1 AND status = 'running'",
                [attempt],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten();
        if let Some(reserved) = reserved
            && let Ok(committed) = to_sql(known_cost.max(reserved as u64))
            && tx
                .execute(
                    "UPDATE ai_attempts
                     SET status = 'interrupted', failure = ?1,
                         actual_cost = ?3,
                         cost_kind = COALESCE(cost_kind, 'conservative')
                     WHERE id = ?2 AND status = 'running'",
                    params![failure, attempt, committed],
                )
                .ok()
                == Some(1)
            && settle_ledger(&tx, attempt, reserved, committed, CostKind::Conservative).is_ok()
        {
            let _ = tx.commit();
        }
    }
}

struct Sink<'a> {
    db: &'a Mutex<Connection>,
    attempt: &'a str,
    bytes: usize,
    started: bool,
    sequence: Option<u32>,
    usage: Option<Usage>,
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
            usage: None,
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
                self.started = true;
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
                self.usage = Some(usage);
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
            Event::OcrDraft(_) | Event::OcrRaw(_) => {
                self.status = Some(Status::Failed);
                self.failure = Some("invalidStream");
            }
        }
        Ok(())
    }

    /// Settles the final reservation:
    /// - full `reserved` refund only when cancelled before HTTP/adapter start,
    /// - surplus `reserved - actual` refund only on `Complete`/`Limited` with an
    ///   authoritative final usage report,
    /// - additional `actual - reserved` overrun debit whenever authoritative
    ///   reported usage exceeds the reservation (even if it exhausts budget),
    /// - zero refund on any failure, interruption or uncertain usage.
    fn finish(
        self,
        reserved: u64,
        settled_microusd: Option<super::provider::ReportedCost>,
    ) -> Result<BudgetSettlement, Failure> {
        if let Some(error) = self.error {
            return Err(error);
        }
        let status = self.status.unwrap_or(Status::Failed);
        let failure = if self.status.is_none() {
            Some("incompleteStream")
        } else {
            self.failure
        };
        let settlement = compute_settlement(
            status,
            self.started || self.bytes > 0,
            reserved,
            settled_microusd,
        );
        let reserved_sql = to_sql(reserved)?;
        let released_sql = to_sql(settlement.released)?;
        let committed_sql = to_sql(settlement.committed_cost)?;
        let outcome: Result<BudgetSettlement, Failure> = (|| {
            let mut db = self.db.lock().map_err(|_| Failure::Storage)?;
            let tx = db.transaction()?;
            let changed = tx.execute(
                "UPDATE ai_attempts SET status = ?1, failure = ?2,
                 released = CASE WHEN ?3 > 0 THEN ?3 ELSE released END,
                 actual_cost = ?4, cost_kind = ?5
                 WHERE id = ?6 AND status = 'running'",
                params![
                    status.as_str(),
                    failure,
                    released_sql,
                    committed_sql,
                    settlement.cost_kind.as_str(),
                    self.attempt
                ],
            )?;
            let applied = if changed == 1 {
                settle_ledger(
                    &tx,
                    self.attempt,
                    reserved_sql,
                    committed_sql,
                    settlement.cost_kind,
                )?;
                settlement
            } else {
                BudgetSettlement {
                    released: 0,
                    committed_cost: reserved,
                    cost_kind: CostKind::Conservative,
                }
            };
            tx.commit()?;
            Ok(applied)
        })();
        outcome
    }
}

fn compute_settlement(
    status: Status,
    started: bool,
    reserved: u64,
    settled_microusd: Option<super::provider::ReportedCost>,
) -> BudgetSettlement {
    if status == Status::Cancelled && !started {
        return BudgetSettlement {
            released: reserved,
            committed_cost: 0,
            cost_kind: CostKind::Confirmed,
        };
    }
    if let Some(reported) = settled_microusd {
        let actual = reported.microusd;
        if actual > reserved {
            return BudgetSettlement {
                released: 0,
                committed_cost: actual,
                cost_kind: if reported.complete {
                    CostKind::Confirmed
                } else {
                    CostKind::Conservative
                },
            };
        }
        if reported.complete && matches!(status, Status::Complete | Status::Limited) {
            return BudgetSettlement {
                released: reserved - actual,
                committed_cost: actual,
                cost_kind: CostKind::Confirmed,
            };
        }
    }
    BudgetSettlement {
        released: 0,
        committed_cost: reserved,
        cost_kind: CostKind::Conservative,
    }
}

struct OcrSink<'a> {
    db: &'a Mutex<Connection>,
    attempt: &'a str,
    expected_image_sha256: &'a str,
    remote: bool,
    raw_response: Option<String>,
    started_at: std::time::Instant,
    started: bool,
    draft: Option<OcrDraft>,
    usage: Option<Usage>,
    status: Option<Status>,
    failure: Option<&'static str>,
    error: Option<Failure>,
}

impl<'a> OcrSink<'a> {
    fn new(
        db: &'a Mutex<Connection>,
        attempt: &'a str,
        expected_image_sha256: &'a str,
        remote: bool,
    ) -> Self {
        Self {
            db,
            attempt,
            expected_image_sha256,
            remote,
            raw_response: None,
            started_at: std::time::Instant::now(),
            started: false,
            draft: None,
            usage: None,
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
            Event::OcrRaw(raw) => {
                self.started = true;
                if !self.remote
                    || self.raw_response.is_some()
                    || raw.len() > ocr::MAX_TRANSCRIPT_BYTES
                {
                    self.status = Some(Status::Failed);
                    self.failure = Some("invalidStream");
                } else {
                    self.raw_response = Some(raw);
                }
            }
            Event::OcrDraft(draft) => {
                self.started = true;
                if self.draft.is_some()
                    || draft.origin().attempt_id != self.attempt
                    || draft.origin().image_sha256 != self.expected_image_sha256
                {
                    self.draft = None;
                    self.status = Some(Status::Failed);
                    self.failure = Some("invalidStream");
                    return Ok(());
                }
                self.draft = Some(draft);
            }
            Event::Usage(usage) => {
                self.started = true;
                self.usage = Some(usage);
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
                    StopReason::OutputLimit => {
                        self.draft = None;
                        Status::Limited
                    }
                });
            }
            Event::Failed(error) => {
                self.draft = None;
                self.status = Some(Status::Failed);
                self.failure = Some(error.code());
            }
            Event::Cancelled => {
                self.draft = None;
                self.status = Some(Status::Cancelled);
            }
            Event::TextDelta { .. } => {
                self.draft = None;
                self.status = Some(Status::Failed);
                self.failure = Some("invalidStream");
            }
        }
        Ok(())
    }

    fn finish(
        self,
        reserved: u64,
        settled_microusd: Option<super::provider::ReportedCost>,
    ) -> Result<(BudgetSettlement, Option<OcrDraft>), Failure> {
        if let Some(error) = self.error {
            return Err(error);
        }
        let mut status = self.status.unwrap_or(Status::Failed);
        let mut failure = if self.status.is_none() {
            Some("incompleteStream")
        } else {
            self.failure
        };
        let mut draft = if status == Status::Complete {
            self.draft
        } else {
            None
        };
        if status == Status::Complete && draft.is_none() {
            status = Status::Failed;
            failure = Some("malformedResponse");
        }
        let rendered = draft
            .as_ref()
            .map(OcrDraft::render_latex)
            .unwrap_or_default();
        if rendered.len() > MAX_RESPONSE_BYTES {
            draft = None;
            status = Status::Failed;
            failure = Some("invalidStream");
        }
        // Preserve the original structured text alongside its editable normalization.
        // Historical local attempts retain their existing plain-LaTeX response format.
        let response = if self.remote {
            let normalized = draft.as_ref().map(OcrDraft::render_normalized_latex);
            serde_json::json!({
                "format": "ocr-structured-response-v1",
                "durationMs": self.started_at.elapsed().as_millis() as u64,
                "rawModelResponse": self.raw_response.as_deref(),
                "rawLatex": if draft.is_some() { Some(rendered) } else { None },
                "latex": normalized.as_ref().map(|value| &value.latex),
                "normalizationNotes": normalized.as_ref().map(|value| &value.applied_rules),
            })
            .to_string()
        } else if draft.is_some() {
            rendered
        } else {
            String::new()
        };
        let settlement = compute_settlement(status, self.started, reserved, settled_microusd);
        let reserved_sql = to_sql(reserved)?;
        let released_sql = to_sql(settlement.released)?;
        let committed_sql = to_sql(settlement.committed_cost)?;
        let outcome: Result<BudgetSettlement, Failure> = (|| {
            let mut db = self.db.lock().map_err(|_| Failure::Storage)?;
            let tx = db.transaction()?;
            let changed = tx.execute(
                "UPDATE ai_attempts SET status = ?1, failure = ?2, response = ?3,
                 released = CASE WHEN ?4 > 0 THEN ?4 ELSE released END,
                 actual_cost = ?5, cost_kind = ?6
                 WHERE id = ?7 AND status = 'running'",
                params![
                    status.as_str(),
                    failure,
                    response,
                    released_sql,
                    committed_sql,
                    settlement.cost_kind.as_str(),
                    self.attempt
                ],
            )?;
            let applied = if changed == 1 {
                settle_ledger(
                    &tx,
                    self.attempt,
                    reserved_sql,
                    committed_sql,
                    settlement.cost_kind,
                )?;
                settlement
            } else {
                BudgetSettlement {
                    released: 0,
                    committed_cost: reserved,
                    cost_kind: CostKind::Conservative,
                }
            };
            tx.commit()?;
            Ok(applied)
        })();
        match outcome {
            Ok(applied) => Ok((applied, draft)),
            Err(error) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests;
