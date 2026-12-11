use super::*;
use crate::storage::Profile;

const BOOK: &str = "91a96841-8ce7-4231-ae8a-b2b9f1c98a24";
const OTHER: &str = "91a96841-8ce7-4231-ae8a-b2b9f1c98a25";
const MISSING: &str = "91a96841-8ce7-4231-ae8a-b2b9f1c98a26";
const FOLDER: &str = "91a96841-8ce7-4231-ae8a-b2b9f1c98a27";
const HASH: &str = "a48e2ed10d547ee040e0e8bff57aa6bd25446270ab750942cf02fa3719a352f5";

fn seed(db: &Connection) {
    db.execute(
        "INSERT INTO folders (id, name) VALUES (?1, 'Semestr')",
        [FOLDER],
    )
    .unwrap();
    db.execute(
        "INSERT INTO assets (hash, mime, bytes) VALUES (?1, 'application/pdf', 900)",
        [HASH],
    )
    .unwrap();
    for (id, title) in [(BOOK, "Pierwotna"), (OTHER, "Algebra")] {
        db.execute(
            "INSERT INTO documents (id, asset_hash, title) VALUES (?1, ?2, ?3)",
            params![id, HASH, title],
        )
        .unwrap();
        db.execute("INSERT INTO document_search (rowid, title) SELECT rowid, title FROM documents WHERE id = ?1", [id]).unwrap();
    }
}

fn destination(page: u32, zoom: u16, rotation: u16) -> Position {
    Position {
        page,
        zoom,
        rotation,
    }
}

fn selection() -> SaveAnchors {
    let draft = |page, quote: &str| AnchorDraft {
        page,
        quote: quote.into(),
        quads: vec![[0.1, 0.1, 0.6, 0.1, 0.6, 0.15, 0.1, 0.15]],
    };
    SaveAnchors {
        document_id: BOOK.into(),
        document_version: BOOK.into(),
        operation_id: Uuid::new_v4().to_string(),
        anchors: vec![
            draft(7, "Łącznie dwa wiersze\ntekstu"),
            draft(8, "Ciąg dalszy"),
        ],
    }
}

#[test]
fn position_and_metadata_are_kept_per_document_after_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("profile");
    let first_position = destination(7, 150, 90);
    let second_position = destination(3, 80, 270);
    {
        let profile = Profile::open(&root).unwrap();
        let mut db = profile.writer.lock().unwrap();
        seed(&db);
        assert_eq!(get_position(&db, BOOK).unwrap(), None);
        assert!(matches!(get_position(&db, MISSING), Err(Error::NotFound)));
        for (document_id, position) in [(BOOK, first_position), (OTHER, second_position)] {
            save_position(
                &db,
                SavePosition {
                    document_id: document_id.into(),
                    position,
                },
            )
            .unwrap();
        }
        assert!(matches!(
            save_position(
                &db,
                SavePosition {
                    document_id: BOOK.into(),
                    position: destination(1, 251, 90),
                }
            ),
            Err(Error::InvalidInput)
        ));
        assert!(matches!(
            update_metadata(
                &mut db,
                UpdateMetadata {
                    document_id: BOOK.into(),
                    title: "Przenosiny".into(),
                    folder_id: Some(MISSING.into()),
                }
            ),
            Err(Error::NotFound)
        ));
        assert_eq!(
            crate::library::search(&db, "Pierwotna", None)
                .unwrap()
                .len(),
            1
        );
        update_metadata(
            &mut db,
            UpdateMetadata {
                document_id: BOOK.into(),
                title: "Ćwiczenia z analizy".into(),
                folder_id: Some(FOLDER.into()),
            },
        )
        .unwrap();
    }
    let profile = Profile::open(&root).unwrap();
    let db = profile.writer.lock().unwrap();
    let info = serde_json::to_value(pdf::info(&db, BOOK).unwrap()).unwrap();
    assert_eq!(info["folderId"], FOLDER);
    assert_eq!(info["title"], "Ćwiczenia z analizy");
    assert_eq!(get_position(&db, BOOK).unwrap(), Some(first_position));
    assert_eq!(get_position(&db, OTHER).unwrap(), Some(second_position));
    assert_eq!(
        crate::library::search(&db, "ćwiczenia", None)
            .unwrap()
            .len(),
        1
    );
    assert!(
        crate::library::search(&db, "Pierwotna", None)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn multipage_selection_rolls_back_retries_and_pins_the_document() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("profile");
    let selection = selection();
    let saved;
    {
        let profile = Profile::open(&root).unwrap();
        let mut db = profile.writer.lock().unwrap();
        seed(&db);
        let mut invalid_geometry = selection.clone();
        invalid_geometry.anchors[0].quads[0][0] = 1.1;
        assert!(matches!(
            save_anchors(&mut db, invalid_geometry),
            Err(Error::InvalidInput)
        ));
        db.execute_batch(
            "CREATE TRIGGER broken_page BEFORE INSERT ON pdf_anchors WHEN NEW.page = 8
                BEGIN SELECT RAISE(ABORT, 'fixture write failure'); END;",
        )
        .unwrap();
        assert!(save_anchors(&mut db, selection.clone()).is_err());
        assert!(list_anchors(&db, BOOK, 7).unwrap().is_empty());
        db.execute_batch("DROP TRIGGER broken_page").unwrap();
        saved = save_anchors(&mut db, selection.clone()).unwrap();
        assert_eq!(save_anchors(&mut db, selection.clone()).unwrap(), saved);
        let mut different_book = selection.clone();
        different_book.document_id = OTHER.into();
        assert!(matches!(
            save_anchors(&mut db, different_book.clone()),
            Err(Error::InvalidInput)
        ));
        different_book.document_version = OTHER.into();
        assert!(matches!(
            save_anchors(&mut db, different_book),
            Err(Error::OperationReused)
        ));
    }
    let profile = Profile::open(&root).unwrap();
    let mut db = profile.writer.lock().unwrap();
    assert_eq!(save_anchors(&mut db, selection).unwrap(), saved);
    assert_eq!(list_anchors(&db, BOOK, 7).unwrap().as_slice(), &saved[..1]);
    assert_eq!(list_anchors(&db, BOOK, 8).unwrap().as_slice(), &saved[1..]);
    assert!(list_anchors(&db, OTHER, 7).unwrap().is_empty());
    assert!(matches!(
        list_anchors(&db, MISSING, 7),
        Err(Error::NotFound)
    ));
}
