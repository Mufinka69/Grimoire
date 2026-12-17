use std::{
    fs::{self, File},
    io::{self, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use uuid::Uuid;

use crate::{
    library::{Error, available_folder, id},
    storage::{Profile, ProfileError, create_private_dir, hex_digest, sync_directory},
};

const MAX_PDF_BYTES: u64 = 512 * 1024 * 1024;
const MAX_RANGE_BYTES: u64 = 1024 * 1024;
const STAGING_PREFIX: &str = ".import-";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ImportPdf {
    pub(crate) operation_id: String,
    folder_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PdfInfo {
    id: String,
    folder_id: Option<String>,
    title: String,
    updated_at: String,
    document_version: String,
    byte_length: u64,
}

#[derive(Default)]
pub(crate) struct ImportCancellation {
    cancelled: AtomicBool,
    publication: Mutex<()>,
}

impl ImportCancellation {
    pub(crate) fn cancel(&self) -> Result<(), Error> {
        let _publication = self.lock()?;
        self.cancelled.store(true, Ordering::Release);
        Ok(())
    }

    pub(crate) fn check(&self) -> Result<(), Error> {
        if self.cancelled.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        Ok(())
    }

    fn lock(&self) -> Result<MutexGuard<'_, ()>, Error> {
        self.publication
            .lock()
            .map_err(|_| Error::StorageUnavailable)
    }
}

pub(crate) struct PdfStore {
    objects: PathBuf,
    staging: PathBuf,
}

impl PdfStore {
    pub(crate) fn open(root: &Path, db: &Connection) -> Result<Self, ProfileError> {
        let store = Self {
            objects: root.join("objects"),
            staging: root.join("pdf-staging"),
        };
        create_private_dir(&store.objects)?;
        create_private_dir(&store.staging)?;
        sync_directory(root)?;

        // The profile lock rules out another live importer during recovery.
        for entry in fs::read_dir(&store.staging)? {
            let entry = entry?;
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with(STAGING_PREFIX)
                && entry.file_type()?.is_file()
            {
                fs::remove_file(entry.path())?;
            }
        }
        for entry in fs::read_dir(&store.objects)? {
            let entry = entry?;
            if let Some(hash) = entry.file_name().to_str().filter(|name| valid_hash(name))
                && !db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM assets WHERE hash = ?1)",
                    [hash],
                    |row| row.get::<_, bool>(0),
                )?
            {
                fs::remove_file(entry.path())?;
            }
        }
        sync_directory(&store.staging)?;
        sync_directory(&store.objects)?;
        Ok(store)
    }

    fn object(&self, hash: &str) -> Result<PathBuf, Error> {
        if !valid_hash(hash) {
            return Err(Error::StorageUnavailable);
        }
        Ok(self.objects.join(hash))
    }
}

struct StagedPdf {
    file: NamedTempFile,
    hash: String,
    bytes: u64,
    title: String,
}

pub(crate) fn valid_hash(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn io_error(error: io::Error) -> Error {
    match error.kind() {
        io::ErrorKind::StorageFull => Error::StorageFull,
        _ => Error::StorageUnavailable,
    }
}

#[cfg(unix)]
pub(crate) fn open_file(path: &Path, stored: bool) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags, open};
    let mut flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK;
    if stored {
        flags |= OFlags::NOFOLLOW;
    }
    open(path, flags, Mode::empty())
        .map(File::from)
        .map_err(io::Error::from)
}

#[cfg(not(unix))]
pub(crate) fn open_file(path: &Path, stored: bool) -> io::Result<File> {
    if stored && !fs::symlink_metadata(path)?.is_file() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    File::open(path)
}

fn title_from_path(path: &Path) -> String {
    let source = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let mut title = String::new();
    for ch in source.trim().chars().filter(|ch| !ch.is_control()) {
        if title.len() + ch.len_utf8() > 240 {
            break;
        }
        title.push(ch);
    }
    let title = title.trim();
    if title.is_empty() {
        "Dokument PDF".into()
    } else {
        title.into()
    }
}

pub(crate) fn existing_import(
    db: &Connection,
    input: &ImportPdf,
) -> Result<Option<PdfInfo>, Error> {
    id(&input.operation_id)?;
    available_folder(db, input.folder_id.as_deref())?;
    let previous: Option<(String, Option<String>)> = db
        .query_row(
            "SELECT document_id, folder_id FROM pdf_imports WHERE operation_id = ?1",
            [&input.operation_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    match previous {
        Some((_, folder)) if folder != input.folder_id => Err(Error::OperationReused),
        Some((document, _)) => info(db, &document).map(Some),
        None => Ok(None),
    }
}

pub(crate) fn import(
    profile: &Profile,
    input: &ImportPdf,
    source: &Path,
    cancellation: &ImportCancellation,
) -> Result<PdfInfo, Error> {
    {
        let db = profile
            .writer
            .lock()
            .map_err(|_| Error::StorageUnavailable)?;
        if let Some(previous) = existing_import(&db, input)? {
            return Ok(previous);
        }
    }

    let staged = stage(&profile.pdf, source, cancellation)?;
    publish(profile, input, staged, cancellation)
}

fn stage(
    store: &PdfStore,
    source: &Path,
    cancellation: &ImportCancellation,
) -> Result<StagedPdf, Error> {
    cancellation.check()?;
    let source_file = open_file(source, false).map_err(|_| Error::InvalidPdf)?;
    let metadata = source_file.metadata().map_err(io_error)?;
    if !metadata.is_file() || metadata.len() < 8 {
        return Err(Error::InvalidPdf);
    }
    if metadata.len() > MAX_PDF_BYTES {
        return Err(Error::PdfTooLarge);
    }

    let mut reader = BufReader::with_capacity(64 * 1024, source_file);
    let mut header = [0; 8];
    reader
        .read_exact(&mut header)
        .map_err(|_| Error::InvalidPdf)?;
    if !header.starts_with(b"%PDF-")
        || !header[5].is_ascii_digit()
        || header[6] != b'.'
        || !header[7].is_ascii_digit()
    {
        return Err(Error::InvalidPdf);
    }
    let mut file = tempfile::Builder::new()
        .prefix(STAGING_PREFIX)
        .tempfile_in(&store.staging)
        .map_err(io_error)?;
    file.write_all(&header).map_err(io_error)?;
    let mut hash = Sha256::new();
    hash.update(header);
    let mut bytes = header.len() as u64;
    let mut buffer = [0; 64 * 1024];
    loop {
        cancellation.check()?;
        let count = reader.read(&mut buffer).map_err(io_error)?;
        if count == 0 {
            break;
        }
        bytes += count as u64;
        if bytes > MAX_PDF_BYTES {
            return Err(Error::PdfTooLarge);
        }
        file.write_all(&buffer[..count]).map_err(io_error)?;
        hash.update(&buffer[..count]);
    }
    let after = reader.get_ref().metadata().map_err(io_error)?;
    if bytes != metadata.len() || metadata.modified().ok() != after.modified().ok() {
        return Err(Error::InvalidPdf);
    }
    file.as_file().sync_all().map_err(io_error)?;
    Ok(StagedPdf {
        file,
        hash: hex_digest(&hash.finalize()),
        bytes,
        title: title_from_path(source),
    })
}

fn install_object(store: &PdfStore, file: NamedTempFile, hash: &str) -> Result<PathBuf, Error> {
    let path = store.object(hash)?;
    // The staged bytes were hashed and synced. Atomically replace the object even
    // when the name already exists, so importing known bytes repairs corruption.
    // Existing file descriptors remain attached to their original inode.
    file.persist(&path).map_err(|error| io_error(error.error))?;
    sync_directory(&store.objects).map_err(io_error)?;
    Ok(path)
}

fn publish(
    profile: &Profile,
    input: &ImportPdf,
    staged: StagedPdf,
    cancellation: &ImportCancellation,
) -> Result<PdfInfo, Error> {
    let mut db = profile
        .writer
        .lock()
        .map_err(|_| Error::StorageUnavailable)?;
    if let Some(previous) = existing_import(&db, input)? {
        return Ok(previous);
    }
    cancellation.check()?;
    let path = install_object(&profile.pdf, staged.file, &staged.hash)?;
    let result = (|| {
        let _publication = cancellation.lock()?;
        cancellation.check()?;
        let tx = db.transaction()?;
        tx.execute(
            "INSERT INTO assets (hash, mime, bytes) VALUES (?1, 'application/pdf', ?2)
             ON CONFLICT(hash) DO NOTHING",
            params![staged.hash, staged.bytes as i64],
        )?;
        let document_id = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO documents (id, asset_hash, folder_id, title) VALUES (?1, ?2, ?3, ?4)",
            params![document_id, staged.hash, input.folder_id, staged.title],
        )?;
        tx.execute(
            "INSERT INTO document_search (rowid, title) SELECT rowid, title FROM documents WHERE id = ?1",
            [&document_id],
        )?;
        tx.execute(
            "INSERT INTO pdf_imports (operation_id, folder_id, document_id) VALUES (?1, ?2, ?3)",
            params![input.operation_id, input.folder_id, document_id],
        )?;
        let response = info(&tx, &document_id)?;
        tx.commit()?;
        Ok(response)
    })();
    if result.is_err()
        && matches!(
            db.query_row(
                "SELECT EXISTS(SELECT 1 FROM assets WHERE hash = ?1)",
                [&staged.hash],
                |r| r.get::<_, bool>(0)
            ),
            Ok(false)
        )
        && fs::remove_file(path).is_ok()
    {
        let _ = sync_directory(&profile.pdf.objects);
    }
    result
}

pub(crate) fn locate(db: &Connection, document_id: &str) -> Result<(PdfInfo, String), Error> {
    id(document_id)?;
    db.query_row(
        "SELECT documents.id, folder_id, title, updated_at, bytes, asset_hash
         FROM documents JOIN assets ON assets.hash = documents.asset_hash WHERE documents.id = ?1 AND documents.trashed=0",
        [document_id],
        |r| {
            let id: String = r.get(0)?;
            Ok((
                PdfInfo {
                    document_version: id.clone(),
                    id,
                    folder_id: r.get(1)?,
                    title: r.get(2)?,
                    updated_at: r.get(3)?,
                    byte_length: u64::from(r.get::<_, u32>(4)?),
                },
                r.get(5)?,
            ))
        },
    )
    .optional()?
    .ok_or(Error::NotFound)
}

pub(crate) fn info(db: &Connection, document_id: &str) -> Result<PdfInfo, Error> {
    locate(db, document_id).map(|(info, _)| info)
}

pub(crate) fn read_range(
    profile: &Profile,
    document_version: &str,
    begin: u64,
    end: u64,
) -> Result<Vec<u8>, Error> {
    let length = end
        .checked_sub(begin)
        .filter(|length| (1..=MAX_RANGE_BYTES).contains(length))
        .ok_or(Error::InvalidInput)?;
    let (info, hash) = {
        let db = profile
            .writer
            .lock()
            .map_err(|_| Error::StorageUnavailable)?;
        locate(&db, document_version)?
    };
    if end > info.byte_length {
        return Err(Error::InvalidInput);
    }

    let mut file = open_file(&profile.pdf.object(&hash)?, true).map_err(io_error)?;
    let metadata = file.metadata().map_err(io_error)?;
    if !metadata.is_file() || metadata.len() != info.byte_length {
        return Err(Error::StorageUnavailable);
    }
    file.seek(SeekFrom::Start(begin)).map_err(io_error)?;
    let mut bytes = vec![0; length as usize];
    file.read_exact(&mut bytes).map_err(io_error)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests;
