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
    assert_eq!(schema(&current), SCHEMA_VERSION);
    let backup_dir = fs::read_dir(root.join("migration-backups"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let backup = open_readonly(&backup_dir.join("profile.sqlite3")).unwrap();
    assert_eq!(schema(&backup), 2);
    validate_history(&backup, 2).unwrap();
    let (generation, source): (i64, String) = backup
        .query_row(
            "SELECT generation,latex FROM note_working_copies WHERE note_id=?1",
            [note_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    {
        let note = crate::library::open_note(&current, note_id).unwrap();
        assert_eq!(note.generation, generation);
        assert_eq!(note.source, source);
        assert_eq!(note.generation, 7);
        assert_eq!(note.source, r"Łódź $\int_0^1 x\,dx$");
    }
}

#[test]
fn reader_migration_copies_one_verified_object_for_two_documents_before_upgrading() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("profile");
    create_private_dir(&root).unwrap();
    create_private_dir(&root.join("objects")).unwrap();
    let before = Connection::open(root.join("profile.sqlite3")).unwrap();
    for (index, migration) in MIGRATIONS[..3].iter().enumerate() {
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
    let bytes = b"%PDF-1.0\nmock migration object";
    let hash = hex_digest(&Sha256::digest(bytes));
    before
        .execute(
            "INSERT INTO assets (hash, mime, bytes) VALUES (?1, 'application/pdf', ?2)",
            params![hash, bytes.len() as i64],
        )
        .unwrap();
    let first = "91a96841-8ce7-4231-ae8a-b2b9f1c98a24";
    let second = "91a96841-8ce7-4231-ae8a-b2b9f1c98a25";
    for id in [first, second] {
        before
            .execute(
                "INSERT INTO documents (id, asset_hash, title) VALUES (?1, ?2, 'Zbiór')",
                params![id, hash],
            )
            .unwrap();
    }
    let object = root.join("objects").join(&hash);
    let mut corrupt = *bytes;
    corrupt[12] = b'!';
    fs::write(&object, corrupt).unwrap();

    assert!(matches!(
        Profile::open(&root),
        Err(ProfileError::InvalidSchema)
    ));
    assert_eq!(schema(&before), 3);
    assert_eq!(
        fs::read_dir(root.join("migration-backups"))
            .unwrap()
            .count(),
        0
    );
    assert_eq!(fs::read(&object).unwrap(), corrupt);

    fs::write(&object, bytes).unwrap();
    let interrupted = root.join("migration-backups/.pending-abc123");
    create_private_dir(&interrupted).unwrap();
    fs::write(interrupted.join("partial.pdf"), bytes).unwrap();
    drop(before);
    let profile = Profile::open(&root).unwrap();
    assert!(!interrupted.exists());
    let writer = profile.writer.lock().unwrap();
    assert_eq!(schema(&writer), SCHEMA_VERSION);
    let snapshot = fs::read_dir(root.join("migration-backups"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(
        fs::read(snapshot.join("objects").join(&hash)).unwrap(),
        bytes
    );
    assert_eq!(fs::read_dir(snapshot.join("objects")).unwrap().count(), 1);
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(snapshot.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["objects"][0]["sha256"], hash);
    assert_eq!(manifest["objects"][0]["bytes"], bytes.len());
    let old = open_readonly(&snapshot.join("profile.sqlite3")).unwrap();
    assert_eq!(schema(&old), 3);
    for id in [first, second] {
        let saved: String = old
            .query_row(
                "SELECT hash FROM assets JOIN documents ON hash=asset_hash WHERE id=?1",
                [id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(saved, hash);
        crate::pdf::info(&writer, id).unwrap();
    }
    // The backup contains its own bytes, even if the live copy later stops matching.
    fs::write(&object, corrupt).unwrap();
    assert_eq!(
        fs::read(snapshot.join("objects").join(hash)).unwrap(),
        bytes
    );
}

#[test]
fn ai_migration_preserves_v7_reader_position_and_pdf_backup() {
    let temporary = tempfile::tempdir().unwrap();
    let root = temporary.path().join("profile");
    create_private_dir(&root).unwrap();
    create_private_dir(&root.join("objects")).unwrap();
    let before = Connection::open(root.join("profile.sqlite3")).unwrap();
    for (index, migration) in MIGRATIONS[..4].iter().enumerate() {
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
    let bytes = b"%PDF-1.0\nsynthetic v7 fixture";
    let hash = hex_digest(&Sha256::digest(bytes));
    fs::write(root.join("objects").join(&hash), bytes).unwrap();
    let document = "91a96841-8ce7-4231-ae8a-b2b9f1c98a24";
    before
        .execute(
            "INSERT INTO assets (hash,mime,bytes) VALUES (?1,'application/pdf',?2)",
            params![hash, bytes.len() as i64],
        )
        .unwrap();
    before
        .execute(
            "INSERT INTO documents (id,asset_hash,title) VALUES (?1,?2,'Książka v7')",
            params![document, hash],
        )
        .unwrap();
    before
        .execute(
            "INSERT INTO pdf_positions (document_id, page, zoom, rotation) VALUES (?1, 7, 125, 90)",
            [document],
        )
        .unwrap();
    drop(before);

    let profile = Profile::open(&root).unwrap();
    let writer = profile.writer.lock().unwrap();
    assert_eq!(schema(&writer), SCHEMA_VERSION);
    let backup_dir = fs::read_dir(root.join("migration-backups"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let backup = open_readonly(&backup_dir.join("profile.sqlite3")).unwrap();
    assert_eq!(schema(&backup), 4);
    assert_eq!(
        fs::read(backup_dir.join("objects").join(&hash)).unwrap(),
        bytes
    );
    for reader in [&*writer, &backup] {
        let position: (u32, u32, u32) = reader
            .query_row(
                "SELECT page, zoom, rotation FROM pdf_positions WHERE document_id = ?1",
                [document],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(position, (7, 125, 90));
    }
}

#[test]
fn ledger_migration_upgrades_v5_and_preserves_ai_attempts_and_backup() {
    let temporary = tempfile::tempdir().unwrap();
    let root = temporary.path().join("profile");
    create_private_dir(&root).unwrap();
    create_private_dir(&root.join("objects")).unwrap();
    let before = Connection::open(root.join("profile.sqlite3")).unwrap();
    for (index, migration) in MIGRATIONS[..5].iter().enumerate() {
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
    let conversation = "22222222-2222-4222-8222-222222222222";
    let attempt = "33333333-3333-4333-8333-333333333333";
    before
        .execute(
            "INSERT INTO ai_conversations (id) VALUES (?1)",
            [conversation],
        )
        .unwrap();
    before
        .execute(
            "INSERT INTO ai_attempts (id, conversation_id, manifest, manifest_hash, approval, authorization, reserved, status, response)
             VALUES (?1, ?2, '{}', ?3, 'manual', '{}', 5, 'running', 'część')",
            params![attempt, conversation, "c".repeat(64)],
        )
        .unwrap();
    drop(before);

    let profile = Profile::open(&root).unwrap();
    let writer = profile.writer.lock().unwrap();
    assert_eq!(schema(&writer), SCHEMA_VERSION);
    let (status, failure, response): (String, Option<String>, String) = writer
        .query_row(
            "SELECT status, failure, response FROM ai_attempts WHERE id = ?1",
            [attempt],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(status, "interrupted");
    assert_eq!(failure.as_deref(), Some("processLost"));
    assert_eq!(response, "część");

    let backup_dir = fs::read_dir(root.join("migration-backups"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let backup = open_readonly(&backup_dir.join("profile.sqlite3")).unwrap();
    assert_eq!(schema(&backup), 5);
}

#[test]
fn actual_spend_migration_upgrades_v6_and_preserves_open_and_settled_ledger() {
    let temporary = tempfile::tempdir().unwrap();
    let root = temporary.path().join("profile");
    create_private_dir(&root).unwrap();
    create_private_dir(&root.join("objects")).unwrap();
    let before = Connection::open(root.join("profile.sqlite3")).unwrap();
    for (index, migration) in MIGRATIONS[..6].iter().enumerate() {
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
    let session = "44444444-4444-4444-8444-444444444444";
    let conv = "55555555-5555-4555-8555-555555555555";
    let settled = "66666666-6666-4666-8666-666666666666";
    let running = "77777777-7777-4777-8777-777777777777";
    before
        .execute(
            "INSERT INTO ai_sessions (id, budget, debited) VALUES (?1, 100, 35)",
            [session],
        )
        .unwrap();
    before
        .execute("INSERT INTO ai_conversations (id) VALUES (?1)", [conv])
        .unwrap();
    before
        .execute(
            "INSERT INTO ai_attempts (id, conversation_id, manifest, manifest_hash, approval,
                 authorization, reserved, released, status, session_id)
             VALUES (?1, ?2, '{}', ?3, 'manual', '{}', 20, 5, 'complete', ?4)",
            params![settled, conv, "a".repeat(64), session],
        )
        .unwrap();
    before
        .execute(
            "INSERT INTO ai_attempts (id, conversation_id, manifest, manifest_hash, approval,
                 authorization, reserved, released, status, session_id)
             VALUES (?1, ?2, '{}', ?3, 'manual', '{}', 20, 0, 'running', ?4)",
            params![running, conv, "b".repeat(64), session],
        )
        .unwrap();
    drop(before);

    // Opening migrates v6 -> v7 (backfilling open_reserved=20, actual_spent=15)
    // and then recover_after_restart transitions the running attempt (20) to actual_spent=35, open_reserved=0.
    let profile = Profile::open(&root).unwrap();
    let writer = profile.writer.lock().unwrap();
    assert_eq!(schema(&writer), SCHEMA_VERSION);
    let (actual_spent, open_reserved, confirmed_spent, conservative_spent): (i64, i64, i64, i64) =
        writer
            .query_row(
                "SELECT actual_spent, open_reserved, confirmed_spent, conservative_spent FROM ai_sessions WHERE id = ?1",
                [session],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap();
    assert_eq!(actual_spent, 35);
    assert_eq!(open_reserved, 0);
    assert_eq!(confirmed_spent + conservative_spent, actual_spent);

    let (settled_cost, settled_kind): (i64, String) = writer
        .query_row(
            "SELECT actual_cost, cost_kind FROM ai_attempts WHERE id = ?1",
            [settled],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    let (running_cost, running_kind): (i64, String) = writer
        .query_row(
            "SELECT actual_cost, cost_kind FROM ai_attempts WHERE id = ?1",
            [running],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(settled_cost, 15);
    assert_eq!(settled_kind, "conservative");
    assert_eq!(running_cost, 20);
    assert_eq!(running_kind, "conservative");
}

#[test]
fn cost_kind_migration_0008_classifies_incomplete_and_non_final_usage_conservatively() {
    let temporary = tempfile::tempdir().unwrap();
    let root = temporary.path().join("profile");
    create_private_dir(&root).unwrap();
    create_private_dir(&root.join("objects")).unwrap();
    let before = Connection::open(root.join("profile.sqlite3")).unwrap();
    for (index, migration) in MIGRATIONS[..7].iter().enumerate() {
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

    let session = "11111111-1111-4111-8111-111111111111";
    let conv = "22222222-2222-4222-8222-222222222222";
    let consent = "33333333-3333-4333-8333-333333333333";
    before
        .execute(
            "INSERT INTO ai_sessions (id, budget, debited, actual_spent, open_reserved)
             VALUES (?1, 1000, 320, 320, 0)",
            [session],
        )
        .unwrap();
    before
        .execute("INSERT INTO ai_conversations (id) VALUES (?1)", [conv])
        .unwrap();
    before
        .execute(
            "INSERT INTO ai_consents (id, conversation_id, session_id, target, authorized_sources,
                 effective_sources, per_attempt, total, debited, actual_spent, open_reserved)
             VALUES (?1, ?2, ?3, '{}', '[]', '[]', 200, 1000, 320, 320, 0)",
            params![consent, conv, session],
        )
        .unwrap();

    // Cases:
    // 1. Complete + valid final usage -> confirmed (actual_cost = 40)
    // 2. Complete + non-final usage (final=false) -> conservative (actual_cost = 50)
    // 3. Complete + missing outputTokens (null) -> conservative (actual_cost = 60)
    // 4. Limited + missing inputTokens (null) -> conservative (actual_cost = 70)
    // 5. Complete + malformed non-JSON usage -> conservative (actual_cost = 30)
    // 6. Complete + unpriced manifest (price_version: null) -> conservative (actual_cost = 25)
    // 7. Cancelled before start (reserved=40, released=40, actual_cost=0) -> confirmed (0)
    // 8. Cancelled after start with 0 reserve (reserved=0, released=0) -> conservative (0)
    // 9. Failed with authoritative overrun (actual_cost=45 > reserved=20, final usage) -> confirmed (45)
    type AttemptRow<'a> = (&'a str, &'a str, &'a str, i64, i64, i64, Option<&'a str>);
    let cases: [AttemptRow<'_>; 9] = [
        (
            "a0000000-0000-4000-8000-000000000001",
            "complete",
            r#"{"price_version":"2026-12-12"}"#,
            50,
            10,
            40,
            Some(r#"{"inputTokens":120,"outputTokens":80,"imageUnits":null,"final":true}"#),
        ),
        (
            "a0000000-0000-4000-8000-000000000002",
            "complete",
            r#"{"price_version":"2026-12-12"}"#,
            50,
            0,
            50,
            Some(r#"{"inputTokens":120,"outputTokens":80,"imageUnits":null,"final":false}"#),
        ),
        (
            "a0000000-0000-4000-8000-000000000003",
            "complete",
            r#"{"price_version":"2026-12-12"}"#,
            60,
            0,
            60,
            Some(r#"{"inputTokens":120,"outputTokens":null,"imageUnits":null,"final":true}"#),
        ),
        (
            "a0000000-0000-4000-8000-000000000004",
            "limited",
            r#"{"price_version":"2026-12-12"}"#,
            70,
            0,
            70,
            Some(r#"{"inputTokens":null,"outputTokens":80,"imageUnits":null,"final":true}"#),
        ),
        (
            "a0000000-0000-4000-8000-000000000005",
            "complete",
            r#"{"price_version":"2026-12-12"}"#,
            30,
            0,
            30,
            Some("{broken-json"),
        ),
        (
            "a0000000-0000-4000-8000-000000000006",
            "complete",
            r#"{"price_version":null}"#,
            25,
            0,
            25,
            Some(r#"{"inputTokens":10,"outputTokens":10,"imageUnits":null,"final":true}"#),
        ),
        (
            "a0000000-0000-4000-8000-000000000007",
            "cancelled",
            r#"{"price_version":"2026-12-12"}"#,
            40,
            40,
            0,
            None,
        ),
        (
            "a0000000-0000-4000-8000-000000000008",
            "cancelled",
            r#"{"price_version":"local-free"}"#,
            0,
            0,
            0,
            None,
        ),
        (
            "a0000000-0000-4000-8000-000000000009",
            "failed",
            r#"{"price_version":"2026-12-12"}"#,
            20,
            0,
            45,
            Some(r#"{"inputTokens":200,"outputTokens":150,"imageUnits":null,"final":true}"#),
        ),
    ];

    for (idx, (id, status, manifest, reserved, released, actual_cost, usage)) in
        cases.iter().enumerate()
    {
        before
            .execute(
                "INSERT INTO ai_attempts (id, conversation_id, manifest, manifest_hash, approval,
                     authorization, reserved, released, actual_cost, status, usage, session_id, consent_id)
                 VALUES (?1, ?2, ?3, ?4, 'manual', '{}', ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    id,
                    conv,
                    manifest,
                    format!("{idx:064x}"),
                    reserved,
                    released,
                    actual_cost,
                    status,
                    usage,
                    session,
                    consent
                ],
            )
            .unwrap();
    }
    drop(before);

    let profile = Profile::open(&root).unwrap();
    let writer = profile.writer.lock().unwrap();
    assert_eq!(schema(&writer), SCHEMA_VERSION);

    let expected = [
        ("a0000000-0000-4000-8000-000000000001", "confirmed"),
        ("a0000000-0000-4000-8000-000000000002", "conservative"),
        ("a0000000-0000-4000-8000-000000000003", "conservative"),
        ("a0000000-0000-4000-8000-000000000004", "conservative"),
        ("a0000000-0000-4000-8000-000000000005", "conservative"),
        ("a0000000-0000-4000-8000-000000000006", "conservative"),
        ("a0000000-0000-4000-8000-000000000007", "confirmed"),
        ("a0000000-0000-4000-8000-000000000008", "conservative"),
        ("a0000000-0000-4000-8000-000000000009", "confirmed"),
    ];
    for (id, want) in expected {
        let got: String = writer
            .query_row(
                "SELECT cost_kind FROM ai_attempts WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(got, want, "wrong cost_kind for attempt {id}");
    }

    // Confirmed = 40 (case 1) + 0 (case 7) + 45 (case 9) = 85; conservative = 320 - 85 = 235.
    for table in ["ai_sessions", "ai_consents"] {
        let sql = format!("SELECT actual_spent, confirmed_spent, conservative_spent FROM {table}");
        let (actual, confirmed, conservative): (i64, i64, i64) = writer
            .query_row(&sql, [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap();
        assert_eq!(actual, 320);
        assert_eq!(confirmed, 85);
        assert_eq!(conservative, 235);
        assert_eq!(confirmed + conservative, actual);
    }
}

#[test]
fn migration_0009_upgrades_existing_v10_schema_8_db_preserves_notes_and_reclassifies_costs() {
    let temporary = tempfile::tempdir().unwrap();
    let root = temporary.path().join("profile");
    create_private_dir(&root).unwrap();
    create_private_dir(&root.join("objects")).unwrap();

    // Build an existing v10 database at schema version 8 using immutable migrations 1..=8.
    let before = Connection::open(root.join("profile.sqlite3")).unwrap();
    for (index, migration) in MIGRATIONS[..7].iter().enumerate() {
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

    // Seed user note + folder + v7 incomplete usage attempt BEFORE applying v10 migration 0008.
    before
        .execute(
            "INSERT INTO folders (id, name) VALUES ('f0000000-0000-4000-8000-000000000001', 'Analiza')",
            [],
        )
        .unwrap();
    before
        .execute(
            "INSERT INTO notes (id, title, folder_id) VALUES ('n0000000-0000-4000-8000-000000000001', 'Notatka użytkownika', 'f0000000-0000-4000-8000-000000000001')",
            [],
        )
        .unwrap();
    before
        .execute(
            "INSERT INTO note_working_copies (note_id, latex, generation) VALUES ('n0000000-0000-4000-8000-000000000001', 'Treść zachowana', 1)",
            [],
        )
        .unwrap();

    let session = "41111111-1111-4111-8111-111111111111";
    let conv = "42222222-2222-4222-8222-222222222222";
    before
        .execute(
            "INSERT INTO ai_sessions (id, budget, debited, actual_spent, open_reserved)
             VALUES (?1, 500, 110, 110, 0)",
            [session],
        )
        .unwrap();
    before
        .execute("INSERT INTO ai_conversations (id) VALUES (?1)", [conv])
        .unwrap();
    // Incomplete usage (outputTokens: null) — v10 migration 0008 wrongly marks this 'confirmed'.
    before
        .execute(
            "INSERT INTO ai_attempts (id, conversation_id, manifest, manifest_hash, approval,
                 authorization, reserved, released, actual_cost, status, usage, session_id)
             VALUES ('b0000000-0000-4000-8000-000000000001', ?1, '{\"price_version\":\"2026-12-12\"}',
                 ?2, 'manual', '{}', 60, 0, 60, 'complete',
                 '{\"inputTokens\":100,\"outputTokens\":null,\"final\":true}', ?3)",
            params![conv, "1".repeat(64), session],
        )
        .unwrap();
    // Complete valid final usage — remains 'confirmed'.
    before
        .execute(
            "INSERT INTO ai_attempts (id, conversation_id, manifest, manifest_hash, approval,
                 authorization, reserved, released, actual_cost, status, usage, session_id)
             VALUES ('b0000000-0000-4000-8000-000000000002', ?1, '{\"price_version\":\"2026-12-12\"}',
                 ?2, 'manual', '{}', 60, 10, 50, 'complete',
                 '{\"inputTokens\":100,\"outputTokens\":40,\"final\":true}', ?3)",
            params![conv, "2".repeat(64), session],
        )
        .unwrap();

    // Apply immutable v10 migration 0008 exactly as shipped in commit 0670dcf.
    let m8 = MIGRATIONS[7];
    before.execute_batch(m8).unwrap();
    before
        .execute(
            "INSERT INTO schema_migrations (version, checksum) VALUES (8, ?1)",
            [migration_checksum(m8)],
        )
        .unwrap();
    before.pragma_update(None, "user_version", 8i64).unwrap();

    // Confirm v10 migration 0008 indeed had the misclassification before v9 runs.
    let pre_kind: String = before
        .query_row(
            "SELECT cost_kind FROM ai_attempts WHERE id = 'b0000000-0000-4000-8000-000000000001'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(pre_kind, "confirmed");
    drop(before);

    // Opening with current Profile::open must upgrade 8 -> 9 cleanly, keep notes, and fix cost_kind.
    let profile = Profile::open(&root).unwrap();
    let writer = profile.writer.lock().unwrap();
    assert_eq!(schema(&writer), SCHEMA_VERSION);

    let title: String = writer
        .query_row(
            "SELECT title FROM notes WHERE id = 'n0000000-0000-4000-8000-000000000001'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(title, "Notatka użytkownika");

    let post_incomplete: String = writer
        .query_row(
            "SELECT cost_kind FROM ai_attempts WHERE id = 'b0000000-0000-4000-8000-000000000001'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let post_valid: String = writer
        .query_row(
            "SELECT cost_kind FROM ai_attempts WHERE id = 'b0000000-0000-4000-8000-000000000002'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(post_incomplete, "conservative");
    assert_eq!(post_valid, "confirmed");

    let (confirmed, conservative): (i64, i64) = writer
        .query_row(
            "SELECT confirmed_spent, conservative_spent FROM ai_sessions WHERE id = ?1",
            [session],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(confirmed, 50);
    assert_eq!(conservative, 60);

    // Backup for schema-8 must exist.
    let backups: Vec<_> = fs::read_dir(root.join("migration-backups"))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("schema-8-"))
        .collect();
    assert_eq!(backups.len(), 1);
}

/// Verbatim historical `0008_ai_cost_kind.sql` shipped in superseded commit `4dc9697`,
/// used solely to prove real schema-8 -> schema-9 upgrade compatibility without
/// modifying any committed migration file.
const HISTORICAL_4DC9697_MIGRATION_0008: &str = "\
-- Distinguish provider-confirmed actual costs from conservatively retained
-- reservations on failed, interrupted, or post-start cancelled attempts (v10/v10.1).
ALTER TABLE ai_attempts ADD COLUMN cost_kind TEXT CHECK (cost_kind IS NULL OR cost_kind IN ('confirmed', 'conservative'));

ALTER TABLE ai_sessions ADD COLUMN confirmed_spent INTEGER NOT NULL DEFAULT 0 CHECK (confirmed_spent >= 0);
ALTER TABLE ai_sessions ADD COLUMN conservative_spent INTEGER NOT NULL DEFAULT 0 CHECK (conservative_spent >= 0);

ALTER TABLE ai_consents ADD COLUMN confirmed_spent INTEGER NOT NULL DEFAULT 0 CHECK (confirmed_spent >= 0);
ALTER TABLE ai_consents ADD COLUMN conservative_spent INTEGER NOT NULL DEFAULT 0 CHECK (conservative_spent >= 0);

-- Classify historical attempts fail-closed: only treat usage-based settlements
-- as 'confirmed' when the stored usage JSON is a valid object carrying an
-- authoritative final report (`final == true`) with non-negative integer
-- `inputTokens` and `outputTokens` (matching `Provider::settle_usage`), or
-- when a paid reservation was fully refunded before HTTP dispatch.
UPDATE ai_attempts
SET cost_kind = CASE
    WHEN status IN ('complete', 'limited')
         AND usage IS NOT NULL
         AND json_valid(usage) = 1
         AND json_type(usage) = 'object'
         AND json_type(usage, '$.final') = 'true'
         AND json_type(usage, '$.inputTokens') = 'integer'
         AND json_extract(usage, '$.inputTokens') >= 0
         AND json_type(usage, '$.outputTokens') = 'integer'
         AND json_extract(usage, '$.outputTokens') >= 0
         AND (
             NOT (json_valid(manifest) = 1 AND json_type(manifest) = 'object')
             OR COALESCE(json_type(manifest, '$.price_version'), '') != 'null'
         )
         THEN 'confirmed'
    WHEN actual_cost IS NOT NULL
         AND actual_cost > reserved
         AND usage IS NOT NULL
         AND json_valid(usage) = 1
         AND json_type(usage) = 'object'
         AND json_type(usage, '$.final') = 'true'
         AND json_type(usage, '$.inputTokens') = 'integer'
         AND json_extract(usage, '$.inputTokens') >= 0
         AND json_type(usage, '$.outputTokens') = 'integer'
         AND json_extract(usage, '$.outputTokens') >= 0
         THEN 'confirmed'
    WHEN status = 'cancelled' AND reserved > 0 AND released = reserved THEN 'confirmed'
    ELSE 'conservative'
END
WHERE status != 'running';

UPDATE ai_sessions
SET confirmed_spent = MIN(
        actual_spent,
        COALESCE(
            (SELECT SUM(COALESCE(actual_cost, 0)) FROM ai_attempts
             WHERE ai_attempts.session_id = ai_sessions.id AND ai_attempts.cost_kind = 'confirmed'),
            0
        )
    );

UPDATE ai_sessions
SET conservative_spent = MAX(0, actual_spent - confirmed_spent);

UPDATE ai_consents
SET confirmed_spent = MIN(
        actual_spent,
        COALESCE(
            (SELECT SUM(COALESCE(actual_cost, 0)) FROM ai_attempts
             WHERE ai_attempts.consent_id = ai_consents.id AND ai_attempts.cost_kind = 'confirmed'),
            0
        )
    );

UPDATE ai_consents
SET conservative_spent = MAX(0, actual_spent - confirmed_spent);
";

#[test]
fn migration_0009_accepts_superseded_4dc9697_v8_checksum_and_rejects_tampered_checksum() {
    // Verify the embedded historical SQL matches commit 4dc9697 byte-for-byte.
    let real_4dc9697_checksum = migration_checksum(HISTORICAL_4DC9697_MIGRATION_0008);
    assert_eq!(
        real_4dc9697_checksum,
        SUPERSEDED_V10_1_MIGRATION_0008_CHECKSUM
    );

    // 1. Database created with the ACTUAL historical 4dc9697 migration 0008 upgrades 8 -> 9 cleanly.
    let temporary = tempfile::tempdir().unwrap();
    let root = temporary.path().join("profile-4dc9697");
    create_private_dir(&root).unwrap();
    create_private_dir(&root.join("objects")).unwrap();
    let before = Connection::open(root.join("profile.sqlite3")).unwrap();
    for (index, migration) in MIGRATIONS[..7].iter().enumerate() {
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

    // Seed realistic user data + AI ledger entries prior to applying historical 4dc9697 migration 0008.
    before
        .execute(
            "INSERT INTO folders (id, name) VALUES ('f4dc9697-0000-4000-8000-000000000001', 'Tablice')",
            [],
        )
        .unwrap();
    before
        .execute(
            "INSERT INTO notes (id, title, folder_id) VALUES ('n4dc9697-0000-4000-8000-000000000001', 'Notatka z 4dc9697', 'f4dc9697-0000-4000-8000-000000000001')",
            [],
        )
        .unwrap();
    before
        .execute(
            "INSERT INTO note_working_copies (note_id, latex, generation) VALUES ('n4dc9697-0000-4000-8000-000000000001', 'Zachowana z commitu 4dc9697.', 2)",
            [],
        )
        .unwrap();
    let session = "51111111-1111-4111-8111-111111111111";
    let consent = "52222222-2222-4222-8222-222222222222";
    let conv = "53333333-3333-4333-8333-333333333333";
    before
        .execute(
            "INSERT INTO ai_sessions (id, budget, debited, actual_spent, open_reserved)
             VALUES (?1, 500, 125, 125, 0)",
            [session],
        )
        .unwrap();
    before
        .execute("INSERT INTO ai_conversations (id) VALUES (?1)", [conv])
        .unwrap();
    before
        .execute(
            "INSERT INTO ai_consents (id, conversation_id, session_id, target, authorized_sources,
                 effective_sources, per_attempt, total, debited, actual_spent, open_reserved)
             VALUES (?1, ?2, ?3, '{}', '[]', '[]', 200, 500, 125, 125, 0)",
            params![consent, conv, session],
        )
        .unwrap();
    // Valid final usage (45) -> confirmed
    before
        .execute(
            "INSERT INTO ai_attempts (id, conversation_id, manifest, manifest_hash, approval,
                 authorization, reserved, released, actual_cost, status, usage, session_id, consent_id)
             VALUES ('c0000000-0000-4000-8000-000000000001', ?1, '{\"price_version\":\"2026-12-12\"}',
                 ?2, 'manual', '{}', 50, 5, 45, 'complete',
                 '{\"inputTokens\":100,\"outputTokens\":50,\"final\":true}', ?3, ?4)",
            params![conv, "a".repeat(64), session, consent],
        )
        .unwrap();
    // Incomplete usage (outputTokens: null, 55) -> conservative
    before
        .execute(
            "INSERT INTO ai_attempts (id, conversation_id, manifest, manifest_hash, approval,
                 authorization, reserved, released, actual_cost, status, usage, session_id, consent_id)
             VALUES ('c0000000-0000-4000-8000-000000000002', ?1, '{\"price_version\":\"2026-12-12\"}',
                 ?2, 'manual', '{}', 55, 0, 55, 'complete',
                 '{\"inputTokens\":100,\"outputTokens\":null,\"final\":true}', ?3, ?4)",
            params![conv, "b".repeat(64), session, consent],
        )
        .unwrap();
    // Missing price_version (null, 25) -> conservative
    before
        .execute(
            "INSERT INTO ai_attempts (id, conversation_id, manifest, manifest_hash, approval,
                 authorization, reserved, released, actual_cost, status, usage, session_id, consent_id)
             VALUES ('c0000000-0000-4000-8000-000000000003', ?1, '{\"price_version\":null}',
                 ?2, 'manual', '{}', 25, 0, 25, 'complete',
                 '{\"inputTokens\":10,\"outputTokens\":10,\"final\":true}', ?3, ?4)",
            params![conv, "c".repeat(64), session, consent],
        )
        .unwrap();

    // Execute the ACTUAL historical 4dc9697 migration 0008 SQL!
    before
        .execute_batch(HISTORICAL_4DC9697_MIGRATION_0008)
        .unwrap();
    before
        .execute(
            "INSERT INTO schema_migrations (version, checksum) VALUES (8, ?1)",
            [&real_4dc9697_checksum],
        )
        .unwrap();
    before.pragma_update(None, "user_version", 8i64).unwrap();
    drop(before);

    // Upgrade 8 -> 9 via Profile::open must succeed, create backup, preserve notes and keep exact cost totals.
    let profile = Profile::open(&root).unwrap();
    {
        let writer = profile.writer.lock().unwrap();
        assert_eq!(schema(&writer), SCHEMA_VERSION);
        let (title, latex): (String, String) = writer
            .query_row(
                "SELECT n.title, w.latex FROM notes n JOIN note_working_copies w ON w.note_id = n.id
                 WHERE n.id = 'n4dc9697-0000-4000-8000-000000000001'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(title, "Notatka z 4dc9697");
        assert_eq!(latex, "Zachowana z commitu 4dc9697.");

        for (id, want) in [
            ("c0000000-0000-4000-8000-000000000001", "confirmed"),
            ("c0000000-0000-4000-8000-000000000002", "conservative"),
            ("c0000000-0000-4000-8000-000000000003", "conservative"),
        ] {
            let got: String = writer
                .query_row(
                    "SELECT cost_kind FROM ai_attempts WHERE id = ?1",
                    [id],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(
                got, want,
                "wrong cost_kind after 4dc9697 -> v9 upgrade for {id}"
            );
        }
        for table in ["ai_sessions", "ai_consents"] {
            let sql =
                format!("SELECT actual_spent, confirmed_spent, conservative_spent FROM {table}");
            let (actual, confirmed, conservative): (i64, i64, i64) = writer
                .query_row(&sql, [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .unwrap();
            assert_eq!((actual, confirmed, conservative), (125, 45, 80));
        }
    }
    let backups: Vec<_> = fs::read_dir(root.join("migration-backups"))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("schema-8-"))
        .collect();
    assert_eq!(backups.len(), 1);
    drop(profile);

    // Re-opening upgraded database is idempotent.
    let reopened = Profile::open(&root).unwrap();
    assert_eq!(schema(&reopened.writer.lock().unwrap()), SCHEMA_VERSION);
    drop(reopened);

    // 2. Arbitrary tampered checksum at version 8 is still strictly rejected fail-closed.
    let root_bad = temporary.path().join("profile-tampered");
    create_private_dir(&root_bad).unwrap();
    create_private_dir(&root_bad.join("objects")).unwrap();
    let bad = Connection::open(root_bad.join("profile.sqlite3")).unwrap();
    for (index, migration) in MIGRATIONS[..8].iter().enumerate() {
        let version = (index + 1) as i64;
        bad.execute_batch(migration).unwrap();
        let checksum = if version == 8 {
            "f".repeat(64)
        } else {
            migration_checksum(migration)
        };
        bad.execute(
            "INSERT INTO schema_migrations (version, checksum) VALUES (?1, ?2)",
            params![version, checksum],
        )
        .unwrap();
        bad.pragma_update(None, "user_version", version).unwrap();
    }
    drop(bad);

    assert!(matches!(
        Profile::open(&root_bad),
        Err(ProfileError::InvalidSchema)
    ));
}

#[test]
fn migration_0010_preserves_tree_history_pdf_and_backup() {
    let temporary = tempfile::tempdir().unwrap();
    let root = temporary.path().join("profile");
    create_private_dir(&root).unwrap();
    create_private_dir(&root.join("objects")).unwrap();
    let before = Connection::open(root.join("profile.sqlite3")).unwrap();
    for (index, migration) in MIGRATIONS[..9].iter().enumerate() {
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
    let bytes = b"%PDF-1.0\nsynthetic v7 fixture";
    let hash = hex_digest(&Sha256::digest(bytes));
    fs::write(root.join("objects").join(&hash), bytes).unwrap();
    let document = "91a96841-8ce7-4231-ae8a-b2b9f1c98a24";
    before
        .execute(
            "INSERT INTO assets (hash,mime,bytes) VALUES (?1,'application/pdf',?2)",
            params![hash, bytes.len() as i64],
        )
        .unwrap();
    before
        .execute(
            "INSERT INTO documents (id,asset_hash,title) VALUES (?1,?2,'Książka v7')",
            params![document, hash],
        )
        .unwrap();
    before
        .execute(
            "INSERT INTO pdf_positions (document_id, page, zoom, rotation) VALUES (?1, 7, 125, 90)",
            [document],
        )
        .unwrap();

    before
        .execute_batch(
            "INSERT INTO folders(id,name) VALUES ('f','Algebra');
        INSERT INTO folders(id,name,parent_id) VALUES ('g','Macierze','f');
        UPDATE notes SET folder_id='g';
        UPDATE documents SET folder_id='g';
        INSERT INTO note_revisions(note_id,rev,ordinal,latex,generation,operation_id,reason,template_version)
          SELECT id,'r',1,'Wzór',3,'op','save',1 FROM notes;
        UPDATE notes SET head_rev='r';",
        )
        .unwrap();
    drop(before);
    let profile = Profile::open(&root).unwrap();
    let db = profile.writer.lock().unwrap();
    assert_eq!(schema(&db), 10);
    assert_eq!(
        db.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
            row.get::<_, i64>(0)
        })
        .unwrap(),
        0
    );
    let backup_dir = fs::read_dir(root.join("migration-backups"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let backup = open_readonly(&backup_dir.join("profile.sqlite3")).unwrap();
    assert_eq!(schema(&backup), 9);
    for reader in [&*db, &backup] {
        let preserved:bool=reader.query_row("SELECT EXISTS(SELECT 1 FROM folders f
            JOIN notes n ON n.folder_id=f.id JOIN documents d ON d.folder_id=f.id
            JOIN note_revisions r ON r.note_id=n.id AND r.rev=n.head_rev
            JOIN pdf_positions p ON p.document_id=d.id
            WHERE f.parent_id='f' AND f.name='Macierze' AND r.latex='Wzór' AND d.id=?1 AND p.page=7 AND d.asset_hash=?2
            AND n.id='11111111-1111-4111-8111-111111111111')",params![document,hash], |row|row.get(0)).unwrap();
        assert!(preserved);
    }
    assert_eq!(crate::library::list(&db, None).unwrap().len(), 2);
    assert!(crate::library::list_trash(&db, None).unwrap().is_empty());
}
