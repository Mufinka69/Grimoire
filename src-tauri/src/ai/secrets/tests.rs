use std::{collections::HashMap, sync::Mutex};

use super::*;

type TestEntries = HashMap<CredentialScope, Zeroizing<Vec<u8>>>;

const MARKER: &str = "mathnotes-t24-synthetic-api-key";

#[derive(Default)]
struct MemoryCredentialStore {
    entries: Mutex<TestEntries>,
}

impl CredentialStore for MemoryCredentialStore {
    async fn status(&self, scope: &CredentialScope) -> Result<CredentialStatus, CredentialError> {
        let entries = self.entries.lock().unwrap();
        Ok(if entries.contains_key(scope) {
            CredentialStatus::Configured
        } else {
            CredentialStatus::Missing
        })
    }

    async fn set(&self, scope: &CredentialScope, key: ApiKey) -> Result<(), CredentialError> {
        self.entries
            .lock()
            .unwrap()
            .insert(scope.clone(), encoding::encode(key));
        Ok(())
    }

    async fn remove(&self, scope: &CredentialScope) -> Result<(), CredentialError> {
        self.entries.lock().unwrap().remove(scope);
        Ok(())
    }
}

impl CredentialReader for MemoryCredentialStore {
    async fn read(&self, scope: &CredentialScope) -> Result<Credential, CredentialError> {
        let entries = self.entries.lock().unwrap();
        let entry = entries.get(scope).ok_or(CredentialError::Missing)?;
        encoding::decode(entry.clone())
    }
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

fn scope() -> CredentialScope {
    CredentialScope::new("test-provider", "test-recipient").unwrap()
}

fn key(value: &str) -> ApiKey {
    ApiKey::new(value.to_owned()).unwrap()
}

async fn lifecycle(store: &(impl CredentialStore + CredentialReader)) {
    let scope = scope();
    let other_recipient = CredentialScope::new("test-provider", "another-recipient").unwrap();
    let other_provider = CredentialScope::new("another-provider", "test-recipient").unwrap();
    assert_eq!(store.status(&scope).await, Ok(CredentialStatus::Missing));
    assert!(matches!(
        store.read(&scope).await,
        Err(CredentialError::Missing)
    ));
    store.set(&scope, key(MARKER)).await.unwrap();
    let first = store.read(&scope).await.unwrap();
    assert_eq!(store.status(&scope).await, Ok(CredentialStatus::Configured));
    assert!(first.api_key() == MARKER);
    for other in [&other_recipient, &other_provider] {
        assert_eq!(store.status(other).await, Ok(CredentialStatus::Missing));
        assert!(matches!(
            store.read(other).await,
            Err(CredentialError::Missing)
        ));
    }
    store
        .set(&other_recipient, key("separate-test-key"))
        .await
        .unwrap();
    store
        .set(&scope, key("replacement-test-key"))
        .await
        .unwrap();
    let second = store.read(&scope).await.unwrap();
    assert_ne!(first.revision(), second.revision());
    assert!(second.api_key() == "replacement-test-key");
    store
        .set(&scope, key("replacement-test-key"))
        .await
        .unwrap();
    let retried = store.read(&scope).await.unwrap();
    assert_ne!(second.revision(), retried.revision());
    assert!(retried.api_key() == second.api_key());
    store.remove(&scope).await.unwrap();
    store.remove(&scope).await.unwrap();
    assert_eq!(store.status(&scope).await, Ok(CredentialStatus::Missing));
    assert!(store.read(&other_recipient).await.unwrap().api_key() == "separate-test-key");
    store.remove(&other_recipient).await.unwrap();
}

#[test]
fn memory_store_replaces_and_removes_only_the_selected_scope() {
    runtime().block_on(lifecycle(&MemoryCredentialStore::default()));
}

#[test]
fn input_validation_and_diagnostics_do_not_expose_keys() {
    let long_value = "x".repeat(MAX_KEY_BYTES + 1);
    for value in [
        "",
        "bad key",
        "bad\r\nheader",
        "bad\0key",
        "nieważny",
        &long_value,
    ] {
        assert_eq!(
            ApiKey::new(value.to_owned()).unwrap_err(),
            CredentialError::InvalidKey
        );
    }
    assert!(ApiKey::new("x".repeat(MAX_KEY_BYTES)).is_ok());
    let long_id = "a".repeat(MAX_ID_BYTES + 1);
    for id in ["", "-leading", "UPPER", "é", "bad/id", "bad id", &long_id] {
        assert_eq!(
            CredentialScope::new(id, "recipient"),
            Err(CredentialError::InvalidScope)
        );
        assert_eq!(
            CredentialScope::new("provider", id),
            Err(CredentialError::InvalidScope)
        );
    }
    assert_eq!(format!("{:?}", key(MARKER)), "ApiKey([redacted])");
}

#[test]
fn malformed_entries_block_reads() {
    let missing_version = Zeroizing::new(MARKER.as_bytes().to_vec());
    let mut invalid_version = encoding::encode(key(MARKER));
    invalid_version[b"mathnotes-key\0".len()] = 0xff;
    let truncated = Zeroizing::new(b"mathnotes-key\0\x01".to_vec());
    let mut invalid_key = encoding::encode(key(MARKER));
    *invalid_key.last_mut().unwrap() = b'\n';
    for entry in [missing_version, invalid_version, truncated, invalid_key] {
        assert!(matches!(
            encoding::decode(entry),
            Err(CredentialError::InvalidEntry)
        ));
    }
}

#[cfg(target_os = "linux")]
fn private_bus() -> std::path::PathBuf {
    let root = std::env::var("MATHNOTES_T24_TEST_DIR").expect("private test directory required");
    assert!(root.starts_with("/tmp/mathnotes-t24."));
    assert_eq!(
        std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap(),
        format!("unix:path={root}/bus"),
    );
    assert_eq!(
        std::env::var("XDG_DATA_HOME").unwrap(),
        format!("{root}/data")
    );
    assert_eq!(
        std::env::var("XDG_RUNTIME_DIR").unwrap(),
        format!("{root}/runtime")
    );
    std::path::Path::new(&root).join("bus")
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires an empty private D-Bus session without a Secret Service daemon"]
fn linux_absent_service_is_unavailable() {
    let socket = private_bus();
    runtime().block_on(async {
        let store = SystemCredentialStore::with_private_socket(socket);
        let scope = scope();
        assert_eq!(
            store.status(&scope).await,
            Err(CredentialError::Unavailable)
        );
        assert!(matches!(
            store.read(&scope).await,
            Err(CredentialError::Unavailable)
        ));
    });
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires an unlocked disposable keyring on a private D-Bus session"]
fn linux_private_keyring_lifecycle_and_lock() {
    let socket = private_bus();
    runtime().block_on(async {
        let store = SystemCredentialStore::with_private_socket(socket);
        lifecycle(&store).await;
        let scope = scope();
        store.set(&scope, key(MARKER)).await.unwrap();

        let service = secret_service::SecretService::connect(secret_service::EncryptionType::Dh)
            .await
            .unwrap();
        service
            .get_default_collection()
            .await
            .unwrap()
            .lock()
            .await
            .unwrap();

        assert_eq!(store.status(&scope).await, Err(CredentialError::Locked));
        assert!(matches!(
            store.read(&scope).await,
            Err(CredentialError::Locked)
        ));
        assert_eq!(
            store.set(&scope, key(MARKER)).await,
            Err(CredentialError::Locked)
        );
        assert_eq!(store.remove(&scope).await, Err(CredentialError::Locked));
    });
}
