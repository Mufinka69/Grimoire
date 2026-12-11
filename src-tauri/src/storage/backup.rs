use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};

use rusqlite::{
    Connection,
    backup::{Backup, StepResult},
};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::{ProfileError, create_private_dir, hex_digest, open_readonly, sync_directory};

const STAGING_PREFIX: &str = ".pending-";
const STAGING_RANDOM_BYTES: usize = 6;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupManifest {
    schema_version: i64,
    database_sha256: String,
    objects: Vec<BackupObject>,
}

#[derive(Serialize)]
struct BackupObject {
    sha256: String,
    bytes: u64,
}

pub(super) fn save(
    root: &Path,
    database: &Path,
    writer: &Connection,
    version: i64,
) -> Result<(), ProfileError> {
    let backups = root.join("migration-backups");
    create_private_dir(&backups)?;
    // The profile lock is already held, so another process cannot own any staging directory.
    for entry in fs::read_dir(&backups)? {
        let entry = entry?;
        let name = entry.file_name();
        if name
            .to_str()
            .and_then(|name| name.strip_prefix(STAGING_PREFIX))
            .is_some_and(|suffix| {
                suffix.len() == STAGING_RANDOM_BYTES
                    && suffix.bytes().all(|byte| byte.is_ascii_alphanumeric())
            })
            && entry.file_type()?.is_dir()
        {
            fs::remove_dir_all(entry.path())?;
        }
    }
    // The writer holds BEGIN IMMEDIATE. Use a separate source reader so SQLite sees
    // all committed pages, including pages still held in the WAL.
    check_space(&backups, writer, version)?;
    let staging = tempfile::Builder::new()
        .prefix(STAGING_PREFIX)
        .rand_bytes(STAGING_RANDOM_BYTES)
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
    let objects = if version >= 3 {
        copy_objects(root, staging.path(), writer)?
    } else {
        Vec::new()
    };

    let manifest = File::create(staging.path().join("manifest.json"))?;
    serde_json::to_writer(
        &manifest,
        &BackupManifest {
            schema_version: version,
            database_sha256: hex_digest(&hash.finalize()),
            objects,
        },
    )
    .map_err(io::Error::other)?;
    manifest.sync_all()?;
    sync_directory(staging.path())?;

    let name = staging
        .path()
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix(STAGING_PREFIX))
        .ok_or(ProfileError::UnsafePath)?;
    fs::rename(
        staging.path(),
        backups.join(format!("schema-{version}-{name}")),
    )?;
    sync_directory(&backups)?;
    sync_directory(root)?;
    Ok(())
}

fn copy_objects(
    profile_root: &Path,
    snapshot_root: &Path,
    source: &Connection,
) -> Result<Vec<BackupObject>, ProfileError> {
    let mut statement = source.prepare("SELECT hash, bytes FROM assets ORDER BY hash")?;
    let mut rows = statement.query([])?;
    let Some(mut row) = rows.next()? else {
        return Ok(Vec::new());
    };
    let source_objects = profile_root.join("objects");
    if !fs::symlink_metadata(&source_objects)?.is_dir() {
        return Err(ProfileError::UnsafePath);
    }
    let snapshot_objects = snapshot_root.join("objects");
    create_private_dir(&snapshot_objects)?;
    let mut manifest = Vec::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        let sha256: String = row.get(0)?;
        let bytes =
            u64::try_from(row.get::<_, i64>(1)?).map_err(|_| ProfileError::InvalidSchema)?;
        if !crate::pdf::valid_hash(&sha256) || bytes == 0 {
            return Err(ProfileError::InvalidSchema);
        }
        let mut input = crate::pdf::open_file(&source_objects.join(&sha256), true)?;
        let metadata = input.metadata()?;
        if !metadata.is_file() || metadata.len() != bytes {
            return Err(ProfileError::InvalidSchema);
        }
        let mut output = File::create_new(snapshot_objects.join(&sha256))?;
        let mut digest = Sha256::new();
        let mut copied = 0;
        loop {
            let count = input.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            copied += count as u64;
            if copied > bytes {
                return Err(ProfileError::InvalidSchema);
            }
            digest.update(&buffer[..count]);
            output.write_all(&buffer[..count])?;
        }
        if copied != bytes || hex_digest(&digest.finalize()) != sha256 {
            return Err(ProfileError::InvalidSchema);
        }
        output.sync_all()?;
        manifest.push(BackupObject { sha256, bytes });
        row = match rows.next()? {
            Some(row) => row,
            None => break,
        };
    }
    sync_directory(&snapshot_objects)?;
    Ok(manifest)
}

#[cfg(unix)]
fn check_space(target: &Path, source: &Connection, version: i64) -> Result<(), ProfileError> {
    let page_count: i64 = source.pragma_query_value(None, "page_count", |row| row.get(0))?;
    let page_size: i64 = source.pragma_query_value(None, "page_size", |row| row.get(0))?;
    let filesystem = rustix::fs::statvfs(target).map_err(io::Error::from)?;
    let available = filesystem.f_bavail.saturating_mul(filesystem.f_frsize);
    let database_bytes = u64::try_from(page_count.saturating_mul(page_size).saturating_add(4096))
        .map_err(|_| ProfileError::InvalidSchema)?;
    let object_bytes = if version >= 3 {
        let bytes: i64 =
            source.query_row("SELECT COALESCE(SUM(bytes), 0) FROM assets", [], |row| {
                row.get(0)
            })?;
        u64::try_from(bytes).map_err(|_| ProfileError::InvalidSchema)?
    } else {
        0
    };
    let needed = database_bytes.saturating_add(object_bytes);
    if available < needed {
        return Err(io::Error::from(io::ErrorKind::StorageFull).into());
    }
    Ok(())
}

#[cfg(not(unix))]
fn check_space(_: &Path, _: &Connection, _: i64) -> Result<(), ProfileError> {
    Ok(())
}
