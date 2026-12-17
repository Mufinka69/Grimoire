use super::*;
use crate::storage::Profile;

fn new_note(db: &mut Connection) -> Note {
    create_note(
        db,
        NewNote {
            title: "Notatka".into(),
            folder_id: None,
        },
    )
    .unwrap()
}

fn edit(note: &Note, source: &str, checkpoint: bool) -> SaveNote {
    SaveNote {
        note_id: note.item.id.clone(),
        expected_generation: note.generation,
        operation_id: Uuid::new_v4().to_string(),
        source: source.into(),
        checkpoint,
        title: None,
        folder_id: None,
    }
}

fn retry(input: &SaveNote) -> SaveNote {
    serde_json::from_slice(&serde_json::to_vec(input).unwrap()).unwrap()
}

#[test]
fn saves_and_retries_durably_without_multiplying_checkpoints() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profile");
    let profile = Profile::open(&path).unwrap();
    let mut db = profile.writer.lock().unwrap();
    let note = new_note(&mut db);
    let stale = edit(&note, "stara treść", false);
    let first = save_note(&mut db, edit(&note, "Pierwsza treść", false)).unwrap();
    let source = "Łódź i ciąg zbieżny\n$x_{n} \\to 0$\n";
    let last = edit(&first, source, false);
    save_note(&mut db, retry(&last)).unwrap();
    assert!(list_revisions(&db, &note.item.id, None).unwrap().is_empty());
    assert!(
        matches!(save_note(&mut db, stale), Err(Error::GenerationConflict(current)) if current.source == source)
    );
    drop(db);
    drop(profile);

    let profile = Profile::open(&path).unwrap();
    let mut db = profile.writer.lock().unwrap();
    let reopened = open_note(&db, &note.item.id).unwrap();
    assert_eq!(reopened.source, source);
    assert_eq!(reopened.generation, 2);
    assert_eq!(save_note(&mut db, retry(&last)).unwrap().generation, 2);

    let mut changed_retry = retry(&last);
    changed_retry.checkpoint = true;
    assert!(matches!(
        save_note(&mut db, changed_retry),
        Err(Error::OperationReused)
    ));

    let checkpoint = edit(&reopened, source, true);
    for input in [
        retry(&checkpoint),
        checkpoint,
        edit(&reopened, source, true),
    ] {
        assert_eq!(save_note(&mut db, input).unwrap().generation, 2);
    }
    let history = list_revisions(&db, &note.item.id, None).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].source, source);
}

#[test]
fn restore_rolls_back_after_an_interrupted_history_write_and_can_retry() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let mut db = profile.writer.lock().unwrap();
    let note = new_note(&mut db);
    let first = save_note(&mut db, edit(&note, "Łódź", true)).unwrap();
    let current = save_note(&mut db, edit(&first, "Kraków", false)).unwrap();
    let history = list_revisions(&db, &note.item.id, None).unwrap();
    let input = RestoreNote {
        note_id: note.item.id.clone(),
        revision_id: history[0].id.clone(),
        expected_generation: current.generation,
        operation_id: Uuid::new_v4().to_string(),
    };
    let encoded = serde_json::to_vec(&input).unwrap();
    db.execute_batch(
        "CREATE TEMP TRIGGER fail_restore BEFORE INSERT ON note_revisions
         WHEN NEW.reason = 'restore' BEGIN SELECT RAISE(ABORT, 'interrupted'); END;",
    )
    .unwrap();
    assert!(matches!(
        restore_note(&mut db, input),
        Err(Error::StorageUnavailable)
    ));
    assert_eq!(open_note(&db, &note.item.id).unwrap().source, "Kraków");
    assert_eq!(list_revisions(&db, &note.item.id, None).unwrap().len(), 1);
    assert_eq!(search(&db, "Kraków", None).unwrap().len(), 1);
    assert!(search(&db, "Łódź", None).unwrap().is_empty());

    db.execute_batch("DROP TRIGGER fail_restore;").unwrap();
    for _ in 0..2 {
        let restored = restore_note(&mut db, serde_json::from_slice(&encoded).unwrap()).unwrap();
        assert_eq!(restored.source, "Łódź");
        assert_eq!(restored.generation, current.generation + 1);
    }
    let history = list_revisions(&db, &note.item.id, None).unwrap();
    let sources: Vec<_> = history
        .iter()
        .map(|revision| revision.source.as_str())
        .collect();
    assert_eq!(sources, ["Łódź", "Kraków", "Łódź"]);
    assert_eq!(search(&db, "Łódź", None).unwrap().len(), 1);
    assert!(search(&db, "Kraków", None).unwrap().is_empty());
}

#[test]
fn searches_updated_working_copy_and_denies_folder_cycles() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profile");
    let profile = Profile::open(&path).unwrap();
    let mut db = profile.writer.lock().unwrap();
    let parent = create_folder(
        &db,
        NewFolder {
            title: "Studia".into(),
            parent_id: None,
        },
    )
    .unwrap();
    let child = create_folder(
        &db,
        NewFolder {
            title: "Matematyka".into(),
            parent_id: Some(parent.id.clone()),
        },
    )
    .unwrap();
    assert!(matches!(
        move_folder(
            &mut db,
            MoveFolder {
                folder_id: parent.id,
                parent_id: Some(child.id.clone())
            }
        ),
        Err(Error::FolderCycle)
    ));
    let note = new_note(&mut db);
    let first = save_note(&mut db, edit(&note, "Poprzednia treść", false)).unwrap();
    let source = "Ciąg zbieżny, $a_n$.\n";
    let mut input = edit(&first, source, false);
    input.title = Some("Ćwiczenia".into());
    input.folder_id = Some(Some(child.id.clone()));
    save_note(&mut db, input).unwrap();
    drop(db);
    drop(profile);

    let profile = Profile::open(&path).unwrap();
    let db = profile.writer.lock().unwrap();
    assert!(search(&db, "Poprzednia treść", None).unwrap().is_empty());
    assert!(search(&db, "Notatka", None).unwrap().is_empty());
    assert!(search(&db, "\" OR (", None).unwrap().is_empty());
    for query in ["ciąg zbieżny", "ćwiczenia"] {
        let results = search(&db, query, None).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, note.item.id);
        assert_eq!(results[0].folder_id.as_deref(), Some(child.id.as_str()));
        assert_eq!(open_note(&db, &results[0].id).unwrap().source, source);
    }
}

#[test]
fn disk_full_preserves_acknowledged_copy_and_permits_the_same_retry() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let mut db = profile.writer.lock().unwrap();
    let note = new_note(&mut db);
    let first = save_note(&mut db, edit(&note, "Ostatni potwierdzony zapis", true)).unwrap();
    let limit: i64 = db
        .pragma_query_value(None, "page_count", |row| row.get(0))
        .unwrap();
    db.pragma_update(None, "max_page_count", limit).unwrap();

    let source = "Następny zapis o długiej treści. ".repeat(20_000);
    let input = edit(&first, &source, true);
    assert!(matches!(
        save_note(&mut db, retry(&input)),
        Err(Error::StorageFull)
    ));
    let stored = open_note(&db, &note.item.id).unwrap();
    assert_eq!(stored.source, first.source);
    assert_eq!(stored.generation, first.generation);
    assert_eq!(list_revisions(&db, &note.item.id, None).unwrap().len(), 1);
    assert!(search(&db, "następny", None).unwrap().is_empty());

    db.pragma_update(None, "max_page_count", 1_000_000).unwrap();
    assert_eq!(save_note(&mut db, input).unwrap().source, source);
}

#[test]
fn trash_is_reversible_and_never_orphans_children() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let mut db = profile.writer.lock().unwrap();
    let folder = create_folder(
        &db,
        NewFolder {
            title: "Test".into(),
            parent_id: None,
        },
    )
    .unwrap();
    rename_folder(&db, &folder.id, "Teoria").unwrap();
    let note = create_note(
        &mut db,
        NewNote {
            title: "Miara".into(),
            folder_id: Some(folder.id.clone()),
        },
    )
    .unwrap();
    let saved = save_note(&mut db, edit(&note, "Stieltjes", true)).unwrap();
    let folder_change = |trashed| TrashChange {
        id: folder.id.clone(),
        kind: EntryKind::Folder,
        trashed,
    };
    let note_change = |trashed| TrashChange {
        id: note.item.id.clone(),
        kind: EntryKind::Note,
        trashed,
    };
    assert!(matches!(
        set_trashed(&mut db, folder_change(true)),
        Err(Error::NotEmpty)
    ));
    set_trashed(&mut db, note_change(true)).unwrap();
    assert!(search(&db, "Stieltjes", None).unwrap().is_empty());
    assert!(open_note(&db, &note.item.id).is_err());
    assert!(list_revisions(&db, &note.item.id, None).is_err());
    set_trashed(&mut db, folder_change(true)).unwrap();
    assert!(matches!(
        set_trashed(&mut db, note_change(false)),
        Err(Error::ParentTrashed)
    ));
    assert_eq!(list_trash(&db, None).unwrap().len(), 2);
    set_trashed(&mut db, folder_change(false)).unwrap();
    set_trashed(&mut db, note_change(false)).unwrap();
    assert_eq!(list_folders(&db, None).unwrap()[0].title, "Teoria");
    assert_eq!(search(&db, "Stieltjes", None).unwrap()[0].id, note.item.id);
    assert_eq!(
        list_revisions(&db, &note.item.id, None).unwrap()[0].source,
        saved.source
    );
}

#[test]
fn trash_cancels_index_and_hides_pdf_hits_until_restore() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let mut db = profile.writer.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    db.execute(
        "INSERT INTO assets(hash,mime,bytes) VALUES (?1,'application/pdf',10)",
        ["a".repeat(64)],
    )
    .unwrap();
    db.execute(
        "INSERT INTO documents(id,title,asset_hash) SELECT ?1,'Książka',hash FROM assets",
        [&id],
    )
    .unwrap();
    db.execute(
        "INSERT INTO pdf_index VALUES (?1,?2,2,1,'run','claim','running',1)",
        params![id, crate::pdf_index::EXTRACTION_VERSION],
    )
    .unwrap();
    db.execute("INSERT INTO pdf_pages VALUES (1,?1,1,'Granica',0)", [&id])
        .unwrap();
    db.execute(
        "INSERT INTO pdf_page_search(rowid,text) VALUES (1,'Granica')",
        [],
    )
    .unwrap();
    let count = |db: &Connection| {
        crate::pdf_index::search(db, "Granica", None, None)
            .unwrap()
            .len()
    };
    assert_eq!(count(&db), 1);
    for trashed in [true, false] {
        set_trashed(
            &mut db,
            TrashChange {
                id: id.clone(),
                kind: EntryKind::Pdf,
                trashed,
            },
        )
        .unwrap();
        assert_eq!(count(&db), usize::from(!trashed));
        assert_eq!(crate::pdf::info(&db, &id).is_err(), trashed);
    }
    assert_eq!(
        db.query_row("SELECT status FROM pdf_index", [], |row| row
            .get::<_, String>(0))
            .unwrap(),
        "cancelled"
    );
}
