use std::thread;

use super::*;
use crate::{
    ai::{
        Source,
        provider::{Scenario, TEXT_MODEL_ID, VISION_MODEL_ID},
    },
    storage::Profile,
};

fn target(model: &str) -> Target {
    Target {
        provider: "deterministic".into(),
        recipient: "local-test-fixture".into(),
        model: model.into(),
    }
}

fn seed(db: &Connection) -> (SourceRange, SourceRange) {
    let note = Uuid::parse_str("11111111-1111-4111-8111-111111111111").unwrap();
    let pinned = Uuid::new_v4();
    for (revision, ordinal, text) in [
        (pinned, 1, "Wspólny termin. Łódź"),
        (Uuid::new_v4(), 2, "Treść innej rewizji"),
    ] {
        db.execute(
            "INSERT INTO note_revisions (note_id,rev,ordinal,latex,template_version,generation,operation_id,reason)
             VALUES (?1,?2,?3,?4,1,1,?2,'manual')",
            params![note.to_string(), revision.to_string(), ordinal, text],
        ).unwrap();
    }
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
    (
        SourceRange {
            source: Source::Note {
                note_id: note,
                revision: pinned,
            },
            start: 0,
            end: 15,
        },
        SourceRange {
            source: Source::Pdf {
                document: doc,
                version: hash,
                extraction: 1,
                page: 1,
            },
            start: 0,
            end: 15,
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

#[test]
fn pins_versions_and_excludes_history_after_detaching_one_source() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let (note, pdf) = seed(&profile.writer.lock().unwrap());
    let chat = Chat::new(&profile.writer, DeterministicProvider::default(), 0);
    let id = chat.create_conversation().unwrap();
    let other = chat.create_conversation().unwrap();
    let initial = prepare(&chat, id, vec![note.clone(), pdf.clone()], &[]);
    let manifest = initial.manifest();
    assert_eq!(manifest.evidence.len(), 2);
    assert_eq!(manifest.citation("S1", "Wspólny termin"), Some(&note));
    assert!(manifest.citation("S2", "Strona spoza wyboru").is_none());
    assert!(!initial.json.contains("Treść innej rewizji"));
    let first = run_manual(&chat, &initial);
    assert_eq!(first.status, Status::Complete);
    assert_eq!(first.approved_manifest_hash, initial.hash());
    assert_eq!(chat.recent_attempts(id, 4).unwrap(), [first.id]);
    assert_eq!(
        chat.approved_manifest(id, first.id).unwrap().evidence.len(),
        2
    );
    let second = run_manual(
        &chat,
        &prepare(&chat, id, vec![note.clone(), pdf], &[first.id]),
    );
    let narrowed = prepare(&chat, id, vec![note.clone()], &[first.id, second.id]);
    assert_eq!(narrowed.manifest().omitted_history, [first.id, second.id]);
    assert!(matches!(narrowed.manifest().to_request().input,
        super::super::provider::Input::Explain { history, .. } if history.is_empty()));
    let foreign = prepare(&chat, other, vec![note], &[first.id]);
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
        );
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
        chat.admit(&running, mode).unwrap();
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
    let chat = Chat::new(&reopened.writer, DeterministicProvider::default(), 0);
    let saved = chat.attempt(id, attempt).unwrap();
    assert_eq!(saved.status, Status::Interrupted);
    assert_eq!(saved.response, first_delta);
    assert_eq!(chat.provider.calls(), 0);
}

#[test]
fn revocation_and_narrowing_block_pending_attempts_and_model_changes() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let (note, _) = seed(&profile.writer.lock().unwrap());
    let chat = Chat::new(&profile.writer, DeterministicProvider::default(), 0);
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
    );
    let conversation = chat.create_conversation().unwrap();
    let first = prepare(&chat, conversation, vec![], &[]);
    let second = prepare(&chat, conversation, vec![], &[]);
    let mode = Mode::Conversation {
        consent: chat
            .allow_conversation(Consent {
                conversation,
                target: target(TEXT_MODEL_ID),
                sources: vec![],
                per_attempt_microusd: 7,
                total_microusd: 7,
            })
            .unwrap(),
    };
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

    let chat = Chat::new(
        &profile.writer,
        DeterministicProvider::default().with_budget_debit(7),
        7,
    );
    let prepared = prepare(&chat, conversation, vec![], &[]);
    let approval = chat.approve(&prepared).unwrap();
    let cancel = chat.admit(&prepared, Mode::Manual { approval }).unwrap();
    chat.revoke(conversation).unwrap();
    assert!(cancel.is_cancelled());
    let saved = chat.execute(&prepared, &cancel).unwrap();
    assert_eq!(saved.status, Status::Cancelled);
    assert_eq!(saved.released_microusd, 7);
    assert!(saved.response.is_empty());
    assert_eq!(chat.provider.calls(), 0);
    let next = prepare(&chat, conversation, vec![], &[]);
    assert_eq!(run_manual(&chat, &next).status, Status::Complete);
}

#[test]
fn cancel_pending_blocks_both_modes_and_narrowing_cancels_admitted_sources() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let (note, _) = seed(&profile.writer.lock().unwrap());
    let chat = Chat::new(
        &profile.writer,
        DeterministicProvider::default().with_budget_debit(7),
        7,
    );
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
    let cancel = chat.admit(&pending, mode).unwrap();
    chat.narrow(id, consent, vec![]).unwrap();
    assert!(cancel.is_cancelled());
    assert_eq!(
        chat.execute(&pending, &cancel).unwrap().released_microusd,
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
    let chat = Chat::new(&profile.writer, DeterministicProvider::default(), 0);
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
    let chat = Chat::new(&profile.writer, DeterministicProvider::default(), 0);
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
