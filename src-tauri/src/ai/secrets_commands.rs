use std::fmt;

use serde::{Deserialize, Serialize};
use tauri::State;
use zeroize::{Zeroize, Zeroizing};

use super::secrets::{
    ApiKey, CredentialError, CredentialScope, CredentialStatus, CredentialStore,
    SystemCredentialStore, is_catalog_credential_scope,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ScopeInput {
    pub provider_id: String,
    pub recipient_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SetCredentialInput {
    pub provider_id: String,
    pub recipient_id: String,
    pub api_key: String,
}

impl fmt::Debug for SetCredentialInput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SetCredentialInput")
            .field("provider_id", &self.provider_id)
            .field("recipient_id", &self.recipient_id)
            .field("api_key", &"[redacted]")
            .finish()
    }
}

impl Drop for SetCredentialInput {
    fn drop(&mut self) {
        self.api_key.zeroize();
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum StatusValue {
    Missing,
    Configured,
}

impl From<CredentialStatus> for StatusValue {
    fn from(status: CredentialStatus) -> Self {
        match status {
            CredentialStatus::Missing => Self::Missing,
            CredentialStatus::Configured => Self::Configured,
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CredentialStatusResponse {
    pub provider_id: String,
    pub recipient_id: String,
    pub status: StatusValue,
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CredentialCommandError {
    pub code: &'static str,
    pub message: &'static str,
}

impl From<CredentialError> for CredentialCommandError {
    fn from(error: CredentialError) -> Self {
        let (code, message) = match error {
            CredentialError::InvalidScope => (
                "invalidScope",
                "Nieprawidłowy identyfikator dostawcy lub odbiorcy.",
            ),
            CredentialError::InvalidKey => (
                "invalidKey",
                "Klucz API zawiera niedozwolone znaki lub przekracza dopuszczalną długość.",
            ),
            CredentialError::Missing => ("missing", "Brak skonfigurowanego klucza API."),
            CredentialError::Locked => (
                "storeLocked",
                "Systemowy magazyn sekretów jest zablokowany. Odblokuj go i spróbuj ponownie.",
            ),
            CredentialError::Unavailable => (
                "storeUnavailable",
                "Systemowy magazyn sekretów jest niedostępny w tym środowisku.",
            ),
            CredentialError::InvalidEntry => (
                "invalidEntry",
                "Zapis klucza w systemowym magazynie sekretów jest uszkodzony lub niejednoznaczny.",
            ),
        };
        Self { code, message }
    }
}

fn parse_catalog_scope(
    provider_id: &str,
    recipient_id: &str,
) -> Result<CredentialScope, CredentialError> {
    if !is_catalog_credential_scope(provider_id, recipient_id) {
        return Err(CredentialError::InvalidScope);
    }
    CredentialScope::new(provider_id, recipient_id)
}

pub(crate) async fn status_for<S: CredentialStore>(
    store: &S,
    input: ScopeInput,
) -> Result<CredentialStatusResponse, CredentialCommandError> {
    let scope = parse_catalog_scope(&input.provider_id, &input.recipient_id)?;
    let status = store.status(&scope).await?;
    Ok(CredentialStatusResponse {
        provider_id: input.provider_id,
        recipient_id: input.recipient_id,
        status: status.into(),
    })
}

pub(crate) async fn set_for<S: CredentialStore>(
    store: &S,
    mut input: SetCredentialInput,
) -> Result<(), CredentialCommandError> {
    let mut raw_key = Zeroizing::new(std::mem::take(&mut input.api_key));
    let scope = parse_catalog_scope(&input.provider_id, &input.recipient_id)?;
    let key = ApiKey::new(std::mem::take(&mut *raw_key))?;
    store.set(&scope, key).await?;
    Ok(())
}

pub(crate) async fn remove_for<S: CredentialStore>(
    store: &S,
    input: ScopeInput,
) -> Result<(), CredentialCommandError> {
    let scope = parse_catalog_scope(&input.provider_id, &input.recipient_id)?;
    store.remove(&scope).await?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn ai_credential_status(
    store: State<'_, std::sync::Arc<SystemCredentialStore>>,
    input: ScopeInput,
) -> Result<CredentialStatusResponse, CredentialCommandError> {
    status_for(store.inner(), input).await
}

#[tauri::command]
pub(crate) async fn ai_credential_set(
    store: State<'_, std::sync::Arc<SystemCredentialStore>>,
    input: SetCredentialInput,
) -> Result<(), CredentialCommandError> {
    set_for(store.inner(), input).await
}

#[tauri::command]
pub(crate) async fn ai_credential_remove(
    store: State<'_, std::sync::Arc<SystemCredentialStore>>,
    input: ScopeInput,
) -> Result<(), CredentialCommandError> {
    remove_for(store.inner(), input).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::secrets::{CredentialReader, memory::MemoryCredentialStore};

    const MARKER: &str = "mathnotes-ipc-secret-marker-9f8e7d";

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    }

    fn scope_input() -> ScopeInput {
        ScopeInput {
            provider_id: "openai".into(),
            recipient_id: "api.openai.com".into(),
        }
    }

    #[test]
    fn ipc_responses_and_errors_never_expose_the_api_key() {
        let store = MemoryCredentialStore::default();
        runtime().block_on(async {
            // Unregistered provider/recipient pairs are rejected before touching the store.
            let unknown = set_for(
                &store,
                SetCredentialInput {
                    provider_id: "dowolny".into(),
                    recipient_id: "odbiorca".into(),
                    api_key: MARKER.into(),
                },
            )
            .await
            .unwrap_err();
            assert_eq!(unknown.code, "invalidScope");
            assert!(!serde_json::to_string(&unknown).unwrap().contains(MARKER));

            let missing = status_for(&store, scope_input()).await.unwrap();
            assert_eq!(missing.status, StatusValue::Missing);
            assert!(!serde_json::to_string(&missing).unwrap().contains(MARKER));

            let input = SetCredentialInput {
                provider_id: "openai".into(),
                recipient_id: "api.openai.com".into(),
                api_key: MARKER.into(),
            };
            assert!(!format!("{input:?}").contains(MARKER));
            set_for(&store, input).await.unwrap();

            let configured = status_for(&store, scope_input()).await.unwrap();
            assert_eq!(configured.status, StatusValue::Configured);
            let serialized = serde_json::to_string(&configured).unwrap();
            assert!(!serialized.contains(MARKER));

            let bad_key = format!("{MARKER}\n");
            let error = set_for(
                &store,
                SetCredentialInput {
                    provider_id: "openai".into(),
                    recipient_id: "api.openai.com".into(),
                    api_key: bad_key,
                },
            )
            .await
            .unwrap_err();
            assert_eq!(error.code, "invalidKey");
            assert!(!serde_json::to_string(&error).unwrap().contains(MARKER));

            let scope = CredentialScope::new("openai", "api.openai.com").unwrap();
            let first_revision = store.read(&scope).await.unwrap().revision();
            set_for(
                &store,
                SetCredentialInput {
                    provider_id: "openai".into(),
                    recipient_id: "api.openai.com".into(),
                    api_key: "replacement-synthetic-key".into(),
                },
            )
            .await
            .unwrap();
            assert_ne!(store.read(&scope).await.unwrap().revision(), first_revision);

            remove_for(&store, scope_input()).await.unwrap();
            let removed = status_for(&store, scope_input()).await.unwrap();
            assert_eq!(removed.status, StatusValue::Missing);
        });
    }

    #[test]
    fn locked_or_unavailable_store_maps_to_typed_configuration_errors() {
        let store = MemoryCredentialStore::default();
        runtime().block_on(async {
            store.fail_with(Some(CredentialError::Locked));
            assert_eq!(
                status_for(&store, scope_input()).await.unwrap_err().code,
                "storeLocked"
            );
            assert_eq!(
                set_for(
                    &store,
                    SetCredentialInput {
                        provider_id: "openai".into(),
                        recipient_id: "api.openai.com".into(),
                        api_key: MARKER.into(),
                    }
                )
                .await
                .unwrap_err()
                .code,
                "storeLocked"
            );
            store.fail_with(Some(CredentialError::Unavailable));
            assert_eq!(
                remove_for(&store, scope_input()).await.unwrap_err().code,
                "storeUnavailable"
            );
        });
    }
}
