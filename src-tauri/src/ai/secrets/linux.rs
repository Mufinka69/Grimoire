use std::{
    collections::HashMap,
    env,
    ffi::OsStr,
    path::{Path, PathBuf},
    time::Duration,
};

use secret_service::{Collection, EncryptionType, Error, Item, SecretService};
use tokio::{net::UnixStream, sync::Mutex};

use super::{encoding, *};

const APPLICATION: &str = "com.mathnotes.app";
const ITEM_LABEL: &str = "MathNotes API key";
const CONTENT_TYPE: &str = "application/octet-stream";
const OPERATION_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct SystemCredentialStore {
    operations: Mutex<()>,
    #[cfg(test)]
    private_socket: Option<PathBuf>,
}

impl SystemCredentialStore {
    #[cfg(test)]
    pub(super) fn with_private_socket(path: PathBuf) -> Self {
        Self {
            private_socket: Some(path),
            ..Self::default()
        }
    }

    fn socket_path(&self, user: u32) -> PathBuf {
        #[cfg(test)]
        if let Some(path) = &self.private_socket {
            return path.clone();
        }
        PathBuf::from(format!("/run/user/{user}/bus"))
    }

    async fn connect(&self) -> Result<SecretService<'static>, CredentialError> {
        let user = rustix::process::geteuid().as_raw();
        let path = self.socket_path(user);
        let advertised = env::var_os("DBUS_SESSION_BUS_ADDRESS");
        validate_address(&path, advertised.as_deref())?;
        let stream = UnixStream::connect(&path)
            .await
            .map_err(|_| CredentialError::Unavailable)?;
        let peer = stream
            .peer_cred()
            .map_err(|_| CredentialError::Unavailable)?;
        if peer.uid() != user {
            return Err(CredentialError::Unavailable);
        }
        let stream = stream
            .into_std()
            .map_err(|_| CredentialError::Unavailable)?;
        let connection = zbus::connection::Builder::unix_stream(stream)
            .build()
            .await
            .map_err(|_| CredentialError::Unavailable)?;
        SecretService::connect_with_existing(EncryptionType::Dh, connection)
            .await
            .map_err(safe_error)
    }

    async fn run<T>(
        &self,
        operation: impl Future<Output = Result<T, CredentialError>>,
    ) -> Result<T, CredentialError> {
        tokio::time::timeout(OPERATION_TIMEOUT, async {
            let _guard = self.operations.lock().await;
            operation.await
        })
        .await
        .map_err(|_| CredentialError::Unavailable)?
    }
}

impl CredentialStore for SystemCredentialStore {
    async fn status(&self, scope: &CredentialScope) -> Result<CredentialStatus, CredentialError> {
        self.run(async {
            let service = self.connect().await?;
            let collection = default_collection(&service).await?;
            match find_item(&collection, scope).await? {
                Some(_) => Ok(CredentialStatus::Configured),
                None => Ok(CredentialStatus::Missing),
            }
        })
        .await
    }

    async fn set(&self, scope: &CredentialScope, key: ApiKey) -> Result<(), CredentialError> {
        self.run(async {
            let service = self.connect().await?;
            let collection = default_collection(&service).await?;
            let existing = find_item(&collection, scope).await?;
            let encoded = encoding::encode(key);
            if let Some(item) = existing {
                item.set_secret(&encoded, CONTENT_TYPE)
                    .await
                    .map_err(safe_error)?;
            } else {
                collection
                    .create_item(ITEM_LABEL, attributes(scope), &encoded, true, CONTENT_TYPE)
                    .await
                    .map_err(safe_error)?;
            }
            Ok(())
        })
        .await
    }

    async fn remove(&self, scope: &CredentialScope) -> Result<(), CredentialError> {
        self.run(async {
            let service = self.connect().await?;
            let collection = default_collection(&service).await?;
            let expected = attributes(scope);
            let items = collection
                .search_items(expected.clone())
                .await
                .map_err(safe_error)?;
            collection.ensure_unlocked().await.map_err(safe_error)?;
            for item in items {
                item.ensure_unlocked().await.map_err(safe_error)?;
                let actual = item.get_attributes().await.map_err(safe_error)?;
                if exact_attributes(&actual, &expected) {
                    item.delete().await.map_err(safe_error)?;
                }
            }
            Ok(())
        })
        .await
    }
}

impl CredentialReader for SystemCredentialStore {
    async fn read(&self, scope: &CredentialScope) -> Result<Credential, CredentialError> {
        self.run(async {
            let service = self.connect().await?;
            let collection = default_collection(&service).await?;
            let item = find_item(&collection, scope)
                .await?
                .ok_or(CredentialError::Missing)?;
            encoding::decode(Zeroizing::new(item.get_secret().await.map_err(safe_error)?))
        })
        .await
    }
}

fn validate_address(path: &Path, advertised: Option<&OsStr>) -> Result<(), CredentialError> {
    // Treat the environment as a consistency check. The connection always uses
    // the selected Unix socket directly, so D-Bus cannot try a different transport.
    let Some(advertised) = advertised else {
        return Ok(());
    };
    let Some(address) = advertised.to_str() else {
        return Err(CredentialError::Unavailable);
    };
    let local_address = format!("unix:path={}", path.display());
    if address == local_address {
        return Ok(());
    }
    if let Some(rest) = address.strip_prefix(&local_address)
        && let Some(guid) = rest.strip_prefix(",guid=")
        && !guid.is_empty()
        && guid.len() <= 64
        && guid.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Ok(());
    }
    Err(CredentialError::Unavailable)
}

async fn default_collection<'service>(
    service: &'service SecretService<'_>,
) -> Result<Collection<'service>, CredentialError> {
    let collection = service.get_default_collection().await.map_err(safe_error)?;
    collection.ensure_unlocked().await.map_err(safe_error)?;
    Ok(collection)
}

fn attributes(scope: &CredentialScope) -> HashMap<&str, &str> {
    HashMap::from([
        ("application", APPLICATION),
        ("provider-id", scope.provider_id.as_str()),
        ("recipient-id", scope.recipient_id.as_str()),
    ])
}

async fn find_item<'collection>(
    collection: &'collection Collection<'_>,
    scope: &CredentialScope,
) -> Result<Option<Item<'collection>>, CredentialError> {
    let expected = attributes(scope);
    let mut items = collection
        .search_items(expected.clone())
        .await
        .map_err(safe_error)?;
    collection.ensure_unlocked().await.map_err(safe_error)?;
    if items.len() > 1 {
        return Err(CredentialError::InvalidEntry);
    }
    let Some(item) = items.pop() else {
        return Ok(None);
    };
    item.ensure_unlocked().await.map_err(safe_error)?;
    let actual = item.get_attributes().await.map_err(safe_error)?;
    if !exact_attributes(&actual, &expected) {
        return Err(CredentialError::InvalidEntry);
    }
    Ok(Some(item))
}

fn exact_attributes(actual: &HashMap<String, String>, expected: &HashMap<&str, &str>) -> bool {
    actual.len() == expected.len()
        && expected
            .iter()
            .all(|(name, value)| actual.get(*name).map(String::as_str) == Some(*value))
}

fn safe_error(error: Error) -> CredentialError {
    match error {
        Error::Locked => CredentialError::Locked,
        Error::Crypto(_) => CredentialError::InvalidEntry,
        _ => CredentialError::Unavailable,
    }
}

#[cfg(test)]
#[test]
fn address_validation_refuses_other_transports_and_alternate_sockets() {
    let path = Path::new("/run/user/1000/bus");
    for rejected in [
        "tcp:host=127.0.0.1,port=4567",
        "unix:path=/tmp/other-socket",
        "unix:abstract=/tmp/other-socket",
        "unix:path=/run/user/1000/bus;tcp:host=127.0.0.1,port=4567",
        "unix:path=/run/user/1000/bus,guid=",
        "unix:path=/run/user/1000/bus,guid=not-hex!",
        "unix:path=/run/user/1000/bus,guid=abcd,extra=1",
    ] {
        assert_eq!(
            validate_address(path, Some(OsStr::new(rejected))),
            Err(CredentialError::Unavailable),
        );
    }
    assert_eq!(
        validate_address(path, Some(OsStr::new("unix:path=/run/user/1000/bus"))),
        Ok(()),
    );
    assert_eq!(
        validate_address(
            path,
            Some(OsStr::new(
                "unix:path=/run/user/1000/bus,guid=0123456789abcdef0123456789abcdef"
            )),
        ),
        Ok(()),
    );
    assert_eq!(validate_address(path, None), Ok(()));
}
