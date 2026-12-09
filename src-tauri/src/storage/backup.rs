use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

use rusqlite::{
    Connection,
    backup::{Backup, StepResult},
};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::{ProfileError, create_private_dir, hex_digest, open_readonly};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupManifest {
    schema_version: i64,
    database_sha256: String,
}

pub(super) fn save(
    root: &Path,
    database: &Path,
    writer: &Connection,
    version: i64,
) -> Result<(), ProfileError> {
    let backups = root.join("migration-backups");
    create_private_dir(&backups)?;
    // The writer holds BEGIN IMMEDIATE. Use a separate source reader so SQLite sees
    // all committed pages, including pages still held in the WAL.
    check_space(&backups, writer)?;
    let staging = tempfile::Builder::new()
        .prefix(".pending-")
        .tempdir_in(&backups)?;
    let snapshot_path = staging.path().join("profile.sqlite3");
    {
        let source = open_readonly(database)?;
        let mut snapshot = Connection::open(&snapshot_path)?;
        {
            let backup = Backup::new(&source, &mut snapshot)?;
            if !matches!(backup.step(-1)?, StepResult::Done) {
                return Err(ProfileError::Locked);
            }
        }
        snapshot.pragma_update(None, "journal_mode", "DELETE")?;
        let integrity: String =
            snapshot.pragma_query_value(None, "integrity_check", |row| row.get(0))?;
        if integrity != "ok" {
            return Err(ProfileError::InvalidSchema);
        }
    }

    let mut snapshot = File::open(&snapshot_path)?;
    let mut hash = Sha256::new();
    let mut buffer = [0; 8192];
    loop {
        let count = snapshot.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    snapshot.sync_all()?;

    let manifest = File::create(staging.path().join("manifest.json"))?;
    serde_json::to_writer(
        &manifest,
        &BackupManifest {
            schema_version: version,
            database_sha256: hex_digest(&hash.finalize()),
        },
    )
    .map_err(io::Error::other)?;
    manifest.sync_all()?;
    sync_directory(staging.path())?;

    let name = staging
        .path()
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix(".pending-"))
        .ok_or(ProfileError::UnsafePath)?;
    fs::rename(
        staging.path(),
        backups.join(format!("schema-{version}-{name}")),
    )?;
    sync_directory(&backups)?;
    sync_directory(root)?;
    Ok(())
}

#[cfg(unix)]
fn check_space(target: &Path, source: &Connection) -> Result<(), ProfileError> {
    let page_count: i64 = source.pragma_query_value(None, "page_count", |row| row.get(0))?;
    let page_size: i64 = source.pragma_query_value(None, "page_size", |row| row.get(0))?;
    let filesystem = rustix::fs::statvfs(target).map_err(io::Error::from)?;
    let available = filesystem.f_bavail.saturating_mul(filesystem.f_frsize);
    let needed = u64::try_from(page_count.saturating_mul(page_size).saturating_add(4096))
        .map_err(|_| ProfileError::InvalidSchema)?;
    if available < needed {
        return Err(io::Error::from(io::ErrorKind::StorageFull).into());
    }
    Ok(())
}

#[cfg(not(unix))]
fn check_space(_: &Path, _: &Connection) -> Result<(), ProfileError> {
    Ok(())
}

#[cfg(unix)]
fn sync_directory(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

#[cfg(not(unix))]
fn sync_directory(_: &Path) -> io::Result<()> {
    Ok(())
}
