use std::{fmt, future::Future, sync::Arc};

use uuid::Uuid;
use zeroize::Zeroizing;

const MAX_ID_BYTES: usize = 128;
const MAX_KEY_BYTES: usize = 4096;

/// Native allow-list of remote provider/recipient pairs permitted to store API keys
/// via desktop IPC commands. Adding a new remote provider requires registering its
/// canonical recipient here alongside its adapter.
const CATALOG_CREDENTIAL_SCOPES: &[(&str, &str)] = &[
    ("openai", "api.openai.com"),
    ("anthropic", "api.anthropic.com"),
    ("gemini", "generativelanguage.googleapis.com"),
];

pub fn is_catalog_credential_scope(provider_id: &str, recipient_id: &str) -> bool {
    CATALOG_CREDENTIAL_SCOPES.contains(&(provider_id, recipient_id))
}

/// Construct from a configured provider and its recipient in the native catalog.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct CredentialScope {
    provider_id: String,
    recipient_id: String,
}

impl CredentialScope {
    pub fn new(provider_id: &str, recipient_id: &str) -> Result<Self, CredentialError> {
        let valid_id = |id: &str| {
            !id.is_empty()
                && id.len() <= MAX_ID_BYTES
                && id.as_bytes()[0].is_ascii_alphanumeric()
                && id.bytes().all(|byte| {
                    byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_.".contains(&byte)
                })
        };
        if !valid_id(provider_id) || !valid_id(recipient_id) {
            return Err(CredentialError::InvalidScope);
        }
        Ok(Self {
            provider_id: provider_id.to_owned(),
            recipient_id: recipient_id.to_owned(),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CredentialStatus {
    Missing,
    Configured,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CredentialError {
    InvalidScope,
    InvalidKey,
    Missing,
    Locked,
    Unavailable,
    InvalidEntry,
}

/// An owned input from the native settings operation. Keep it out of DTO responses.
pub struct ApiKey(Zeroizing<String>);

impl ApiKey {
    pub fn new(value: String) -> Result<Self, CredentialError> {
        let value = Zeroizing::new(value);
        if !valid_key(value.as_bytes()) {
            return Err(CredentialError::InvalidKey);
        }
        Ok(Self(value))
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ApiKey([redacted])")
    }
}

fn valid_key(key: &[u8]) -> bool {
    !key.is_empty() && key.len() <= MAX_KEY_BYTES && key.iter().all(u8::is_ascii_graphic)
}

/// One version of a configured credential. A replacement always creates a fresh version.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::ai) struct CredentialRevision(Uuid);

impl CredentialRevision {
    /// Not secret: recorded in the authorization proof of an attempt.
    pub(in crate::ai) fn id(self) -> Uuid {
        self.0
    }
}

/// The native adapter reads and uses the same snapshot when checking admission for a send.
pub(in crate::ai) struct Credential {
    revision: CredentialRevision,
    key: ApiKey,
}

impl Credential {
    pub(in crate::ai) fn revision(&self) -> CredentialRevision {
        self.revision
    }

    #[allow(dead_code, reason = "read by the network adapters of T27 and T28")]
    pub(in crate::ai) fn api_key(&self) -> &str {
        self.key.0.as_str()
    }
}

impl fmt::Debug for Credential {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Credential")
            .field("revision", &self.revision)
            .field("key", &self.key)
            .finish()
    }
}

pub trait CredentialStore: Send + Sync {
    fn status(
        &self,
        scope: &CredentialScope,
    ) -> impl Future<Output = Result<CredentialStatus, CredentialError>> + Send;

    fn set(
        &self,
        scope: &CredentialScope,
        key: ApiKey,
    ) -> impl Future<Output = Result<(), CredentialError>> + Send;

    fn remove(
        &self,
        scope: &CredentialScope,
    ) -> impl Future<Output = Result<(), CredentialError>> + Send;
}

#[allow(dead_code, reason = "consumed by the native remote provider adapters")]
impl<S: CredentialStore> CredentialStore for Arc<S> {
    fn status(
        &self,
        scope: &CredentialScope,
    ) -> impl Future<Output = Result<CredentialStatus, CredentialError>> + Send {
        (**self).status(scope)
    }

    fn set(
        &self,
        scope: &CredentialScope,
        key: ApiKey,
    ) -> impl Future<Output = Result<(), CredentialError>> + Send {
        (**self).set(scope, key)
    }

    fn remove(
        &self,
        scope: &CredentialScope,
    ) -> impl Future<Output = Result<(), CredentialError>> + Send {
        (**self).remove(scope)
    }
}

#[allow(dead_code, reason = "consumed by the native remote provider adapters")]
pub(in crate::ai) trait CredentialReader: Send + Sync {
    fn read(
        &self,
        scope: &CredentialScope,
    ) -> impl Future<Output = Result<Credential, CredentialError>> + Send;
}

impl<S: CredentialReader> CredentialReader for Arc<S> {
    fn read(
        &self,
        scope: &CredentialScope,
    ) -> impl Future<Output = Result<Credential, CredentialError>> + Send {
        (**self).read(scope)
    }
}

/// Synchronous access for the native job worker (dedicated OS thread outside Tokio)
/// that admits a send. A failure blocks the attempt before any reservation, record
/// or adapter call. Async callers on Tokio should use `CredentialReader` directly
/// on a shared `Arc<SystemCredentialStore>`.
pub(in crate::ai) trait CredentialGate: Send + Sync {
    fn credential(&self, scope: &CredentialScope) -> Result<Credential, CredentialError>;
}

/// Runs one store operation on a private current-thread runtime. Calling it from
/// an async task would block that runtime, so it refuses instead.
#[allow(dead_code, reason = "wired with the chat commands of T26")]
pub(in crate::ai) struct BlockingCredentials<S>(pub S);

impl<S: CredentialReader> CredentialGate for BlockingCredentials<S> {
    fn credential(&self, scope: &CredentialScope) -> Result<Credential, CredentialError> {
        if tokio::runtime::Handle::try_current().is_ok() {
            return Err(CredentialError::Unavailable);
        }
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| CredentialError::Unavailable)?
            .block_on(self.0.read(scope))
    }
}

#[cfg(test)]
pub(in crate::ai) mod memory {
    use std::{
        collections::HashMap,
        sync::{Mutex, PoisonError},
    };

    use super::*;

    /// Test double with the same encoding as the system store and an injectable outage.
    #[derive(Default)]
    pub(in crate::ai) struct MemoryCredentialStore {
        entries: Mutex<HashMap<CredentialScope, Zeroizing<Vec<u8>>>>,
        outage: Mutex<Option<CredentialError>>,
    }

    impl MemoryCredentialStore {
        pub(in crate::ai) fn fail_with(&self, error: Option<CredentialError>) {
            *self.outage.lock().unwrap_or_else(PoisonError::into_inner) = error;
        }

        fn available(&self) -> Result<(), CredentialError> {
            match *self.outage.lock().unwrap_or_else(PoisonError::into_inner) {
                Some(error) => Err(error),
                None => Ok(()),
            }
        }

        fn entries(
            &self,
        ) -> std::sync::MutexGuard<'_, HashMap<CredentialScope, Zeroizing<Vec<u8>>>> {
            self.entries.lock().unwrap_or_else(PoisonError::into_inner)
        }
    }

    impl CredentialStore for MemoryCredentialStore {
        async fn status(
            &self,
            scope: &CredentialScope,
        ) -> Result<CredentialStatus, CredentialError> {
            self.available()?;
            Ok(if self.entries().contains_key(scope) {
                CredentialStatus::Configured
            } else {
                CredentialStatus::Missing
            })
        }

        async fn set(&self, scope: &CredentialScope, key: ApiKey) -> Result<(), CredentialError> {
            self.available()?;
            self.entries().insert(scope.clone(), encoding::encode(key));
            Ok(())
        }

        async fn remove(&self, scope: &CredentialScope) -> Result<(), CredentialError> {
            self.available()?;
            self.entries().remove(scope);
            Ok(())
        }
    }

    impl CredentialReader for MemoryCredentialStore {
        async fn read(&self, scope: &CredentialScope) -> Result<Credential, CredentialError> {
            self.available()?;
            let entry = self
                .entries()
                .get(scope)
                .cloned()
                .ok_or(CredentialError::Missing)?;
            encoding::decode(entry)
        }
    }
}

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::SystemCredentialStore;

// Future Windows support (P7) plugs in behind this same port using
// `#[cfg(target_os = "windows")] mod windows;` (Windows Credential Manager).
#[cfg(not(target_os = "linux"))]
mod unsupported;
#[cfg(not(target_os = "linux"))]
pub use unsupported::SystemCredentialStore;

#[cfg(any(target_os = "linux", test))]
mod encoding {
    use super::*;

    const PREFIX: &[u8] = b"mathnotes-key\0\x01";
    const KEY_OFFSET: usize = PREFIX.len() + 16;

    pub(super) fn encode(key: ApiKey) -> Zeroizing<Vec<u8>> {
        let mut bytes = Zeroizing::new(Vec::with_capacity(KEY_OFFSET + key.0.len()));
        bytes.extend_from_slice(PREFIX);
        bytes.extend_from_slice(Uuid::new_v4().as_bytes());
        bytes.extend_from_slice(key.0.as_bytes());
        bytes
    }

    #[allow(dead_code, reason = "consumed by the native remote provider adapters")]
    pub(super) fn decode(bytes: Zeroizing<Vec<u8>>) -> Result<Credential, CredentialError> {
        let Some(payload) = bytes.strip_prefix(PREFIX) else {
            return Err(CredentialError::InvalidEntry);
        };
        let Some((revision, key)) = payload.split_first_chunk::<16>() else {
            return Err(CredentialError::InvalidEntry);
        };
        let revision = Uuid::from_bytes(*revision);
        if revision.get_version() != Some(uuid::Version::Random)
            || revision.get_variant() != uuid::Variant::RFC4122
            || !valid_key(key)
        {
            return Err(CredentialError::InvalidEntry);
        }
        let key = std::str::from_utf8(key).map_err(|_| CredentialError::InvalidEntry)?;
        Ok(Credential {
            revision: CredentialRevision(revision),
            key: ApiKey(Zeroizing::new(key.to_owned())),
        })
    }
}

#[cfg(test)]
mod tests;
