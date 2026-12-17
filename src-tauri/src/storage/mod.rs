use std::{
    fmt::{self, Write},
    fs::{self, DirBuilder, File, OpenOptions},
    io,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

use rusqlite::{Connection, OpenFlags, TransactionBehavior, params};
use sha2::{Digest, Sha256};

mod backup;

const MIGRATIONS: [&str; 10] = [
    include_str!("../../migrations/0001_profile.sql"),
    include_str!("../../migrations/0002_notes.sql"),
    concat!(
        include_str!("../../migrations/0003_pdf.sql"),
        include_str!("../../migrations/0003_pdf_index.sql"),
    ),
    include_str!("../../migrations/0004_pdf_reader.sql"),
    include_str!("../../migrations/0005_ai_attempts.sql"),
    include_str!("../../migrations/0006_ai_ledger.sql"),
    include_str!("../../migrations/0007_ai_actual_spend.sql"),
    include_str!("../../migrations/0008_ai_cost_kind.sql"),
    include_str!("../../migrations/0009_ai_cost_kind_reclassify.sql"),
    include_str!("../../migrations/0010_library_trash.sql"),
];
pub(crate) const SCHEMA_VERSION: i64 = MIGRATIONS.len() as i64;
/// Checksum recorded by databases created during the superseded v10.1 commit
/// `4dc9697`, where `0008_ai_cost_kind.sql` was briefly modified before being
/// restored and superseded by forward migration `0009_ai_cost_kind_reclassify.sql`.
const SUPERSEDED_V10_1_MIGRATION_0008_CHECKSUM: &str =
    "0911d8cbb6eaebda35cc6f76f1a3955ad62842318e44ddb22d006f2c8506acdd";
const BUSY_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub(crate) enum ProfileError {
    NewerSchema,
    InvalidSchema,
    Locked,
    UnsafePath,
    Io(io::Error),
    Sqlite(rusqlite::Error),
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NewerSchema => f.write_str("newer profile schema"),
            Self::InvalidSchema => f.write_str("invalid profile schema"),
            Self::Locked => f.write_str("profile locked"),
            Self::UnsafePath => f.write_str("unsafe profile directory or file"),
            Self::Io(error) => write!(f, "profile I/O error: {error}"),
            Self::Sqlite(error) => write!(f, "SQLite error: {error}"),
        }
    }
}

impl std::error::Error for ProfileError {}

impl From<io::Error> for ProfileError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<rusqlite::Error> for ProfileError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

pub(crate) struct Profile {
    // Drop the database before releasing the process-wide profile lock.
    pub(crate) writer: Mutex<Connection>,
    pub(crate) pdf: crate::pdf::PdfStore,
    db_path: PathBuf,
    _lock: File,
}

impl Profile {
    pub(crate) fn open(root: &Path) -> Result<Self, ProfileError> {
        create_private_dir(root)?;
        let lock = open_profile_lock(root)?;
        let path = root.join("profile.sqlite3");
        let existed = regular_file_exists(&path)?;
        if existed {
            // Refuse a newer schema before opening a writable connection or changing its settings.
            schema_version(&open_readonly(&path)?)?;
        }

        let mut connection = Connection::open(&path)?;
        connection.busy_timeout(BUSY_TIMEOUT)?;
        connection.pragma_update(None, "foreign_keys", true)?;
        connection.pragma_update(None, "trusted_schema", false)?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        let version = schema_version(&connection)?;
        if version < SCHEMA_VERSION {
            let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let version = schema_version(&tx)?;
            validate_history(&tx, version)?;
            if existed {
                backup::save(root, &path, &tx, version)?;
            }
            for next in version + 1..=SCHEMA_VERSION {
                let migration = MIGRATIONS[(next - 1) as usize];
                tx.execute_batch(migration)?;
                tx.execute(
                    "INSERT INTO schema_migrations (version, checksum) VALUES (?1, ?2)",
                    params![next, migration_checksum(migration)],
                )?;
                tx.pragma_update(None, "user_version", next)?;
            }
            tx.commit()?;
        }
        validate_history(&connection, SCHEMA_VERSION)?;
        let mode: String =
            connection.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))?;
        if !mode.eq_ignore_ascii_case("wal") {
            return Err(ProfileError::InvalidSchema);
        }
        let pdf = crate::pdf::PdfStore::open(root, &connection)?;
        crate::pdf_index::interrupt_runs(&connection)?;
        crate::ai::recover_after_restart(&connection)?;
        Ok(Self {
            writer: Mutex::new(connection),
            pdf,
            db_path: path,
            _lock: lock,
        })
    }

    pub(crate) fn open_ai_connection(&self) -> Result<Connection, ProfileError> {
        let connection = Connection::open(&self.db_path)?;
        connection.busy_timeout(BUSY_TIMEOUT)?;
        connection.pragma_update(None, "foreign_keys", true)?;
        connection.pragma_update(None, "trusted_schema", false)?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        Ok(connection)
    }
}

fn open_readonly(path: &Path) -> Result<Connection, ProfileError> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    Ok(connection)
}

fn schema_version(connection: &Connection) -> Result<i64, ProfileError> {
    let version = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version > SCHEMA_VERSION {
        return Err(ProfileError::NewerSchema);
    }
    if version < 0 {
        return Err(ProfileError::InvalidSchema);
    }
    Ok(version)
}

fn migration_checksum(migration: &str) -> String {
    hex_digest(&Sha256::digest(migration))
}

pub(crate) fn hex_digest(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(hex, "{byte:02x}").expect("writing to a String is infallible");
    }
    hex
}

fn valid_migration_checksum(version: i64, actual: &str, migration: &str) -> bool {
    if actual == migration_checksum(migration) {
        return true;
    }
    version == 8 && actual == SUPERSEDED_V10_1_MIGRATION_0008_CHECKSUM
}

fn validate_history(connection: &Connection, version: i64) -> Result<(), ProfileError> {
    if version == 0 {
        return Ok(());
    }

    let mut statement =
        connection.prepare("SELECT version, checksum FROM schema_migrations ORDER BY version")?;
    let mut entries = statement.query([])?;
    for expected in 1..=version {
        let migration = MIGRATIONS[(expected - 1) as usize];
        let row = entries.next()?.ok_or(ProfileError::InvalidSchema)?;
        let recorded_version = row.get::<_, i64>(0)?;
        let recorded_checksum = row.get::<_, String>(1)?;
        if recorded_version != expected
            || !valid_migration_checksum(expected, &recorded_checksum, migration)
        {
            return Err(ProfileError::InvalidSchema);
        }
    }
    if entries.next()?.is_some() {
        return Err(ProfileError::InvalidSchema);
    }
    Ok(())
}

pub(crate) fn create_private_dir(path: &Path) -> Result<(), ProfileError> {
    if path.try_exists()? {
        let metadata = fs::symlink_metadata(path)?;
        if !metadata.is_dir() {
            return Err(ProfileError::UnsafePath);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o077 != 0 {
                return Err(ProfileError::UnsafePath);
            }
        }
        return Ok(());
    }

    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(path)?;
    Ok(())
}

fn regular_file_exists(path: &Path) -> Result<bool, ProfileError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(true),
        Ok(_) => Err(ProfileError::UnsafePath),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn open_profile_lock(root: &Path) -> Result<File, ProfileError> {
    let path = root.join("writer.lock");
    regular_file_exists(&path)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    match lock.try_lock() {
        Ok(()) => Ok(lock),
        Err(std::fs::TryLockError::WouldBlock) => Err(ProfileError::Locked),
        Err(std::fs::TryLockError::Error(error)) => Err(error.into()),
    }
}

#[cfg(unix)]
pub(crate) fn sync_directory(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

#[cfg(not(unix))]
pub(crate) fn sync_directory(_: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests;
