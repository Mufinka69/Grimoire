use super::*;
use crate::storage::Profile;

const BOOK: &str = "91a96841-8ce7-4231-ae8a-b2b9f1c98a24";
const SCAN: &str = "91a96841-8ce7-4231-ae8a-b2b9f1c98a25";
const HASH: &str = "a48e2ed10d547ee040e0e8bff57aa6bd25446270ab750942cf02fa3719a352f5";

fn add_pdf(db: &Connection, id: &str, title: &str) {
    db.execute(
        "INSERT OR IGNORE INTO assets(hash, mime, bytes) VALUES (?1, 'application/pdf', 900)",
        [HASH],
    )
    .unwrap();
    db.execute(
        "INSERT INTO documents(id, asset_hash, title) VALUES (?1, ?2, ?3)",
        params![id, HASH, title],
    )
    .unwrap();
}

fn start(db: &mut Connection, id: &str, count: u32) -> IndexState {
    begin(
        db,
        BeginInput {
            document_id: id.into(),
            page_count: count,
            operation_id: Uuid::new_v4().to_string(),
        },
    )
    .unwrap()
}

fn batch(state: &IndexState, first: u32, text: &[&str]) -> AppendInput {
    AppendInput {
        document_id: state.document_id.clone(),
        run_id: state.run_id.clone(),
        first_page: first,
        pages: text
            .iter()
            .map(|&text| PageText {
                text: text.into(),
                truncated: false,
            })
            .collect(),
    }
}

#[test]
fn retry_cancel_reopen_and_resume_keep_exact_checkpoint_without_duplicate_hits() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("profile");
    let run_id;
    {
        let profile = Profile::open(&root).unwrap();
        let mut db = profile.writer.lock().unwrap();
        add_pdf(&db, BOOK, "Analiza");
        let state = start(&mut db, BOOK, 4);
        run_id = state.run_id.clone();
        let first = append(&mut db, batch(&state, 1, &["Łódź i zbieżność", ""])).unwrap();
        assert_eq!(first.completed_pages, 2);
        assert!(first.has_text);
        assert_eq!(
            append(&mut db, batch(&state, 1, &["Łódź i zbieżność", ""])).unwrap(),
            first
        );
        assert!(matches!(
            append(&mut db, batch(&state, 1, &["Zmienione", ""])),
            Err(Error::BatchConflict)
        ));
        assert!(matches!(
            append(&mut db, batch(&state, 4, &["Zbyt daleko"])),
            Err(Error::BatchConflict)
        ));
        let hits = search(&db, "Łódź i zbieżność", None, None).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].document_id.as_str(), hits[0].page), (BOOK, 1));

        let cancelled = cancel(&mut db, BOOK, &run_id).unwrap();
        assert_eq!(cancelled.status, "cancelled");
        assert!(matches!(
            append(&mut db, batch(&state, 3, &["Spóźniona partia"])),
            Err(Error::StaleRun)
        ));
        // A running job also becomes resumable after a process restart.
        let running = start(&mut db, BOOK, 4);
        assert_ne!(running.run_id, run_id);
        assert_eq!(running.completed_pages, 2);
    }
    let profile = Profile::open(&root).unwrap();
    let mut db = profile.writer.lock().unwrap();
    assert_eq!(status(&db, BOOK).unwrap().unwrap().status, "cancelled");
    let resumed = start(&mut db, BOOK, 4);
    assert_eq!(resumed.completed_pages, 2);
    assert!(matches!(
        cancel(&mut db, BOOK, &run_id),
        Err(Error::StaleRun)
    ));
    let complete = append(&mut db, batch(&resumed, 3, &["Granica", "Dowód"])).unwrap();
    assert_eq!(complete.status, "complete");
    assert_eq!(
        append(&mut db, batch(&resumed, 3, &["Granica", "Dowód"])).unwrap(),
        complete
    );
    assert_eq!(cancel(&mut db, BOOK, &resumed.run_id).unwrap(), complete);
    assert_eq!(search(&db, "Łódź", None, None).unwrap().len(), 1);
    assert_eq!(search(&db, "granica", None, None).unwrap()[0].page, 3);
    assert!(search(&db, "\" OR *", None, None).unwrap().is_empty());
}

#[test]
fn failed_batch_rolls_back_pages_fts_and_checkpoint_and_blank_scan_is_complete() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let mut db = profile.writer.lock().unwrap();
    add_pdf(&db, SCAN, "Skan");
    assert!(status(&db, SCAN).unwrap().is_none());
    assert!(matches!(status(&db, BOOK), Err(Error::NotFound)));
    let state = start(&mut db, SCAN, 2);
    db.execute_batch(
        "CREATE TRIGGER reject_second_page BEFORE INSERT ON pdf_pages
         WHEN new.page = 2 BEGIN SELECT RAISE(ABORT, 'test disk failure'); END;",
    )
    .unwrap();
    assert!(append(&mut db, batch(&state, 1, &["wycofana", "druga"])).is_err());
    assert!(search(&db, "wycofana", None, None).unwrap().is_empty());
    assert_eq!(status(&db, SCAN).unwrap().unwrap(), state);
    db.execute_batch("DROP TRIGGER reject_second_page").unwrap();

    let large = "ó".repeat(MAX_PAGE_BYTES / 2 + 1);
    assert!(matches!(
        append(&mut db, batch(&state, 1, &[&large])),
        Err(Error::InvalidInput)
    ));
    let scan = append(&mut db, batch(&state, 1, &["  ", "\n"])).unwrap();
    assert_eq!(scan.status, "complete");
    assert!(!scan.has_text);
    assert!(search(&db, "skan", None, None).unwrap().is_empty());
}

#[test]
fn one_owner_indexes_at_a_time_and_retry_does_not_transfer_ownership() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let mut db = profile.writer.lock().unwrap();
    add_pdf(&db, BOOK, "Książka");
    add_pdf(&db, SCAN, "Skan");
    let claim = Uuid::new_v4().to_string();
    let competing_claim = Uuid::new_v4().to_string();
    let begin_for = |doc: &str, operation: &str| BeginInput {
        document_id: doc.into(),
        page_count: 2,
        operation_id: operation.into(),
    };
    let active = begin(&mut db, begin_for(BOOK, &claim)).unwrap();
    assert_eq!(begin(&mut db, begin_for(BOOK, &claim)).unwrap(), active);
    assert!(matches!(
        begin(&mut db, begin_for(BOOK, &competing_claim)),
        Err(Error::Busy)
    ));
    assert!(matches!(
        begin(&mut db, begin_for(SCAN, &competing_claim)),
        Err(Error::Busy)
    ));
    let cancelled = cancel(&mut db, BOOK, &active.run_id).unwrap();
    assert_eq!(begin(&mut db, begin_for(BOOK, &claim)).unwrap(), cancelled);
    let next = begin(&mut db, begin_for(SCAN, &competing_claim)).unwrap();
    assert_ne!(next.run_id, active.run_id);
}

#[test]
fn book_search_filters_and_returns_a_bounded_plain_text_excerpt() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let mut db = profile.writer.lock().unwrap();
    add_pdf(&db, BOOK, "Analiza");
    add_pdf(&db, SCAN, "Drugi dokument");
    for book in [BOOK, SCAN] {
        let run = start(&mut db, book, 1);
        let text = format!(
            "{} Ścisła zbieżność <tag> {}",
            "Początek. ".repeat(350),
            "Koniec. ".repeat(350)
        );
        append(&mut db, batch(&run, 1, &[&text])).unwrap();
    }
    assert_eq!(search(&db, "zbieznosc", None, None).unwrap().len(), 2);
    let hits = search(&db, "zbieznosc", None, Some(BOOK)).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].document_id, BOOK);
    assert!(hits[0].snippet.contains("zbieżność <tag>"));
    assert!(hits[0].snippet.chars().count() <= 182);
    assert!(matches!(
        search(&db, "zbieznosc", None, Some("../book")),
        Err(Error::InvalidInput)
    ));
}
