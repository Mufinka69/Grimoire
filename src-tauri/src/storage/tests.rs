use super::*;

fn schema(connection: &Connection) -> i64 {
    connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap()
}

#[test]
fn creates_and_reopens_a_private_sqlite_profile_with_fk_fts5_and_wal() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("profile");
    {
        let profile = Profile::open(&root).unwrap();
        let db = profile.writer.lock().unwrap();
        assert_eq!(schema(&db), SCHEMA_VERSION);
        assert!(validate_history(&db, SCHEMA_VERSION).is_ok());
        assert!(!root.join("migration-backups").exists());

        let wal: String = db
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .unwrap();
        let synchronous: i64 = db
            .pragma_query_value(None, "synchronous", |row| row.get(0))
            .unwrap();
        assert_eq!(wal, "wal");
        assert_eq!(synchronous, 2);

        db.execute_batch(
            "CREATE TEMP TABLE parent (id INTEGER PRIMARY KEY);
             CREATE TEMP TABLE child (id INTEGER REFERENCES parent(id));
             CREATE VIRTUAL TABLE temp.search USING fts5(title);
             INSERT INTO search VALUES ('Granice ciągów');",
        )
        .unwrap();
        assert_eq!(
            db.execute("INSERT INTO child VALUES (1)", [])
                .unwrap_err()
                .sqlite_error_code(),
            Some(rusqlite::ErrorCode::ConstraintViolation)
        );
        let title: String = db
            .query_row(
                "SELECT title FROM search WHERE search MATCH ?1",
                ["ciągów"],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(title, "Granice ciągów");
        assert!(matches!(Profile::open(&root), Err(ProfileError::Locked)));
    }
    Profile::open(&root).unwrap();
    assert!(!root.join("migration-backups").exists());
}

#[test]
fn rejects_newer_databases_without_mutating_their_schema_or_journal_mode() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("profile");
    create_private_dir(&root).unwrap();
    let path = root.join("profile.sqlite3");
    let connection = Connection::open(&path).unwrap();
    connection
        .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    drop(connection);
    let bytes = fs::read(&path).unwrap();
    assert!(matches!(
        Profile::open(&root),
        Err(ProfileError::NewerSchema)
    ));
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert!(!root.join("migration-backups").exists());
}

#[test]
fn migration_preserves_existing_wal_data_and_checksums_its_backup() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("profile");
    create_private_dir(&root).unwrap();
    let source = Connection::open(root.join("profile.sqlite3")).unwrap();
    source
        .execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA wal_autocheckpoint=0;
             CREATE TABLE legacy (title TEXT);
             INSERT INTO legacy VALUES ('Łódź');",
        )
        .unwrap();
    assert!(root.join("profile.sqlite3-wal").metadata().unwrap().len() > 0);

    let profile = Profile::open(&root).unwrap();
    let db = profile.writer.lock().unwrap();
    assert_eq!(schema(&db), SCHEMA_VERSION);
    let backups = root.join("migration-backups");
    let backup_dir = fs::read_dir(backups)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let snapshot_path = backup_dir.join("profile.sqlite3");
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(backup_dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["schemaVersion"], 0);
    assert_eq!(
        manifest["databaseSha256"],
        hex_digest(&Sha256::digest(fs::read(&snapshot_path).unwrap()))
    );
    let snapshot = open_readonly(&snapshot_path).unwrap();
    assert_eq!(schema(&snapshot), 0);
    for connection in [&*db, &snapshot] {
        let title: String = connection
            .query_row("SELECT title FROM legacy", [], |row| row.get(0))
            .unwrap();
        assert_eq!(title, "Łódź");
    }
}

#[test]
fn blocked_backup_leaves_legacy_schema_and_allows_retry() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("profile");
    create_private_dir(&root).unwrap();
    let source = Connection::open(root.join("profile.sqlite3")).unwrap();
    source
        .execute("CREATE TABLE legacy (id INTEGER)", [])
        .unwrap();
    let blocked = root.join("migration-backups");
    fs::write(&blocked, "not a directory").unwrap();

    assert!(matches!(
        Profile::open(&root),
        Err(ProfileError::UnsafePath)
    ));
    assert_eq!(schema(&source), 0);
    fs::remove_file(blocked).unwrap();
    let profile = Profile::open(&root).unwrap();
    assert_eq!(schema(&profile.writer.lock().unwrap()), SCHEMA_VERSION);
}

#[test]
fn failed_migration_does_not_promote_the_schema_and_can_be_retried() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("profile");
    create_private_dir(&root).unwrap();
    let source = Connection::open(root.join("profile.sqlite3")).unwrap();
    source
        .execute("CREATE TABLE schema_migrations (legacy INTEGER)", [])
        .unwrap();

    assert!(matches!(Profile::open(&root), Err(ProfileError::Sqlite(_))));
    assert_eq!(schema(&source), 0);
    source
        .execute("ALTER TABLE schema_migrations RENAME TO legacy", [])
        .unwrap();
    let profile = Profile::open(&root).unwrap();
    assert_eq!(schema(&profile.writer.lock().unwrap()), SCHEMA_VERSION);
}

#[test]
fn upgrades_schema_one_and_preserves_a_schema_one_backup() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("profile");
    create_private_dir(&root).unwrap();
    let source = Connection::open(root.join("profile.sqlite3")).unwrap();
    source.execute_batch(MIGRATIONS[0]).unwrap();
    source
        .execute(
            "INSERT INTO schema_migrations (version, checksum) VALUES (1, ?1)",
            [migration_checksum(MIGRATIONS[0])],
        )
        .unwrap();
    source.pragma_update(None, "user_version", 1).unwrap();
    drop(source);

    let profile = Profile::open(&root).unwrap();
    let db = profile.writer.lock().unwrap();
    assert_eq!(schema(&db), SCHEMA_VERSION);
    assert_eq!(crate::library::list(&db, None).unwrap().len(), 1);

    let backup_dir = fs::read_dir(root.join("migration-backups"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let snapshot = open_readonly(&backup_dir.join("profile.sqlite3")).unwrap();
    assert_eq!(schema(&snapshot), 1);
    validate_history(&snapshot, 1).unwrap();
}

#[test]
fn pdf_migration_keeps_a_version_two_working_copy_and_a_readable_backup() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("profile");
    create_private_dir(&root).unwrap();
    let before = Connection::open(root.join("profile.sqlite3")).unwrap();
    for (index, migration) in MIGRATIONS[..2].iter().enumerate() {
        let version = (index + 1) as i64;
        before.execute_batch(migration).unwrap();
        before
            .execute(
                "INSERT INTO schema_migrations (version, checksum) VALUES (?1, ?2)",
                params![version, migration_checksum(migration)],
            )
            .unwrap();
        before.pragma_update(None, "user_version", version).unwrap();
    }
    let note_id = "11111111-1111-4111-8111-111111111111";
    before
        .execute(
            "UPDATE note_working_copies SET latex = ?1, generation = 7 WHERE note_id = ?2",
            params![r"Łódź $\int_0^1 x\,dx$", note_id],
        )
        .unwrap();
    drop(before);

    let profile = Profile::open(&root).unwrap();
    let current = profile.writer.lock().unwrap();
    assert_eq!(schema(&current), 3);
    let backup_dir = fs::read_dir(root.join("migration-backups"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let backup = open_readonly(&backup_dir.join("profile.sqlite3")).unwrap();
    assert_eq!(schema(&backup), 2);
    validate_history(&backup, 2).unwrap();
    for db in [&*current, &backup] {
        let note = crate::library::open_note(db, note_id).unwrap();
        assert_eq!(note.generation, 7);
        assert_eq!(note.source, r"Łódź $\int_0^1 x\,dx$");
    }
}
