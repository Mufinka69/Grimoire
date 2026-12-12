use std::{fmt, future::Future};

use uuid::Uuid;
use zeroize::Zeroizing;

const MAX_ID_BYTES: usize = 128;
const MAX_KEY_BYTES: usize = 4096;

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
#[allow(dead_code, reason = "consumed by the native remote provider adapters")]
pub(in crate::ai) struct CredentialRevision(Uuid);

/// The native adapter reads and uses the same snapshot when checking admission for a send.
#[allow(dead_code, reason = "consumed by the native remote provider adapters")]
pub(in crate::ai) struct Credential {
    revision: CredentialRevision,
    key: ApiKey,
}

#[allow(dead_code, reason = "consumed by the native remote provider adapters")]
impl Credential {
    pub(in crate::ai) fn revision(&self) -> CredentialRevision {
        self.revision
    }

    pub(in crate::ai) fn api_key(&self) -> &str {
        self.key.0.as_str()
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
pub(in crate::ai) trait CredentialReader: Send + Sync {
    fn read(
        &self,
        scope: &CredentialScope,
    ) -> impl Future<Output = Result<Credential, CredentialError>> + Send;
}

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::SystemCredentialStore;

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
