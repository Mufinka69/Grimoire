use super::*;

#[derive(Default)]
pub struct SystemCredentialStore;

impl CredentialStore for SystemCredentialStore {
    async fn status(&self, _: &CredentialScope) -> Result<CredentialStatus, CredentialError> {
        Err(CredentialError::Unavailable)
    }

    async fn set(&self, _: &CredentialScope, _: ApiKey) -> Result<(), CredentialError> {
        Err(CredentialError::Unavailable)
    }

    async fn remove(&self, _: &CredentialScope) -> Result<(), CredentialError> {
        Err(CredentialError::Unavailable)
    }
}

impl CredentialReader for SystemCredentialStore {
    async fn read(&self, _: &CredentialScope) -> Result<Credential, CredentialError> {
        Err(CredentialError::Unavailable)
    }
}
