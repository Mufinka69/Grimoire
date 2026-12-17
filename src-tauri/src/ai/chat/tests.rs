use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use super::*;
use crate::{
    ai::{
        Source,
        ocr::{
            Block, Image, ImageMediaType, OcrDraft, OcrExportError, OcrReview, PixelRect,
            Transcript, Uncertainty,
        },
        provider::{
            Estimate, ImageLimits, KEYED_MODEL_ID, ModelSpec, PROVIDER_ID, RECIPIENT_ID, Scenario,
            TEXT_MODEL_ID, VISION_MODEL_ID,
        },
        secrets::{
            ApiKey, BlockingCredentials, CredentialError, CredentialScope, CredentialStore,
            memory::MemoryCredentialStore,
        },
    },
    storage::Profile,
};

const SYNTHETIC_SECRET: &str = "mathnotes-v8-synthetic-key-no-leak-7a9c";

fn target(model: &str) -> Target {
    Target {
        provider: PROVIDER_ID.into(),
        recipient: RECIPIENT_ID.into(),
        model: model.into(),
    }
}

fn synthetic_png(width: u32, height: u32, seed: u8) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    let pixels: Vec<u8> = (0..(width as usize * height as usize * 3))
        .map(|i| seed.wrapping_add((i % 251) as u8))
        .collect();
    writer.write_image_data(&pixels).unwrap();
    drop(writer);
    out
}

fn seed(db: &Connection) -> (SourceRange, SourceRange, SourceRange, SourceRange) {
    let note_a = Uuid::parse_str("11111111-1111-4111-8111-111111111111").unwrap();
    let pinned_a = Uuid::new_v4();
    for (revision, ordinal, text) in [
        (pinned_a, 1, "Wspólny termin. Łódź"),
        (Uuid::new_v4(), 2, "Treść innej rewizji"),
    ] {
        db.execute(
            "INSERT INTO note_revisions (note_id,rev,ordinal,latex,template_version,generation,operation_id,reason)
             VALUES (?1,?2,?3,?4,1,1,?2,'manual')",
            params![note_a.to_string(), revision.to_string(), ordinal, text],
        ).unwrap();
    }
    let note_b = Uuid::new_v4();
    let pinned_b = Uuid::new_v4();
    db.execute(
        "INSERT INTO notes (id, title) VALUES (?1, 'Druga notatka')",
        [note_b.to_string()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO note_revisions (note_id,rev,ordinal,latex,template_version,generation,operation_id,reason)
         VALUES (?1,?2,1,'Wspólny termin w drugiej notatce',1,1,?2,'manual')",
        params![note_b.to_string(), pinned_b.to_string()],
    )
    .unwrap();
    let doc = Uuid::new_v4();
    let hash = "a".repeat(64);
    db.execute(
        "INSERT INTO assets (hash,mime,bytes) VALUES (?1,'application/pdf',8)",
        [&hash],
    )
    .unwrap();
    db.execute(
        "INSERT INTO documents (id,asset_hash,title) VALUES (?1,?2,'Książka')",
        params![doc.to_string(), hash],
    )
    .unwrap();
    db.execute(
        "INSERT INTO pdf_index VALUES (?1,1,2,2,'run','claim','complete',1)",
        [doc.to_string()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO pdf_pages (document_id,page,text,truncated)
        VALUES (?1,1,'Wspólny termin w PDF',0),(?1,2,'Strona spoza wyboru',0)",
        [doc.to_string()],
    )
    .unwrap();
    let anchor_group = Uuid::new_v4();
    let anchor_id = Uuid::new_v4();
    db.execute(
        "INSERT INTO pdf_anchor_groups (operation_id,document_id,asset_hash,payload_hash)
         VALUES (?1,?2,?3,?4)",
        params![
            anchor_group.to_string(),
            doc.to_string(),
            hash,
            "b".repeat(64)
        ],
    )
    .unwrap();
    let quote = "Zaznaczenie z twierdzeniem";
    db.execute(
        "INSERT INTO pdf_anchors (id,group_id,page,quote,quads) VALUES (?1,?2,1,?3,'[]')",
        params![anchor_id.to_string(), anchor_group.to_string(), quote],
    )
    .unwrap();
    (
        SourceRange {
            source: Source::Note {
                note_id: note_a,
                revision: pinned_a,
            },
            start: 0,
            end: 15,
        },
        SourceRange {
            source: Source::Note {
                note_id: note_b,
                revision: pinned_b,
            },
            start: 0,
            end: 15,
        },
        SourceRange {
            source: Source::Pdf {
                document: doc,
                version: hash.clone(),
                extraction: 1,
                page: 1,
            },
            start: 0,
            end: 15,
        },
        SourceRange {
            source: Source::PdfAnchor {
                document: doc,
                version: hash,
                anchor_id,
            },
            start: 0,
            end: quote.len(),
        },
    )
}

fn prepare(
    chat: &Chat<'_>,
    conversation: Uuid,
    sources: Vec<SourceRange>,
    history: &[Uuid],
) -> Prepared {
    chat.prepare(
        conversation,
        TEXT_MODEL_ID,
        "Wyjaśnij termin.".into(),
        sources,
        history,
        200,
    )
    .unwrap()
}

fn run_manual(chat: &Chat<'_>, prepared: &Prepared) -> Attempt {
    let approval = chat.approve(prepared).unwrap();
    chat.send(prepared, Mode::Manual { approval }).unwrap()
}

fn dir_contains_bytes(root: &Path, needle: &[u8]) -> bool {
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if dir_contains_bytes(&path, needle) {
                return true;
            }
        } else if let Ok(data) = fs::read(&path)
            && data.windows(needle.len()).any(|window| window == needle)
        {
            return true;
        }
    }
    false
}

#[test]
fn pins_versions_and_excludes_history_after_detaching_one_source() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let (note_a, note_b, pdf, anchor) = seed(&profile.writer.lock().unwrap());
    let chat = Chat::new(&profile.writer, DeterministicProvider::default(), 0).unwrap();
    let id = chat.create_conversation().unwrap();
    let other = chat.create_conversation().unwrap();

    // Two notes, a PDF page and a PDF highlight share similar wording; only pinned versions enter.
    let initial = prepare(
        &chat,
        id,
        vec![note_a.clone(), note_b.clone(), pdf.clone(), anchor.clone()],
        &[],
    );
    let manifest = initial.manifest();
    assert_eq!(manifest.evidence.len(), 4);
    assert_eq!(manifest.citation("S1", "Wspólny termin"), Some(&note_a));
    assert_eq!(manifest.citation("S2", "Wspólny termin"), Some(&note_b));
    assert_eq!(manifest.citation("S4", "Zaznaczenie"), Some(&anchor));
    assert!(manifest.citation("S3", "Strona spoza wyboru").is_none());
    assert!(!initial.json.contains("Treść innej rewizji"));

    let first = run_manual(&chat, &initial);
    assert_eq!(first.status, Status::Complete);
    assert_eq!(first.target, target(TEXT_MODEL_ID));
    assert_eq!(first.approved_manifest_hash, initial.hash());
    assert_eq!(chat.recent_attempts(id, 4).unwrap(), [first.id]);
    assert_eq!(
        chat.approved_manifest(id, first.id).unwrap().evidence.len(),
        4
    );

    // Independent turn using only note_a must survive when note_b/pdf/anchor are detached.
    let note_a_only = run_manual(&chat, &prepare(&chat, id, vec![note_a.clone()], &[]));
    let dependent = run_manual(
        &chat,
        &prepare(
            &chat,
            id,
            vec![note_a.clone(), note_b, pdf, anchor],
            &[first.id],
        ),
    );
    let narrowed = prepare(
        &chat,
        id,
        vec![note_a.clone()],
        &[first.id, note_a_only.id, dependent.id],
    );
    assert_eq!(
        narrowed.manifest().omitted_history,
        [first.id, dependent.id]
    );
    assert_eq!(narrowed.manifest().history().len(), 1);
    assert_eq!(narrowed.manifest().history()[0].attempt, note_a_only.id);

    let foreign = prepare(&chat, other, vec![note_a], &[first.id]);
    assert_eq!(foreign.manifest().omitted_history, [first.id]);
    assert!(matches!(
        chat.attempt(other, first.id),
        Err(Failure::NotFound)
    ));
}

#[test]
fn exact_approval_single_dispatch_and_partial_history_survive_restart() {
    let dir = tempfile::tempdir().unwrap();
    let (id, attempt, first_delta) = {
        let profile = Profile::open(&dir.path().join("profile")).unwrap();
        let chat = Chat::new(
            &profile.writer,
            DeterministicProvider::with_scenario(Scenario::FailAfterFirstDelta),
            0,
        )
        .unwrap();
        let id = chat.create_conversation().unwrap();
        let approved = prepare(&chat, id, vec![], &[]);
        let other = prepare(&chat, id, vec![], &[]);
        let approval = chat.approve(&approved).unwrap();
        assert_eq!(chat.approve(&approved).unwrap(), approval);
        let mode = Mode::Manual { approval };
        assert!(matches!(chat.send(&other, mode), Err(Failure::Unapproved)));
        assert_eq!(chat.provider.calls(), 0);
        let response = chat.send(&approved, mode).unwrap();
        assert_eq!(response.status, Status::Failed);
        assert!(!response.response.is_empty());
        assert!(matches!(
            chat.send(&approved, mode),
            Err(Failure::Duplicate)
        ));
        assert_eq!(chat.provider.calls(), 1);
        assert!(matches!(chat.approve(&approved), Err(Failure::Duplicate)));
        let running = prepare(&chat, id, vec![], &[]);
        let mode = Mode::Manual {
            approval: chat.approve(&running).unwrap(),
        };
        chat.admit(&running, mode, None).unwrap();
        let attempt = running.manifest().attempt;
        let attempt_id = attempt.to_string();
        let mut sink = Sink::new(&profile.writer, &attempt_id);
        let delta = "Część odpowiedzi sprzed przerwania";
        sink.record(Event::TextDelta {
            seq: 1,
            text: delta.into(),
        })
        .unwrap();
        (id, attempt, delta)
    };
    let reopened = Profile::open(&dir.path().join("profile")).unwrap();
    let chat = Chat::new(&reopened.writer, DeterministicProvider::default(), 0).unwrap();
    let saved = chat.attempt(id, attempt).unwrap();
    assert_eq!(saved.status, Status::Interrupted);
    assert_eq!(saved.failure.as_deref(), Some("processLost"));
    assert_eq!(saved.response, first_delta);
    assert_eq!(chat.provider.calls(), 0);
}

#[test]
fn revocation_and_narrowing_block_pending_attempts_and_model_changes() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let (note, _, _, _) = seed(&profile.writer.lock().unwrap());
    let chat = Chat::new(&profile.writer, DeterministicProvider::default(), 0).unwrap();
    let id = chat.create_conversation().unwrap();
    let pending = prepare(&chat, id, vec![note.clone()], &[]);
    let consent = chat
        .allow_conversation(Consent {
            conversation: id,
            target: target(TEXT_MODEL_ID),
            sources: vec![note],
            per_attempt_microusd: 0,
            total_microusd: 0,
        })
        .unwrap();
    let other_model = chat
        .prepare(id, VISION_MODEL_ID, "Pytanie".into(), vec![], &[], 200)
        .unwrap();
    let mode = Mode::Conversation { consent };
    assert!(matches!(
        chat.send(&other_model, mode),
        Err(Failure::Unapproved)
    ));
    chat.narrow(id, consent, vec![]).unwrap();
    assert!(matches!(
        chat.send(&pending, mode),
        Err(Failure::Unapproved)
    ));
    let plain = prepare(&chat, id, vec![], &[]);
    let manual = Mode::Manual {
        approval: chat.approve(&plain).unwrap(),
    };
    chat.revoke(id).unwrap();
    assert!(matches!(chat.send(&plain, mode), Err(Failure::Unapproved)));
    assert!(matches!(
        chat.send(&plain, manual),
        Err(Failure::Unapproved)
    ));
    assert_eq!(chat.provider.calls(), 0);
}

#[test]
fn racing_reservations_cannot_overspend_and_admitted_work_can_be_cancelled() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let chat = Chat::new(
        &profile.writer,
        DeterministicProvider::default().with_budget_debit(7),
        7,
    )
    .unwrap();
    let conversation = chat.create_conversation().unwrap();
    let first = prepare(&chat, conversation, vec![], &[]);
    let second = prepare(&chat, conversation, vec![], &[]);
    let consent = chat
        .allow_conversation(Consent {
            conversation,
            target: target(TEXT_MODEL_ID),
            sources: vec![],
            per_attempt_microusd: 7,
            total_microusd: 7,
        })
        .unwrap();
    let mode = Mode::Conversation { consent };
    thread::scope(|scope| {
        let send = scope.spawn(|| chat.send(&first, mode));
        let other = chat.send(&second, mode);
        let first = send.join().unwrap();
        assert!(matches!(
            (&first, &other),
            (Ok(_), Err(Failure::Budget)) | (Err(Failure::Budget), Ok(_))
        ));
    });
    assert_eq!(chat.provider.calls(), 1);
    {
        let db = profile.writer.lock().unwrap();
        let session_debited: i64 = db
            .query_row(
                "SELECT debited FROM ai_sessions WHERE id = ?1",
                [chat.session.to_string()],
                |row| row.get(0),
            )
            .unwrap();
        let consent_debited: i64 = db
            .query_row(
                "SELECT debited FROM ai_consents WHERE id = ?1",
                [consent.to_string()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(session_debited, 7);
        assert_eq!(consent_debited, 7);
    }

    let chat = Chat::new(
        &profile.writer,
        DeterministicProvider::default().with_budget_debit(7),
        7,
    )
    .unwrap();
    let prepared = prepare(&chat, conversation, vec![], &[]);
    let approval = chat.approve(&prepared).unwrap();
    let cancel = chat
        .admit(&prepared, Mode::Manual { approval }, None)
        .unwrap();
    chat.revoke(conversation).unwrap();
    assert!(cancel.is_cancelled());
    let saved = chat.execute(&prepared, &cancel, None).unwrap();
    assert_eq!(saved.status, Status::Cancelled);
    assert_eq!(saved.released_microusd, 7);
    assert!(saved.response.is_empty());
    assert_eq!(chat.provider.calls(), 0);
    {
        let db = profile.writer.lock().unwrap();
        let session_debited: i64 = db
            .query_row(
                "SELECT debited FROM ai_sessions WHERE id = ?1",
                [chat.session.to_string()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(session_debited, 0);
    }
    let next = prepare(&chat, conversation, vec![], &[]);
    assert_eq!(run_manual(&chat, &next).status, Status::Complete);
}

#[test]
fn cancel_pending_blocks_both_modes_and_narrowing_cancels_admitted_sources() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let (note, _, _, _) = seed(&profile.writer.lock().unwrap());
    let chat = Chat::new(
        &profile.writer,
        DeterministicProvider::default().with_budget_debit(7),
        7,
    )
    .unwrap();
    let id = chat.create_conversation().unwrap();
    let consent = chat
        .allow_conversation(Consent {
            conversation: id,
            target: target(TEXT_MODEL_ID),
            sources: vec![note.clone()],
            per_attempt_microusd: 7,
            total_microusd: 7,
        })
        .unwrap();
    let mode = Mode::Conversation { consent };
    let pending = prepare(&chat, id, vec![], &[]);
    let manual = Mode::Manual {
        approval: chat.approve(&pending).unwrap(),
    };
    chat.cancel(&pending).unwrap();
    for mode in [manual, mode] {
        assert!(matches!(chat.send(&pending, mode), Err(Failure::Cancelled)));
    }
    let pending = prepare(&chat, id, vec![note], &[]);
    let cancel = chat.admit(&pending, mode, None).unwrap();
    chat.narrow(id, consent, vec![]).unwrap();
    assert!(cancel.is_cancelled());
    assert_eq!(
        chat.execute(&pending, &cancel, None)
            .unwrap()
            .released_microusd,
        7
    );
    assert_eq!(chat.provider.calls(), 0);

    let scoped = prepare(&chat, id, vec![], &[]);
    let completed = chat.send(&scoped, mode).unwrap();
    chat.revoke(id).unwrap();
    let proof = chat.authorization(id, completed.id).unwrap();
    assert_eq!(proof["approval"]["id"], consent.to_string());
    assert_eq!(
        proof["approval"]["authorizedSources"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(
        proof["approval"]["effectiveScope"]["sources"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(proof["approval"]["effectiveScope"]["total_microusd"], 7);
    assert_eq!(proof["manifestHash"], scoped.hash());
    assert!(proof["authorizedAt"].as_str().unwrap().ends_with('Z'));
}

#[test]
fn omits_optional_history_to_fit_the_provider_context_limit() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let chat = Chat::new(&profile.writer, DeterministicProvider::default(), 0).unwrap();
    let conversation = chat.create_conversation().unwrap();
    let first = chat
        .prepare(
            conversation,
            TEXT_MODEL_ID,
            "a".repeat(7_000),
            vec![],
            &[],
            200,
        )
        .unwrap();
    let previous = run_manual(&chat, &first);
    let newer = chat
        .prepare(
            conversation,
            TEXT_MODEL_ID,
            "b".repeat(1_000),
            vec![],
            &[],
            200,
        )
        .unwrap();
    let newer = run_manual(&chat, &newer);
    let recent = chat.recent_attempts(conversation, 4).unwrap();
    assert_eq!(recent, [newer.id, previous.id]);
    let second = chat
        .prepare(
            conversation,
            TEXT_MODEL_ID,
            "c".repeat(1_000),
            vec![],
            &recent,
            200,
        )
        .unwrap();
    assert_eq!(second.manifest().omitted_history, [previous.id]);
    assert!(second.manifest().input_tokens_estimate < 8_000);
    assert!(matches!(second.manifest().to_request().input,
        super::super::provider::Input::Explain { history, .. } if history[0].text == "b".repeat(1_000)));
}

#[test]
fn transient_storage_failure_marks_partial_response_before_restart() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let chat = Chat::new(&profile.writer, DeterministicProvider::default(), 0).unwrap();
    let conversation = chat.create_conversation().unwrap();
    let prepared = prepare(&chat, conversation, vec![], &[]);
    profile
        .writer
        .lock()
        .unwrap()
        .execute_batch(
            "CREATE TEMP TRIGGER fail_second_delta BEFORE UPDATE OF response ON ai_attempts
         WHEN old.response <> '' BEGIN SELECT RAISE(FAIL,'synthetic write failure'); END",
        )
        .unwrap();
    let approval = chat.approve(&prepared).unwrap();
    assert!(matches!(
        chat.send(&prepared, Mode::Manual { approval }),
        Err(Failure::Storage)
    ));
    let saved = chat
        .attempt(conversation, prepared.manifest().attempt)
        .unwrap();
    assert_eq!(saved.status, Status::Interrupted);
    assert!(!saved.response.is_empty());
}

#[test]
fn durable_ledger_records_limits_and_closes_consents_after_crash_between_admit_and_send() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("profile");
    let (conversation, consent, session, lost_attempt, stale_prepared) = {
        let profile = Profile::open(&root).unwrap();
        let chat = Chat::new(
            &profile.writer,
            DeterministicProvider::default().with_budget_debit(10),
            25,
        )
        .unwrap();
        let conversation = chat.create_conversation().unwrap();
        // Per-attempt cap (5) blocks a 10-microUSD request without charging the ledger.
        let tight = chat
            .allow_conversation(Consent {
                conversation,
                target: target(TEXT_MODEL_ID),
                sources: vec![],
                per_attempt_microusd: 5,
                total_microusd: 20,
            })
            .unwrap();
        let too_costly = prepare(&chat, conversation, vec![], &[]);
        assert!(matches!(
            chat.send(&too_costly, Mode::Conversation { consent: tight }),
            Err(Failure::Budget)
        ));
        assert_eq!(chat.provider.calls(), 0);

        // Replacing consent closes the previous durable consent row as 'replaced'.
        let consent = chat
            .allow_conversation(Consent {
                conversation,
                target: target(TEXT_MODEL_ID),
                sources: vec![],
                per_attempt_microusd: 10,
                total_microusd: 20,
            })
            .unwrap();
        {
            let db = profile.writer.lock().unwrap();
            let reason: Option<String> = db
                .query_row(
                    "SELECT end_reason FROM ai_consents WHERE id = ?1",
                    [tight.to_string()],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(reason.as_deref(), Some("replaced"));
        }

        // Simulate process loss right after reservation and before the provider runs.
        let lost = prepare(&chat, conversation, vec![], &[]);
        chat.admit(&lost, Mode::Conversation { consent }, None)
            .unwrap();
        let stale_prepared = prepare(&chat, conversation, vec![], &[]);
        (
            conversation,
            consent,
            chat.session,
            lost.manifest().attempt,
            stale_prepared,
        )
    };

    let reopened = Profile::open(&root).unwrap();
    {
        let db = reopened.writer.lock().unwrap();
        let (session_debited, session_ended): (i64, Option<String>) = db
            .query_row(
                "SELECT debited, ended_at FROM ai_sessions WHERE id = ?1",
                [session.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(session_debited, 10);
        assert!(session_ended.is_some());

        let (consent_debited, end_reason): (i64, Option<String>) = db
            .query_row(
                "SELECT debited, end_reason FROM ai_consents WHERE id = ?1",
                [consent.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(consent_debited, 10);
        assert_eq!(end_reason.as_deref(), Some("sessionEnd"));
    }

    let chat = Chat::new(&reopened.writer, DeterministicProvider::default(), 25).unwrap();
    let saved = chat.attempt(conversation, lost_attempt).unwrap();
    assert_eq!(saved.status, Status::Interrupted);
    assert_eq!(saved.failure.as_deref(), Some("processLost"));
    assert_eq!(saved.reserved_microusd, 10);
    assert_eq!(saved.released_microusd, 0);

    // Pre-restart prepared manifest and consent must both be rejected.
    assert!(matches!(
        chat.send(&stale_prepared, Mode::Conversation { consent }),
        Err(Failure::Unapproved)
    ));
    let fresh = prepare(&chat, conversation, vec![], &[]);
    assert!(matches!(
        chat.send(&fresh, Mode::Conversation { consent }),
        Err(Failure::Unapproved)
    ));
    assert_eq!(chat.provider.calls(), 0);
}

#[test]
fn narrow_storage_failure_revokes_in_memory_consent_fail_closed() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let (note, _, _, _) = seed(&profile.writer.lock().unwrap());
    let chat = Chat::new(&profile.writer, DeterministicProvider::default(), 0).unwrap();
    let conversation = chat.create_conversation().unwrap();
    let consent = chat
        .allow_conversation(Consent {
            conversation,
            target: target(TEXT_MODEL_ID),
            sources: vec![note],
            per_attempt_microusd: 0,
            total_microusd: 0,
        })
        .unwrap();
    profile
        .writer
        .lock()
        .unwrap()
        .execute_batch(
            "CREATE TEMP TRIGGER fail_narrow BEFORE UPDATE OF effective_sources ON ai_consents
             BEGIN SELECT RAISE(FAIL, 'synthetic narrow failure'); END",
        )
        .unwrap();
    assert!(matches!(
        chat.narrow(conversation, consent, vec![]),
        Err(Failure::Storage)
    ));
    let next = prepare(&chat, conversation, vec![], &[]);
    assert!(matches!(
        chat.send(&next, Mode::Conversation { consent }),
        Err(Failure::Unapproved)
    ));
    assert_eq!(chat.provider.calls(), 0);
}

#[test]
fn keyed_model_enforces_credentials_and_never_persists_api_key() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("profile");
    let profile = Profile::open(&root).unwrap();
    let store = Arc::new(BlockingCredentials(MemoryCredentialStore::default()));
    let chat = Chat::new(
        &profile.writer,
        DeterministicProvider::default().with_budget_debit(5),
        20,
    )
    .unwrap()
    .with_credentials(Arc::clone(&store) as Arc<dyn CredentialGate>);
    let conversation = chat.create_conversation().unwrap();
    let scope = CredentialScope::new(PROVIDER_ID, RECIPIENT_ID).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();

    // Missing credential blocks manual approval before any reservation or attempt row.
    let prepared = chat
        .prepare(
            conversation,
            KEYED_MODEL_ID,
            "Wyjaśnij granicę.".into(),
            vec![],
            &[],
            200,
        )
        .unwrap();
    assert!(matches!(
        chat.approve(&prepared),
        Err(Failure::Credential(CredentialError::Missing))
    ));
    assert_eq!(chat.provider.calls(), 0);
    assert!(chat.recent_attempts(conversation, 4).unwrap().is_empty());

    // Configure key, approve bound to this key revision, then lock store: still blocked.
    rt.block_on(
        store
            .0
            .set(&scope, ApiKey::new(SYNTHETIC_SECRET.to_owned()).unwrap()),
    )
    .unwrap();
    let approval = chat.approve(&prepared).unwrap();
    store.0.fail_with(Some(CredentialError::Locked));
    assert!(matches!(
        chat.send(&prepared, Mode::Manual { approval }),
        Err(Failure::Credential(CredentialError::Locked))
    ));
    assert_eq!(chat.provider.calls(), 0);
    assert!(chat.recent_attempts(conversation, 4).unwrap().is_empty());

    // Unlock: the same manual approval succeeds and records only credentialRevision.
    store.0.fail_with(None);
    let first = chat.send(&prepared, Mode::Manual { approval }).unwrap();
    assert_eq!(first.status, Status::Complete);
    let first_proof = chat.authorization(conversation, first.id).unwrap();
    let first_rev = first_proof["approval"]["credentialRevision"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(!first_rev.is_empty());
    assert!(!first_proof.to_string().contains(SYNTHETIC_SECRET));
    assert!(
        !serde_json::to_string(&first)
            .unwrap()
            .contains(SYNTHETIC_SECRET)
    );
    assert!(!dir_contains_bytes(&root, SYNTHETIC_SECRET.as_bytes()));

    // Rotate key: an active conversation consent bound to the old key must reject
    // further sends (H2), while a fresh manual approval records the new revision.
    let keyed_consent = chat
        .allow_conversation(Consent {
            conversation,
            target: target(KEYED_MODEL_ID),
            sources: vec![],
            per_attempt_microusd: 5,
            total_microusd: 15,
        })
        .unwrap();
    rt.block_on(store.0.set(
        &scope,
        ApiKey::new("mathnotes-v8-rotated-key-4d2e".to_owned()).unwrap(),
    ))
    .unwrap();
    let blocked_by_rotation = chat
        .prepare(
            conversation,
            KEYED_MODEL_ID,
            "Po rotacji bez nowej zgody.".into(),
            vec![],
            &[],
            200,
        )
        .unwrap();
    assert!(matches!(
        chat.send(
            &blocked_by_rotation,
            Mode::Conversation {
                consent: keyed_consent
            }
        ),
        Err(Failure::Unapproved)
    ));
    assert_eq!(chat.provider.calls(), 1);

    let second_prepared = chat
        .prepare(
            conversation,
            KEYED_MODEL_ID,
            "Sprawdź z rotacją.".into(),
            vec![],
            &[],
            200,
        )
        .unwrap();
    let second_approval = chat.approve(&second_prepared).unwrap();
    let second = chat
        .send(
            &second_prepared,
            Mode::Manual {
                approval: second_approval,
            },
        )
        .unwrap();
    let second_proof = chat.authorization(conversation, second.id).unwrap();
    assert_ne!(
        second_proof["approval"]["credentialRevision"].as_str(),
        Some(first_rev.as_str())
    );
    assert!(!dir_contains_bytes(&root, b"mathnotes-v8-rotated-key-4d2e"));
}

struct ArbitraryOcrAdapter {
    models: [ModelSpec; 1],
    calls: AtomicUsize,
}

impl ArbitraryOcrAdapter {
    fn new() -> Self {
        Self {
            models: [ModelSpec {
                provider_id: "custom-ocr".into(),
                recipient_id: "local-ocr-harness".into(),
                model_id: "handwriting-v2".into(),
                model_version: Some("2026-12".into()),
                execution: Execution::Local,
                input_window: 8_000,
                output_limit: 2_000,
                image_limits: Some(ImageLimits {
                    max_images: 1,
                    max_bytes: 8 * 1024 * 1024,
                    max_edge: 8192,
                    max_pixels: 16_000_000,
                    media_types: vec![ImageMediaType::Png, ImageMediaType::Jpeg],
                    token_model: crate::ai::provider::ImageTokenModel::LocalPatches28,
                }),
                price_version: Some("harness-v1".into()),
                pricing: None,
                requires_credential: false,
            }],
            calls: AtomicUsize::new(0),
        }
    }
}

impl Provider for ArbitraryOcrAdapter {
    fn models(&self) -> &[ModelSpec] {
        &self.models
    }

    fn estimate(&self, request: &Request) -> Result<Estimate, ProviderError> {
        let model = &self.models[0];
        if request.model_id != model.model_id {
            return Err(ProviderError::UnknownModel);
        }
        let Input::Transcribe { image } = &request.input else {
            return Err(ProviderError::InvalidRequest);
        };
        let (w, h) = image.dimensions();
        let units = w.div_ceil(28) * h.div_ceil(28);
        Ok(Estimate {
            input_tokens: 120 + units,
            output_cap: request.output_cap,
            image_units: Some(units),
            cost_estimate: Some(0),
            budget_debit: Some(4),
            currency: Some("USD".into()),
            price_version: model.price_version.clone(),
        })
    }

    fn generate(
        &self,
        request: &AuthorizedRequest,
        cancel: &Cancellation,
        emit: &mut dyn FnMut(Event),
    ) {
        if cancel.is_cancelled() {
            emit(Event::Cancelled);
            return;
        }
        self.calls.fetch_add(1, Ordering::Relaxed);
        emit(Event::Started);
        let transcript = Transcript {
            blocks: vec![
                Block::Text("Rozwiązanie zadania z gęstością:".into()),
                Block::Math(r"\int_0^1 x^2\,dx = \frac{1}{2}".into()),
                Block::Illegible("przekreślony indeks w prawym rogu".into()),
            ],
            uncertainties: vec![Uncertainty {
                label: "nieczytelna cyfra wykładnika".into(),
                block_index: Some(1),
                bounds: Some(PixelRect {
                    x: 10,
                    y: 20,
                    width: 40,
                    height: 30,
                }),
            }],
        };
        let draft = OcrDraft::bind(transcript, request, &self.models[0]).unwrap();
        emit(Event::OcrDraft(draft));
        emit(Event::Usage(super::super::provider::Usage {
            input_tokens: Some(184),
            output_tokens: Some(96),
            image_units: Some(64),
            final_report: true,
        }));
        emit(Event::Finished(StopReason::Complete));
    }
}

#[test]
fn ocr_requires_manual_approval_supports_arbitrary_images_and_exports_tex() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("profile");
    let profile = Profile::open(&root).unwrap();

    // Text-only model must reject OCR before any reservation.
    let text_chat = Chat::new(&profile.writer, DeterministicProvider::default(), 20).unwrap();
    let conversation = text_chat.create_conversation().unwrap();
    let custom_bytes = synthetic_png(200, 120, 0x3a);
    let raw_image_slice = custom_bytes[16..48].to_vec();
    let image = Image::from_prepared(ImageMediaType::Png, 200, 120, custom_bytes).unwrap();
    assert!(matches!(
        text_chat.prepare_ocr(conversation, TEXT_MODEL_ID, image.clone(), 400),
        Err(Failure::Provider(ProviderError::UnsupportedImage))
    ));

    // Independent adapter accepts an arbitrary authorized image (not bound to fixture SHA-256).
    let chat = Chat::with_provider(&profile.writer, ArbitraryOcrAdapter::new(), 12).unwrap();
    let cancelled_prep = chat
        .prepare_ocr(conversation, "handwriting-v2", image.clone(), 400)
        .unwrap();
    let cancel_approval = chat.approve_ocr(&cancelled_prep).unwrap();
    let cancel = chat
        .admit_ocr(&cancelled_prep, cancel_approval, None)
        .unwrap();
    chat.cancel_ocr(&cancelled_prep).unwrap();
    let cancelled = chat.execute_ocr(&cancelled_prep, &cancel, None).unwrap();
    assert_eq!(cancelled.attempt.status, Status::Cancelled);
    assert_eq!(cancelled.attempt.released_microusd, 4);
    assert!(cancelled.draft.is_none());
    assert_eq!(chat.provider.calls.load(Ordering::Relaxed), 0);

    // Approved OCR runs once, stores manifest without raw image bytes, and preserves author mistakes.
    let prepared = chat
        .prepare_ocr(conversation, "handwriting-v2", image.clone(), 400)
        .unwrap();
    let approval = chat.approve_ocr(&prepared).unwrap();
    let outcome = chat.send_ocr(&prepared, approval).unwrap();
    assert_eq!(outcome.attempt.status, Status::Complete);
    assert_eq!(chat.provider.calls.load(Ordering::Relaxed), 1);
    assert!(!dir_contains_bytes(&root, &raw_image_slice));

    let manifest = chat
        .approved_ocr_manifest(conversation, outcome.attempt.id)
        .unwrap();
    assert_eq!(manifest.image_sha256, image.sha256());
    assert_eq!(manifest.width, 200);
    assert_eq!(manifest.height, 120);

    // Chat history selection safely skips OCR attempts without failing.
    let followup = text_chat
        .prepare(
            conversation,
            TEXT_MODEL_ID,
            "Kontynuuj notatkę.".into(),
            vec![],
            &[outcome.attempt.id],
            200,
        )
        .unwrap();
    assert_eq!(followup.manifest().omitted_history, [outcome.attempt.id]);

    let draft = outcome.draft.expect("complete OCR draft");
    assert_eq!(draft.origin().model_id, "handwriting-v2");
    assert_eq!(draft.origin().model_version.as_deref(), Some("2026-12"));
    assert_eq!(draft.origin().image_sha256, image.sha256());

    let mut review = OcrReview::from_draft(draft);
    let recognized = review.recognized_latex().unwrap().to_owned();
    assert!(recognized.contains("gęstością"));
    assert!(recognized.contains(r"\frac{1}{2}")); // author's mistake preserved
    assert!(recognized.contains("% [nieczytelne: przekreślony indeks w prawym rogu]"));
    assert!(recognized.contains("% [niepewność (blok 2, obszar 10,20 40x30):"));
    assert!(!review.has_manual_changes());
    assert!(!review.is_approved());

    // Unapproved draft cannot be exported until explicit approval (M1).
    assert_eq!(review.export_tex(), Err(OcrExportError::Unapproved));

    // Manual correction stays distinct from recognized output and exports standalone .tex.
    review.apply_manual_edit(format!("{recognized}\n\nDopisek ręczny: ąęćłńóśźż."));
    assert!(review.has_manual_changes());
    assert!(!review.is_approved());
    assert_eq!(review.export_tex(), Err(OcrExportError::Unapproved));
    assert_eq!(review.recognized_latex(), Some(recognized.as_str()));
    review.approve().unwrap();
    assert!(review.is_approved());
    let tex = review.export_tex().unwrap();
    assert!(tex.contains(r"\documentclass{article}"));
    assert!(tex.contains(r"\usepackage[polish]{babel}"));
    assert!(tex.contains(r"\frac{1}{2}"));
    assert!(tex.contains("Dopisek ręczny: ąęćłńóśźż."));
    assert!(tex.contains(r"\end{document}"));

    // Empty manual review cannot be approved or exported.
    let mut empty = OcrReview::manual(&image);
    assert_eq!(empty.approve(), Err(OcrExportError::Empty));
    assert_eq!(empty.export_tex(), Err(OcrExportError::Unapproved));
}

struct PanickingProvider(ModelSpec);

impl Provider for PanickingProvider {
    fn models(&self) -> &[ModelSpec] {
        std::slice::from_ref(&self.0)
    }

    fn estimate(&self, request: &Request) -> Result<Estimate, ProviderError> {
        Ok(Estimate {
            input_tokens: 100,
            output_cap: request.output_cap,
            image_units: None,
            cost_estimate: Some(0),
            budget_debit: Some(0),
            currency: Some("USD".into()),
            price_version: Some("panic-v1".into()),
        })
    }

    fn generate(
        &self,
        _request: &AuthorizedRequest,
        _cancel: &Cancellation,
        _emit: &mut dyn FnMut(Event),
    ) {
        panic!("simulated adapter panic");
    }
}

#[test]
fn concurrent_revoke_allow_panic_cleanup_and_conversation_delete_stay_consistent() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let chat = Chat::new(&profile.writer, DeterministicProvider::default(), 50).unwrap();
    let conversation = chat.create_conversation().unwrap();

    // H1: concurrent revoke() and allow_conversation() must never leave an in-memory
    // grant whose SQLite row was closed by an interleaved revoke.
    thread::scope(|scope| {
        let revoker = scope.spawn(|| {
            for _ in 0..25 {
                chat.revoke(conversation).unwrap();
            }
        });
        for _ in 0..25 {
            let consent = chat
                .allow_conversation(Consent {
                    conversation,
                    target: target(TEXT_MODEL_ID),
                    sources: vec![],
                    per_attempt_microusd: 0,
                    total_microusd: 0,
                })
                .unwrap();
            let prepared = prepare(&chat, conversation, vec![], &[]);
            let outcome = chat.send(&prepared, Mode::Conversation { consent });
            assert!(matches!(outcome, Ok(_) | Err(Failure::Unapproved)));
        }
        revoker.join().unwrap();
    });

    // Deleting a conversation with consents and attempts succeeds cleanly with FK ON.
    profile
        .writer
        .lock()
        .unwrap()
        .execute(
            "DELETE FROM ai_conversations WHERE id = ?1",
            [conversation.to_string()],
        )
        .unwrap();

    // M6: a panicking provider cleans up gate.active and marks the attempt interrupted.
    let panic_model = ModelSpec {
        provider_id: PROVIDER_ID.into(),
        recipient_id: RECIPIENT_ID.into(),
        model_id: "panicking-v1".into(),
        model_version: Some("1".into()),
        execution: Execution::Local,
        input_window: 8_000,
        output_limit: 2_000,
        image_limits: None,
        price_version: Some("panic-v1".into()),
        pricing: None,
        requires_credential: false,
    };
    let panic_chat =
        Chat::with_provider(&profile.writer, PanickingProvider(panic_model), 0).unwrap();
    let panic_conv = panic_chat.create_conversation().unwrap();
    let prepared = panic_chat
        .prepare(
            panic_conv,
            "panicking-v1",
            "Wywołaj panikę.".into(),
            vec![],
            &[],
            100,
        )
        .unwrap();
    let approval = panic_chat.approve(&prepared).unwrap();
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = panic_chat.send(&prepared, Mode::Manual { approval });
    }));
    assert!(caught.is_err());
    assert!(panic_chat.gate.lock().unwrap().active.is_empty());
    let saved = panic_chat
        .attempt(panic_conv, prepared.manifest().attempt)
        .unwrap();
    assert_eq!(saved.status, Status::Interrupted);
    assert_eq!(saved.failure.as_deref(), Some("internalError"));
}

#[test]
fn final_sqlite_write_failure_marks_interrupted_cleans_active_and_preserves_budget() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("profile");

    // Case 1 (R03): Sink::finish fails on status = 'complete', fallback marks 'interrupted',
    // ActiveGuard frees gate.active, budget reservation stays intact, no retry happens.
    let profile = Profile::open(&root).unwrap();
    let chat = Chat::new(
        &profile.writer,
        DeterministicProvider::default().with_budget_debit(6),
        10,
    )
    .unwrap();
    let conversation = chat.create_conversation().unwrap();
    profile
        .writer
        .lock()
        .unwrap()
        .execute_batch(
            "CREATE TEMP TRIGGER fail_complete_status BEFORE UPDATE OF status ON ai_attempts
             WHEN new.status = 'complete'
             BEGIN SELECT RAISE(FAIL, 'synthetic final commit error'); END",
        )
        .unwrap();
    let prepared = prepare(&chat, conversation, vec![], &[]);
    let approval = chat.approve(&prepared).unwrap();
    assert!(matches!(
        chat.send(&prepared, Mode::Manual { approval }),
        Err(Failure::Storage)
    ));
    assert!(chat.gate.lock().unwrap().active.is_empty());
    assert_eq!(chat.gate.lock().unwrap().remaining(), 4);
    assert_eq!(chat.provider.calls(), 1);
    let saved = chat
        .attempt(conversation, prepared.manifest().attempt)
        .unwrap();
    assert_eq!(saved.status, Status::Interrupted);
    assert_eq!(saved.failure.as_deref(), Some("storage"));
    assert_eq!(saved.reserved_microusd, 6);
    assert_eq!(saved.released_microusd, 0);

    // Case 2 (R03): Failed release(&tx) during pre-start cancellation rolls back transaction
    // so both memory and SQLite keep the reservation consistently and mark interrupted.
    profile
        .writer
        .lock()
        .unwrap()
        .execute_batch(
            "DROP TRIGGER fail_complete_status;
             CREATE TEMP TRIGGER fail_session_release BEFORE UPDATE OF debited ON ai_sessions
             WHEN new.debited < old.debited
             BEGIN SELECT RAISE(FAIL, 'synthetic release error'); END",
        )
        .unwrap();
    let cancelled_prep = prepare(&chat, conversation, vec![], &[]);
    let cancel_approval = chat.approve(&cancelled_prep).unwrap();
    // Adjust budget to fit another 6-microUSD attempt using a fresh Chat session.
    drop(chat);
    let chat2 = Chat::new(
        &profile.writer,
        DeterministicProvider::default().with_budget_debit(6),
        10,
    )
    .unwrap();
    let cprep = prepare(&chat2, conversation, vec![], &[]);
    let capproval = chat2.approve(&cprep).unwrap();
    let cancel = chat2
        .admit(
            &cprep,
            Mode::Manual {
                approval: capproval,
            },
            None,
        )
        .unwrap();
    chat2.cancel(&cprep).unwrap();
    assert!(matches!(
        chat2.execute(&cprep, &cancel, None),
        Err(Failure::Storage)
    ));
    assert!(chat2.gate.lock().unwrap().active.is_empty());
    assert_eq!(chat2.gate.lock().unwrap().remaining(), 4);
    let session_debited: i64 = profile
        .writer
        .lock()
        .unwrap()
        .query_row(
            "SELECT debited FROM ai_sessions WHERE id = ?1",
            [chat2.session.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(session_debited, 6);
    let csaved = chat2
        .attempt(conversation, cprep.manifest().attempt)
        .unwrap();
    assert_eq!(csaved.status, Status::Interrupted);
    assert_eq!(csaved.failure.as_deref(), Some("storage"));
    assert_eq!(csaved.released_microusd, 0);
    let _ = cancel_approval;

    // Case 3 (R03): Even if ALL updates to ai_attempts fail (chat + OCR), gate.active is still
    // freed, reservation is kept, and process restart cleanly recovers 'running' -> 'interrupted'.
    let (stuck_chat_id, stuck_ocr_id) = {
        profile
            .writer
            .lock()
            .unwrap()
            .execute_batch(
                "DROP TRIGGER fail_session_release;
                 CREATE TEMP TRIGGER block_all_attempt_updates BEFORE UPDATE ON ai_attempts
                 BEGIN SELECT RAISE(FAIL, 'synthetic disk full'); END",
            )
            .unwrap();
        let chat3 = Chat::new(
            &profile.writer,
            DeterministicProvider::default().with_budget_debit(4),
            12,
        )
        .unwrap();
        let p_chat = prepare(&chat3, conversation, vec![], &[]);
        let a_chat = chat3.approve(&p_chat).unwrap();
        assert!(matches!(
            chat3.send(&p_chat, Mode::Manual { approval: a_chat }),
            Err(Failure::Storage)
        ));
        assert!(chat3.gate.lock().unwrap().active.is_empty());
        assert_eq!(chat3.gate.lock().unwrap().remaining(), 8);

        let ocr_chat =
            Chat::with_provider(&profile.writer, ArbitraryOcrAdapter::new(), 12).unwrap();
        let img =
            Image::from_prepared(ImageMediaType::Png, 64, 64, synthetic_png(64, 64, 0x55)).unwrap();
        let p_ocr = ocr_chat
            .prepare_ocr(conversation, "handwriting-v2", img, 400)
            .unwrap();
        let a_ocr = ocr_chat.approve_ocr(&p_ocr).unwrap();
        assert!(matches!(
            ocr_chat.send_ocr(&p_ocr, a_ocr),
            Err(Failure::Storage)
        ));
        assert!(ocr_chat.gate.lock().unwrap().active.is_empty());
        assert_eq!(ocr_chat.gate.lock().unwrap().remaining(), 8);
        (p_chat.manifest().attempt, p_ocr.manifest().attempt)
    };
    drop(profile);

    // Restart recovers both stuck attempts without releasing reservations.
    let reopened = Profile::open(&root).unwrap();
    let after = Chat::new(&reopened.writer, DeterministicProvider::default(), 12).unwrap();
    for id in [stuck_chat_id, stuck_ocr_id] {
        let recovered = after.attempt(conversation, id).unwrap();
        assert_eq!(recovered.status, Status::Interrupted);
        assert_eq!(recovered.failure.as_deref(), Some("processLost"));
        assert_eq!(recovered.released_microusd, 0);
    }
}

#[test]
fn trash_blocks_new_and_pending_context_without_changing_sources() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let (a, _, pdf, anchor) = seed(&profile.writer.lock().unwrap());
    let chat = Chat::new(&profile.writer, DeterministicProvider::default(), 0).unwrap();
    let id = chat.create_conversation().unwrap();
    for range in [a, pdf, anchor] {
        let pending = prepare(&chat, id, vec![range.clone()], &[]);
        let approval = chat.approve(&pending).unwrap();
        let change = |trashed: bool| {
            profile
                .writer
                .lock()
                .unwrap()
                .execute(
                    match range.source {
                        Source::Note { .. } => "UPDATE notes SET trashed=?1",
                        _ => "UPDATE documents SET trashed=?1",
                    },
                    [trashed],
                )
                .unwrap()
        };
        change(true);
        assert!(matches!(
            chat.send(&pending, Mode::Manual { approval }),
            Err(Failure::NotFound)
        ));
        assert!(matches!(
            context::source_text(&profile.writer.lock().unwrap(), &range.source),
            Err(Failure::NotFound)
        ));
        change(false);
        assert!(context::source_text(&profile.writer.lock().unwrap(), &range.source).is_ok());
    }
    assert!(chat.recent_attempts(id, 4).unwrap().is_empty());
}
