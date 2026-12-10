use std::process::{self, Command};

use super::*;

const OPERATION: &str = "97a187b5-ba7f-4f34-889d-ce2b332d225d";

fn input() -> ImportPdf {
    ImportPdf {
        operation_id: OPERATION.into(),
        folder_id: None,
    }
}

fn fixture() -> Vec<u8> {
    let mut pdf = b"%PDF-1.7\ntrzeci test\n".to_vec();
    pdf.resize((MAX_RANGE_BYTES + 1024) as usize, b' ');
    pdf.extend_from_slice(b"%%EOF\n");
    pdf
}

fn assert_counts(profile: &Profile, assets: u32, documents: u32) {
    let db = profile.writer.lock().unwrap();
    for (query, expected) in [
        ("SELECT count(*) FROM assets", assets),
        ("SELECT count(*) FROM documents", documents),
        ("SELECT count(*) FROM pdf_imports", documents),
        ("SELECT count(*) FROM document_search", documents),
    ] {
        let count = db.query_row(query, [], |row| row.get::<_, u32>(0)).unwrap();
        assert_eq!(count, expected);
    }
    assert_eq!(
        fs::read_dir(&profile.pdf.objects).unwrap().count(),
        assets as usize
    );
    assert_eq!(fs::read_dir(&profile.pdf.staging).unwrap().count(), 0);
}

#[test]
fn import_is_durable_deduplicates_content_and_reads_bounded_binary_ranges() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("profile");
    let source = temp.path().join("Łódź.pdf");
    let bytes = fixture();
    fs::write(&source, &bytes).unwrap();
    let cancellation = ImportCancellation::default();
    let profile = Profile::open(&root).unwrap();

    let document = import(&profile, &input(), &source, &cancellation).unwrap();
    assert_eq!(document.title, "Łódź");
    assert_eq!(document.document_version, document.id);
    assert_eq!(document.byte_length, bytes.len() as u64);
    assert_counts(&profile, 1, 1);
    let digest = hex_digest(&Sha256::digest(&bytes));
    assert_eq!(
        fs::read(profile.pdf.object(&digest).unwrap()).unwrap(),
        bytes
    );
    {
        let db = profile.writer.lock().unwrap();
        assert_eq!(crate::library::list(&db, None).unwrap().len(), 2);
        assert_eq!(crate::library::search(&db, "lodz", None).unwrap().len(), 0);
        let matches = crate::library::search(&db, "Łódź", None).unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(serde_json::to_value(&matches[0]).unwrap()["kind"], "pdf");
    }

    let second_input = ImportPdf {
        operation_id: Uuid::new_v4().to_string(),
        folder_id: None,
    };
    let second = import(&profile, &second_input, &source, &cancellation).unwrap();
    assert_ne!(second.id, document.id);
    assert_counts(&profile, 1, 2);
    drop(profile);
    fs::remove_file(&source).unwrap();

    let profile = Profile::open(&root).unwrap();
    let retry = import(&profile, &input(), &source, &cancellation).unwrap();
    assert_eq!(retry.id, document.id);
    assert_counts(&profile, 1, 2);
    assert_eq!(
        read_range(&profile, &document.id, 0, 8).unwrap(),
        &bytes[..8]
    );
    assert_eq!(
        read_range(
            &profile,
            &document.id,
            MAX_RANGE_BYTES,
            document.byte_length
        )
        .unwrap(),
        &bytes[MAX_RANGE_BYTES as usize..],
    );
    for (start, end) in [
        (1, 1),
        (2, 1),
        (0, MAX_RANGE_BYTES + 1),
        (document.byte_length, document.byte_length + 1),
        (u64::MAX - 1, u64::MAX),
    ] {
        assert!(matches!(
            read_range(&profile, &document.id, start, end),
            Err(Error::InvalidInput)
        ));
    }
    assert!(matches!(
        read_range(&profile, &Uuid::new_v4().to_string(), 0, 1),
        Err(Error::NotFound)
    ));
    assert!(matches!(
        read_range(&profile, "../other", 0, 1),
        Err(Error::InvalidInput)
    ));
}

#[test]
fn cancel_before_publication_allows_retry_and_cancel_after_publication_keeps_result() {
    let temp = tempfile::tempdir().unwrap();
    let profile = Profile::open(&temp.path().join("profile")).unwrap();
    let source = temp.path().join("document.pdf");
    fs::write(&source, fixture()).unwrap();

    let cancellation = ImportCancellation::default();
    let staged = stage(&profile.pdf, &source, &cancellation).unwrap();
    cancellation.cancel().unwrap();
    assert!(matches!(
        publish(&profile, &input(), staged, &cancellation),
        Err(Error::Cancelled)
    ));
    assert_counts(&profile, 0, 0);

    let cancellation = ImportCancellation::default();
    let completed = import(&profile, &input(), &source, &cancellation).unwrap();
    cancellation.cancel().unwrap();
    let replayed = import(&profile, &input(), &source, &cancellation).unwrap();
    assert_eq!(completed.id, replayed.id);
    assert_counts(&profile, 1, 1);
}

#[test]
fn fresh_import_repairs_an_existing_object_corrupted_at_the_same_length() {
    let temp = tempfile::tempdir().unwrap();
    let profile = Profile::open(&temp.path().join("profile")).unwrap();
    let source = temp.path().join("document.pdf");
    let bytes = fixture();
    fs::write(&source, &bytes).unwrap();
    let cancellation = ImportCancellation::default();
    let first = import(&profile, &input(), &source, &cancellation).unwrap();

    let digest = hex_digest(&Sha256::digest(&bytes));
    let path = profile.pdf.object(&digest).unwrap();
    let mut corrupted = bytes.clone();
    corrupted[8] ^= 0x20;
    fs::write(&path, &corrupted).unwrap();
    assert_eq!(path.metadata().unwrap().len(), first.byte_length);

    let second_input = ImportPdf {
        operation_id: Uuid::new_v4().to_string(),
        folder_id: None,
    };
    let second = import(&profile, &second_input, &source, &cancellation).unwrap();
    assert_ne!(second.id, first.id);
    assert_counts(&profile, 1, 2);
    assert_eq!(fs::read(path).unwrap(), bytes);
    for id in [&first.id, &second.id] {
        assert_eq!(read_range(&profile, id, 0, 16).unwrap(), bytes[..16]);
    }
}

#[test]
fn failed_database_publication_removes_unreferenced_object() {
    let temp = tempfile::tempdir().unwrap();
    let profile = Profile::open(&temp.path().join("profile")).unwrap();
    let source = temp.path().join("document.pdf");
    fs::write(&source, fixture()).unwrap();
    profile
        .writer
        .lock()
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER reject_document BEFORE INSERT ON documents
         BEGIN SELECT RAISE(ABORT, 'publication failure'); END;",
        )
        .unwrap();

    let cancellation = ImportCancellation::default();
    assert!(matches!(
        import(&profile, &input(), &source, &cancellation),
        Err(Error::StorageUnavailable)
    ));
    assert_counts(&profile, 0, 0);
    profile
        .writer
        .lock()
        .unwrap()
        .execute_batch("DROP TRIGGER reject_document")
        .unwrap();
    import(&profile, &input(), &source, &cancellation).unwrap();
    assert_counts(&profile, 1, 1);
}

#[test]
fn rejects_invalid_backing_file_and_reusing_an_operation_for_another_folder() {
    let temp = tempfile::tempdir().unwrap();
    let profile = Profile::open(&temp.path().join("profile")).unwrap();
    let source = temp.path().join("document.pdf");
    let cancellation = ImportCancellation::default();
    fs::write(&source, "a.txt is not PDF").unwrap();
    assert!(matches!(
        import(&profile, &input(), &source, &cancellation),
        Err(Error::InvalidPdf)
    ));
    let large = File::create(&source).unwrap();
    large.set_len(MAX_PDF_BYTES + 1).unwrap();
    drop(large);
    assert!(matches!(
        import(&profile, &input(), &source, &cancellation),
        Err(Error::PdfTooLarge)
    ));
    assert_counts(&profile, 0, 0);

    fs::write(&source, fixture()).unwrap();
    let document = import(&profile, &input(), &source, &cancellation).unwrap();
    let folder_id = Uuid::new_v4().to_string();
    profile
        .writer
        .lock()
        .unwrap()
        .execute(
            "INSERT INTO folders (id, name) VALUES (?1, 'folder')",
            [&folder_id],
        )
        .unwrap();
    let reused = ImportPdf {
        operation_id: OPERATION.into(),
        folder_id: Some(folder_id),
    };
    assert!(matches!(
        import(&profile, &reused, &source, &cancellation),
        Err(Error::OperationReused)
    ));

    #[cfg(unix)]
    {
        let digest = hex_digest(&Sha256::digest(fixture()));
        let object = profile.pdf.object(&digest).unwrap();
        fs::remove_file(&object).unwrap();
        std::os::unix::fs::symlink(&source, &object).unwrap();
        assert!(matches!(
            read_range(&profile, &document.id, 0, 8),
            Err(Error::StorageUnavailable)
        ));
    }
}

#[test]
fn process_exit_recovers_staging_and_keeps_only_published_objects() {
    let fixture = fixture();
    for phase in ["staging", "object", "committed"] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("profile");
        let source = temp.path().join("document.pdf");
        fs::write(&source, &fixture).unwrap();
        let child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "pdf::tests::process_exit_helper"])
            .env("MATHNOTES_PDF_TEST_ROOT", temp.path())
            .env("MATHNOTES_PDF_TEST_PHASE", phase)
            .output()
            .unwrap();
        assert_eq!(child.status.code(), Some(76), "{phase}: {child:?}");

        let profile = Profile::open(&root).unwrap();
        let committed = u32::from(phase == "committed");
        assert_counts(&profile, committed, committed);
        let cancellation = ImportCancellation::default();
        let stored = import(&profile, &input(), &source, &cancellation).unwrap();
        assert_counts(&profile, 1, 1);
        assert_eq!(
            read_range(&profile, &stored.id, 0, 8).unwrap(),
            &fixture[..8]
        );
    }
}

#[test]
fn process_exit_helper() {
    let Some(parent) = std::env::var_os("MATHNOTES_PDF_TEST_ROOT").map(PathBuf::from) else {
        return;
    };
    let profile = Profile::open(&parent.join("profile")).unwrap();
    let source = parent.join("document.pdf");
    let cancellation = ImportCancellation::default();
    match std::env::var("MATHNOTES_PDF_TEST_PHASE").unwrap().as_str() {
        "staging" => {
            let _file = stage(&profile.pdf, &source, &cancellation).unwrap();
            process::exit(76);
        }
        "object" => {
            let staged = stage(&profile.pdf, &source, &cancellation).unwrap();
            install_object(&profile.pdf, staged.file, &staged.hash).unwrap();
        }
        "committed" => {
            import(&profile, &input(), &source, &cancellation).unwrap();
        }
        phase => panic!("unknown crash-test phase: {phase}"),
    }
    process::exit(76);
}
