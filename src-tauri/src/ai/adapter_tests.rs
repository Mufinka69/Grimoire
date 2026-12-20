//! Shared contract tests for remote provider adapters (T27 OpenAI, T28 Anthropic)
//! against a controlled loopback HTTP server. Zero external network traffic.

use std::{
    collections::VecDeque,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::{
    Chat, Consent, CostKind, Failure, Mode, Status, Target,
    anthropic::{self, AnthropicProvider},
    gemini::{self, GeminiProvider},
    ocr::{Block, Image, ImageMediaType, OcrReview},
    ollama::{self, OllamaProvider},
    openai::{self, OpenAiProvider},
    provider::{DeterministicProvider, Provider, ProviderError, ProviderRegistry, TEXT_MODEL_ID},
    secrets::{
        ApiKey, BlockingCredentials, CredentialError, CredentialGate, CredentialScope,
        CredentialStore, memory::MemoryCredentialStore,
    },
};
use crate::storage::Profile;

const PL_03: &[u8] = include_bytes!("../../../tests/fixtures/ocr/v0.1.0/images/pl-03.png");
const SYNTHETIC_OPENAI_KEY: &str = "mn-test-openai-key-synthetic-001";
const SYNTHETIC_ANTHROPIC_KEY: &str = "mn-test-anthropic-key-synthetic-002";
const SYNTHETIC_GEMINI_KEY: &str = "mn-test-gemini-key-synthetic-003";

#[derive(Clone, Debug)]
struct CapturedRequest {
    headers: String,
    body: String,
}

enum ScriptedResponse {
    Raw {
        status_line: &'static str,
        extra_headers: &'static str,
        body: String,
    },
    ChunkedSse {
        chunks: Vec<(Duration, String)>,
        drop_midstream: bool,
    },
    /// Receives the full HTTP request, signals `arrived`, then waits `header_delay`
    /// before sending response headers (used to test R06 header-wait cancellation).
    DelayedHeaders {
        arrived: std::sync::mpsc::Sender<()>,
        header_delay: Duration,
        body: String,
    },
    /// Sends 200 OK text/event-stream and drips `count` small frames separated by `interval`
    /// (used to test R08 total request timeout vs per-chunk timeout).
    SlowDripSse {
        count: usize,
        interval: Duration,
        frame: String,
    },
}

struct LoopbackServer {
    addr: String,
    requests: Arc<Mutex<Vec<CapturedRequest>>>,
    hits: Arc<AtomicUsize>,
    queue: Arc<Mutex<VecDeque<ScriptedResponse>>>,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl LoopbackServer {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let hits = Arc::new(AtomicUsize::new(0));
        let queue = Arc::new(Mutex::new(VecDeque::<ScriptedResponse>::new()));
        let stop = Arc::new(AtomicBool::new(false));

        let req_clone = Arc::clone(&requests);
        let hits_clone = Arc::clone(&hits);
        let queue_clone = Arc::clone(&queue);
        let stop_clone = Arc::clone(&stop);

        let handle = thread::spawn(move || {
            while !stop_clone.load(Ordering::Acquire) {
                let Ok((mut stream, _)) = listener.accept() else {
                    thread::sleep(Duration::from_millis(5));
                    continue;
                };
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut headers = String::new();
                let mut content_length = 0usize;
                loop {
                    let mut line = String::new();
                    match reader.read_line(&mut line) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {
                            if line == "\r\n" || line == "\n" {
                                break;
                            }
                            if let Some((name, value)) = line.split_once(':')
                                && name.eq_ignore_ascii_case("content-length")
                            {
                                content_length = value.trim().parse().unwrap_or(0);
                            }
                            headers.push_str(&line);
                        }
                    }
                }
                let mut body = vec![0u8; content_length];
                if content_length > 0 {
                    let _ = reader.read_exact(&mut body);
                }
                hits_clone.fetch_add(1, Ordering::AcqRel);
                req_clone.lock().unwrap().push(CapturedRequest {
                    headers,
                    body: String::from_utf8_lossy(&body).into_owned(),
                });

                let scripted =
                    queue_clone
                        .lock()
                        .unwrap()
                        .pop_front()
                        .unwrap_or(ScriptedResponse::Raw {
                            status_line: "HTTP/1.1 500 Internal Server Error",
                            extra_headers: "",
                            body: r#"{"error":{"message":"no scripted response"}}"#.into(),
                        });
                match scripted {
                    ScriptedResponse::Raw {
                        status_line,
                        extra_headers,
                        body,
                    } => {
                        let response = format!(
                            "{status_line}\r\nContent-Length: {}\r\nConnection: close\r\n{extra_headers}\r\n{body}",
                            body.len()
                        );
                        let _ = stream.write_all(response.as_bytes());
                        let _ = stream.flush();
                    }
                    ScriptedResponse::ChunkedSse {
                        chunks,
                        drop_midstream,
                    } => {
                        let header = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n";
                        if stream.write_all(header.as_bytes()).is_err() {
                            continue;
                        }
                        let _ = stream.flush();
                        let mut failed = false;
                        for (delay, chunk) in chunks {
                            let mut waited = Duration::ZERO;
                            while waited < delay && !stop_clone.load(Ordering::Acquire) {
                                let step = (delay - waited).min(Duration::from_millis(25));
                                thread::sleep(step);
                                waited += step;
                            }
                            if stop_clone.load(Ordering::Acquire) {
                                failed = true;
                                break;
                            }
                            let framed = format!("{:x}\r\n{}\r\n", chunk.len(), chunk);
                            if stream.write_all(framed.as_bytes()).is_err() {
                                failed = true;
                                break;
                            }
                            let _ = stream.flush();
                        }
                        if !failed && !drop_midstream {
                            let _ = stream.write_all(b"0\r\n\r\n");
                            let _ = stream.flush();
                        }
                    }
                    ScriptedResponse::DelayedHeaders {
                        arrived,
                        header_delay,
                        body,
                    } => {
                        let _ = arrived.send(());
                        let mut waited = Duration::ZERO;
                        while waited < header_delay && !stop_clone.load(Ordering::Acquire) {
                            let step = (header_delay - waited).min(Duration::from_millis(25));
                            thread::sleep(step);
                            waited += step;
                        }
                        if !stop_clone.load(Ordering::Acquire) {
                            let response = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                                body.len()
                            );
                            let _ = stream.write_all(response.as_bytes());
                            let _ = stream.flush();
                        }
                    }
                    ScriptedResponse::SlowDripSse {
                        count,
                        interval,
                        frame,
                    } => {
                        let header = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n";
                        if stream.write_all(header.as_bytes()).is_err() {
                            continue;
                        }
                        let _ = stream.flush();
                        for _ in 0..count {
                            if stop_clone.load(Ordering::Acquire) {
                                break;
                            }
                            thread::sleep(interval);
                            let chunk = format!("{:x}\r\n{}\r\n", frame.len(), frame);
                            if stream.write_all(chunk.as_bytes()).is_err() {
                                break;
                            }
                            let _ = stream.flush();
                        }
                    }
                }
            }
        });

        Self {
            addr,
            requests,
            hits,
            queue,
            stop,
            handle: Some(handle),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.addr)
    }

    fn push(&self, response: ScriptedResponse) {
        self.queue.lock().unwrap().push_back(response);
    }

    fn hits(&self) -> usize {
        self.hits.load(Ordering::Acquire)
    }

    fn take_requests(&self) -> Vec<CapturedRequest> {
        std::mem::take(&mut *self.requests.lock().unwrap())
    }
}

impl Drop for LoopbackServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn openai_sse_text(deltas: &[&str], input_tokens: u32, output_tokens: u32) -> ScriptedResponse {
    let mut chunks = Vec::new();
    for delta in deltas {
        let payload = serde_json::json!({
            "type": "response.output_text.delta",
            "delta": delta,
        });
        chunks.push((
            Duration::ZERO,
            format!("event: response.output_text.delta\ndata: {payload}\n\n"),
        ));
    }
    let completed = serde_json::json!({
        "type": "response.completed",
        "response": {
            "status": "completed",
            "usage": { "input_tokens": input_tokens, "output_tokens": output_tokens, "total_tokens": u64::from(input_tokens) + u64::from(output_tokens) }
        }
    });
    chunks.push((
        Duration::ZERO,
        format!("event: response.completed\ndata: {completed}\n\n"),
    ));
    ScriptedResponse::ChunkedSse {
        chunks,
        drop_midstream: false,
    }
}

fn anthropic_sse_text(
    deltas: &[&str],
    input_tokens: u32,
    output_tokens: u32,
    stop_reason: &str,
) -> ScriptedResponse {
    let mut chunks = vec![(
        Duration::ZERO,
        format!(
            "event: message_start\ndata: {}\n\n",
            serde_json::json!({
                "type": "message_start",
                "message": { "usage": { "input_tokens": input_tokens } }
            })
        ),
    )];
    for delta in deltas {
        chunks.push((
            Duration::ZERO,
            format!(
                "event: content_block_delta\ndata: {}\n\n",
                serde_json::json!({
                    "type": "content_block_delta",
                    "delta": { "type": "text_delta", "text": delta }
                })
            ),
        ));
    }
    chunks.push((
        Duration::ZERO,
        format!(
            "event: message_delta\ndata: {}\n\n",
            serde_json::json!({
                "type": "message_delta",
                "delta": { "stop_reason": stop_reason },
                "usage": { "output_tokens": output_tokens }
            })
        ),
    ));
    chunks.push((
        Duration::ZERO,
        "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n".into(),
    ));
    ScriptedResponse::ChunkedSse {
        chunks,
        drop_midstream: false,
    }
}

fn ocr_json_payload() -> String {
    serde_json::json!({
        "blocks": [
            { "kind": "text", "content": "Zapiszę ułamek i błąd autora:" },
            { "kind": "math", "content": r"\frac{1}{\frac{1}{2}}=3" },
            { "kind": "illegible", "content": "zamazany dopisek na dole" }
        ],
        "uncertainties": [
            {
                "label": "nieczytelna cyfra",
                "blockIndex": 1,
                "bounds": { "x": 12, "y": 24, "width": 40, "height": 28 }
            }
        ]
    })
    .to_string()
}

fn setup_store() -> Arc<BlockingCredentials<MemoryCredentialStore>> {
    let store = Arc::new(BlockingCredentials(MemoryCredentialStore::default()));
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        store
            .0
            .set(
                &CredentialScope::new(openai::PROVIDER_ID, openai::RECIPIENT_ID).unwrap(),
                ApiKey::new(SYNTHETIC_OPENAI_KEY.into()).unwrap(),
            )
            .await
            .unwrap();
        store
            .0
            .set(
                &CredentialScope::new(anthropic::PROVIDER_ID, anthropic::RECIPIENT_ID).unwrap(),
                ApiKey::new(SYNTHETIC_ANTHROPIC_KEY.into()).unwrap(),
            )
            .await
            .unwrap();
    });
    store
}

fn build_registry(server: &LoopbackServer) -> ProviderRegistry {
    ProviderRegistry::new(vec![
        Box::new(DeterministicProvider::default()),
        Box::new(OpenAiProvider::with_test_endpoint(
            server.url("/v1/responses"),
        )),
        Box::new(AnthropicProvider::with_test_endpoint(
            server.url("/v1/messages"),
        )),
    ])
    .unwrap()
}

fn target(provider: &str, recipient: &str, model: &str) -> Target {
    Target {
        provider: provider.into(),
        recipient: recipient.into(),
        model: model.into(),
    }
}

#[test]
fn openai_and_anthropic_pass_shared_contract_chat_ocr_settlement_and_provider_switch() {
    let server = LoopbackServer::start();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("profile");
    let profile = Profile::open(&root).unwrap();
    let store = setup_store();
    let registry = build_registry(&server);
    let chat = Chat::with_registry(
        &profile.writer,
        registry,
        Arc::clone(&store) as Arc<dyn CredentialGate>,
        500_000, // $0.50 synthetic session budget
    )
    .unwrap();
    let conv = chat.create_conversation().unwrap();

    let openai_target = target(openai::PROVIDER_ID, openai::RECIPIENT_ID, "gpt-6.2-sol");
    let anthropic_target = target(
        anthropic::PROVIDER_ID,
        anthropic::RECIPIENT_ID,
        "claude-sonnet-5-5",
    );

    // 1. OpenAI chat turn with SSE streaming, usage settlement surplus refund, stateless & no tools.
    server.push(openai_sse_text(&["Granica wynosi ", "0."], 100, 10));
    let prep_oai = chat
        .prepare_target(
            conv,
            &openai_target,
            "Policz granicę.".into(),
            vec![],
            &[],
            500,
        )
        .unwrap();
    let reserved_oai = prep_oai.manifest().reserved_microusd;
    assert!(reserved_oai > 300); // conservative debit for 500 output cap
    let appr_oai = chat.approve(&prep_oai).unwrap();
    let att_oai = chat
        .send(&prep_oai, Mode::Manual { approval: appr_oai })
        .unwrap();
    assert_eq!(att_oai.status, Status::Complete);
    assert_eq!(att_oai.response, "Granica wynosi 0.");
    // Reported usage: 100 * $2/1M + 10 * $10/1M = 200 + 100 = 300 microUSD -> surplus refunded.
    assert_eq!(att_oai.released_microusd, reserved_oai - 300);
    let captured = server.take_requests().pop().unwrap();
    assert!(captured.headers.contains(SYNTHETIC_OPENAI_KEY));
    let json: Value = serde_json::from_str(&captured.body).unwrap();
    assert_eq!(json["store"], false);
    assert!(json.get("tools").is_none());
    assert_eq!(json["stream"], true);

    // 2. Switch to Anthropic in the SAME conversation carrying local history from turn 1.
    server.push(anthropic_sse_text(
        &["Potwierdzam, ", "granica = 0."],
        120,
        20,
        "end_turn",
    ));
    let prep_ant = chat
        .prepare_target(
            conv,
            &anthropic_target,
            "Sprawdź odpowiedź.".into(),
            vec![],
            &[att_oai.id],
            500,
        )
        .unwrap();
    assert_eq!(prep_ant.manifest().history().len(), 1);
    let reserved_ant = prep_ant.manifest().reserved_microusd;
    let appr_ant = chat.approve(&prep_ant).unwrap();
    let att_ant = chat
        .send(&prep_ant, Mode::Manual { approval: appr_ant })
        .unwrap();
    assert_eq!(att_ant.status, Status::Complete);
    assert_eq!(att_ant.response, "Potwierdzam, granica = 0.");
    // Reported usage: 120 * $2/1M + 20 * $10/1M = 240 + 200 = 440 microUSD.
    assert_eq!(att_ant.released_microusd, reserved_ant - 440);
    let captured = server.take_requests().pop().unwrap();
    assert!(captured.headers.contains(SYNTHETIC_ANTHROPIC_KEY));
    assert!(captured.headers.contains("anthropic-version: 2023-06-01"));
    let json: Value = serde_json::from_str(&captured.body).unwrap();
    assert!(json.get("tools").is_none());
    assert_eq!(json["messages"].as_array().unwrap().len(), 3); // prior user, prior assistant, new user

    // 3. OCR on both OpenAI and Anthropic: exact authorized image bytes transmitted in base64,
    // author mistakes & illegible spans preserved, review -> approve -> export .tex works.
    let image = Image::from_prepared(ImageMediaType::Png, 960, 720, PL_03.to_vec()).unwrap();
    let ocr_json = ocr_json_payload();

    for (tgt, sse) in [
        (&openai_target, openai_sse_text(&[&ocr_json], 1000, 80)),
        (
            &anthropic_target,
            anthropic_sse_text(&[&ocr_json], 1000, 80, "end_turn"),
        ),
    ] {
        server.push(sse);
        let prep_ocr = chat
            .prepare_ocr_target(conv, tgt, image.clone(), 600)
            .unwrap();
        let appr_ocr = chat.approve_ocr(&prep_ocr).unwrap();
        let outcome = chat.send_ocr(&prep_ocr, appr_ocr).unwrap();
        assert_eq!(outcome.attempt.status, Status::Complete);
        let draft = outcome.draft.expect("valid OCR draft");
        let persisted: Value = serde_json::from_str(&outcome.attempt.response).unwrap();
        assert_eq!(persisted["rawModelResponse"], ocr_json);
        assert!(persisted["latex"].as_str().unwrap().contains(r"\frac"));
        assert_eq!(draft.origin().provider_id, tgt.provider);
        assert_eq!(draft.origin().recipient_id, tgt.recipient);
        assert_eq!(draft.origin().model_id, tgt.model);
        assert_eq!(draft.origin().image_sha256, image.sha256());
        assert!(matches!(
            draft.transcript().blocks.as_slice(),
            [Block::Text(_), Block::Math(m), Block::Illegible(_)] if m == r"\frac{1}{\frac{1}{2}}=3"
        ));

        let mut review = OcrReview::from_draft(draft);
        review.approve().unwrap();
        let tex = review.export_tex().unwrap();
        assert!(tex.contains(r"\frac{1}{\frac{1}{2}}=3"));

        // Verify the exact bytes encoded in the HTTP request match the authorized image SHA-256.
        let req = server.take_requests().pop().unwrap();
        let parsed: Value = serde_json::from_str(&req.body).unwrap();
        let sent_b64 = if tgt.provider == openai::PROVIDER_ID {
            assert_eq!(parsed["text"]["format"]["type"], "json_schema");
            assert_eq!(parsed["text"]["format"]["strict"], true);
            assert_eq!(parsed["store"], false);
            let url = parsed["input"][0]["content"][0]["image_url"]
                .as_str()
                .unwrap();
            url.strip_prefix("data:image/png;base64,").unwrap()
        } else {
            assert_eq!(parsed["output_config"]["format"]["type"], "json_schema");
            assert!(req.headers.contains("anthropic-version: 2026-10-21"));
            parsed["messages"][0]["content"][0]["source"]["data"]
                .as_str()
                .unwrap()
        };
        let decoded = BASE64.decode(sent_b64).unwrap();
        let sent_hash = crate::storage::hex_digest(&Sha256::digest(&decoded));
        assert_eq!(sent_hash, image.sha256());
    }

    // 4. Local deterministic provider still works inside the same registry without credentials.
    let local_target = target("deterministic", "local-test-fixture", TEXT_MODEL_ID);
    let prep_local = chat
        .prepare_target(conv, &local_target, "Lokalnie.".into(), vec![], &[], 200)
        .unwrap();
    let appr_local = chat.approve(&prep_local).unwrap();
    assert_eq!(
        chat.send(
            &prep_local,
            Mode::Manual {
                approval: appr_local
            }
        )
        .unwrap()
        .status,
        Status::Complete
    );

    // 5. Neither API key ever appears in SQLite or profile files.
    for key in [SYNTHETIC_OPENAI_KEY, SYNTHETIC_ANTHROPIC_KEY] {
        let sqlite_bytes = std::fs::read(root.join("profile.sqlite3")).unwrap();
        assert!(
            !sqlite_bytes
                .windows(key.len())
                .any(|window| window == key.as_bytes())
        );
    }
}

#[test]
fn remote_adapters_enforce_errors_no_retries_no_redirects_cancel_and_manual_key_rotation() {
    let server = LoopbackServer::start();
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let store = setup_store();
    let chat = Chat::with_registry(
        &profile.writer,
        build_registry(&server),
        Arc::clone(&store) as Arc<dyn CredentialGate>,
        500_000,
    )
    .unwrap();
    let conv = chat.create_conversation().unwrap();
    let oai = target(openai::PROVIDER_ID, openai::RECIPIENT_ID, "gpt-6-luna");
    let ant = target(
        anthropic::PROVIDER_ID,
        anthropic::RECIPIENT_ID,
        "claude-haiku-5-5",
    );

    // 1. Pre-start cancellation hits the network ZERO times and releases full reservation.
    let pre_cancel = chat
        .prepare_target(conv, &oai, "Anuluj przed HTTP.".into(), vec![], &[], 200)
        .unwrap();
    let appr = chat.approve(&pre_cancel).unwrap();
    chat.cancel(&pre_cancel).unwrap();
    assert!(matches!(
        chat.send(&pre_cancel, Mode::Manual { approval: appr }),
        Err(Failure::Cancelled)
    ));
    assert_eq!(server.hits(), 0);

    // 2. Manual approval is invalidated if the API key is rotated before send (zero HTTP hits).
    let rot_prep = chat
        .prepare_target(conv, &oai, "Rotacja po zgodzie.".into(), vec![], &[], 200)
        .unwrap();
    let rot_appr = chat.approve(&rot_prep).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(store.0.set(
        &CredentialScope::new(openai::PROVIDER_ID, openai::RECIPIENT_ID).unwrap(),
        ApiKey::new("mn-test-openai-rotated-002".into()).unwrap(),
    ))
    .unwrap();
    assert!(matches!(
        chat.send(&rot_prep, Mode::Manual { approval: rot_appr }),
        Err(Failure::Unapproved)
    ));
    assert_eq!(server.hits(), 0);

    // 3. HTTP error mapping, zero hidden retries, redirect blocked, reservation NOT released on failure.
    let error_cases = [
        (
            &oai,
            ScriptedResponse::Raw {
                status_line: "HTTP/1.1 401 Unauthorized",
                extra_headers: "",
                body: r#"{"error":{"message":"bad key"}}"#.into(),
            },
            "authentication",
        ),
        (
            &oai,
            ScriptedResponse::Raw {
                status_line: "HTTP/1.1 429 Too Many Requests",
                extra_headers: "Retry-After: 7\r\n",
                body: r#"{"error":{"message":"slow down"}}"#.into(),
            },
            "rate_limited",
        ),
        (
            &oai,
            ScriptedResponse::Raw {
                status_line: "HTTP/1.1 302 Found",
                extra_headers: "Location: https://evil.example.test/steal\r\n",
                body: String::new(),
            },
            "transport",
        ),
        (
            &ant,
            ScriptedResponse::Raw {
                status_line: "HTTP/1.1 400 Bad Request",
                extra_headers: "",
                body: r#"{"error":{"message":"prompt is too long"}}"#.into(),
            },
            "context_limit",
        ),
        (
            &ant,
            anthropic_sse_text(&[], 50, 0, "refusal"),
            "refused",
        ),
        (
            &oai,
            ScriptedResponse::ChunkedSse {
                chunks: vec![(
                    Duration::ZERO,
                    "event: response.output_text.delta\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"Część \"}\n\n"
                        .into(),
                )],
                drop_midstream: true,
            },
            "incomplete_response",
        ),
    ];

    let mut expected_hits = 0usize;
    for (tgt, scripted, expected_code) in error_cases {
        server.push(scripted);
        expected_hits += 1;
        let prep = chat
            .prepare_target(
                conv,
                tgt,
                format!("Test {expected_code}."),
                vec![],
                &[],
                200,
            )
            .unwrap();
        let appr = chat.approve(&prep).unwrap();
        let att = chat.send(&prep, Mode::Manual { approval: appr }).unwrap();
        assert_eq!(att.status, Status::Failed);
        assert_eq!(att.failure.as_deref(), Some(expected_code));
        assert_eq!(att.released_microusd, 0); // uncertain/failed attempt never refunds reservation
        assert_eq!(server.hits(), expected_hits); // zero hidden retries
    }

    // 4. Mid-stream cancellation stops SSE promptly, keeps partial text and keeps reservation.
    server.push(ScriptedResponse::ChunkedSse {
        chunks: vec![
            (
                Duration::ZERO,
                "event: response.output_text.delta\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"Pierwsza \"}\n\n"
                    .into(),
            ),
            (
                Duration::from_secs(5),
                "event: response.output_text.delta\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"Spóźniona\"}\n\n"
                    .into(),
            ),
        ],
        drop_midstream: false,
    });
    let slow = chat
        .prepare_target(conv, &oai, "Powolny strumień.".into(), vec![], &[], 200)
        .unwrap();
    let slow_appr = chat.approve(&slow).unwrap();
    let cancel_result = thread::scope(|scope| {
        let sender = scope.spawn(|| {
            chat.send(
                &slow,
                Mode::Manual {
                    approval: slow_appr,
                },
            )
        });
        thread::sleep(Duration::from_millis(120));
        chat.cancel(&slow).unwrap();
        sender.join().unwrap()
    })
    .unwrap();
    assert_eq!(cancel_result.status, Status::Cancelled);
    assert_eq!(cancel_result.response, "Pierwsza ");
    assert_eq!(cancel_result.released_microusd, 0);

    // 5. Locked credential store blocks before hitting HTTP.
    let hits_before = server.hits();
    store.0.fail_with(Some(CredentialError::Locked));
    let locked_prep = chat
        .prepare_target(conv, &ant, "Zablokowany magazyn.".into(), vec![], &[], 200)
        .unwrap();
    assert!(matches!(
        chat.approve(&locked_prep),
        Err(Failure::Credential(CredentialError::Locked))
    ));
    assert_eq!(server.hits(), hits_before);

    // 6. Conversation consent rejects switching from OpenAI to Anthropic.
    store.0.fail_with(None);
    let consent = chat
        .allow_conversation(Consent {
            conversation: conv,
            target: oai.clone(),
            sources: vec![],
            per_attempt_microusd: 50_000,
            total_microusd: 100_000,
        })
        .unwrap();
    let ant_prep = chat
        .prepare_target(conv, &ant, "Zmiana dostawcy.".into(), vec![], &[], 200)
        .unwrap();
    assert!(matches!(
        chat.send(&ant_prep, Mode::Conversation { consent }),
        Err(Failure::Unapproved)
    ));
    assert_eq!(server.hits(), hits_before);
}

#[test]
fn production_endpoints_require_https_and_exact_recipient_host() {
    let provider = OpenAiProvider::new();
    assert_eq!(provider.models().len(), 4);
    let ant = AnthropicProvider::new();
    assert_eq!(ant.models().len(), 3);
    assert!(
        super::http_stream::validate_endpoint(
            openai::DEFAULT_ENDPOINT,
            openai::RECIPIENT_ID,
            false
        )
        .is_ok()
    );
    assert!(
        super::http_stream::validate_endpoint(
            anthropic::DEFAULT_ENDPOINT,
            anthropic::RECIPIENT_ID,
            false
        )
        .is_ok()
    );
    assert_eq!(
        super::http_stream::validate_endpoint(
            "http://api.openai.com/v1/responses",
            openai::RECIPIENT_ID,
            false
        ),
        Err(ProviderError::InvalidRequest)
    );
    assert_eq!(
        super::http_stream::validate_endpoint(
            "https://evil.example.com/v1/responses",
            openai::RECIPIENT_ID,
            false
        ),
        Err(ProviderError::InvalidRequest)
    );
    // R08: Standard URL parser rejects userinfo, non-443 ports, fragments, and non-literal loopback.
    for bad in [
        "https://user:pass@api.openai.com/v1/responses",
        "https://api.openai.com:8443/v1/responses",
        "https://api.openai.com/v1/responses#frag",
        "https://api.openai.com/v1/responses\r\nX-Inject: 1",
    ] {
        assert_eq!(
            super::http_stream::validate_endpoint(bad, openai::RECIPIENT_ID, false),
            Err(ProviderError::InvalidRequest)
        );
    }
    assert!(
        super::http_stream::validate_endpoint(
            "https://api.openai.com:443/v1/responses",
            openai::RECIPIENT_ID,
            false
        )
        .is_ok()
    );
    for bad_loopback in [
        "http://localhost:11434/api/chat",
        "http://0.0.0.0:11434/api/chat",
        "http://192.168.1.10:11434/api/chat",
        "http://127.0.0.1/api/chat",
        "https://127.0.0.1:11434/api/chat",
    ] {
        assert_eq!(
            super::http_stream::validate_endpoint(bad_loopback, "127.0.0.1", true),
            Err(ProviderError::InvalidRequest)
        );
    }
    assert!(
        super::http_stream::validate_endpoint("http://127.0.0.1:11434/api/chat", "127.0.0.1", true)
            .is_ok()
    );
    assert!(
        super::http_stream::validate_endpoint("http://[::1]:11434/api/chat", "::1", true).is_ok()
    );
}

#[test]
fn r06_cancel_while_waiting_for_http_headers_preserves_reservation_on_openai_and_anthropic() {
    let server = LoopbackServer::start();
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let store = setup_store();
    let chat = Arc::new(
        Chat::with_registry(
            &profile.writer,
            build_registry(&server),
            Arc::clone(&store) as Arc<dyn CredentialGate>,
            200_000,
        )
        .unwrap(),
    );
    let conv = chat.create_conversation().unwrap();

    for tgt in [
        target(openai::PROVIDER_ID, openai::RECIPIENT_ID, "gpt-6-luna"),
        target(
            anthropic::PROVIDER_ID,
            anthropic::RECIPIENT_ID,
            "claude-haiku-5-5",
        ),
    ] {
        let (arrived_tx, arrived_rx) = std::sync::mpsc::channel();
        server.push(ScriptedResponse::DelayedHeaders {
            arrived: arrived_tx,
            header_delay: Duration::from_secs(2),
            body: String::new(),
        });
        let prep = chat
            .prepare_target(conv, &tgt, "Opóźnione nagłówki.".into(), vec![], &[], 200)
            .unwrap();
        let reserved = prep.manifest().reserved_microusd;
        assert!(reserved > 0);
        let appr = chat.approve(&prep).unwrap();
        let cancel_handle = Arc::clone(&prep.cancel);

        let waiter = thread::spawn(move || {
            arrived_rx
                .recv_timeout(Duration::from_secs(3))
                .expect("server received HTTP request");
            cancel_handle.cancel();
        });

        let attempt = chat.send(&prep, Mode::Manual { approval: appr }).unwrap();
        waiter.join().unwrap();

        assert_eq!(attempt.status, Status::Cancelled);
        // R06: HTTP request was already sent to the provider -> NEVER refund reservation.
        assert_eq!(attempt.released_microusd, 0);
        let debited: i64 = profile
            .writer
            .lock()
            .unwrap()
            .query_row("SELECT debited FROM ai_sessions", [], |r| r.get(0))
            .unwrap();
        assert!(debited >= reserved as i64);
    }
}

#[test]
fn r07_pricing_reference_values_no_double_counting_overrun_and_unpriceable_blocking() {
    use super::provider::{ImageBilling, ImageTokenModel, Pricing};

    // 1. Hand-calculated image token reference values for 960x720 (PL_03):
    assert_eq!(
        ImageTokenModel::OpenAiHighDetail {
            base_tokens: 85,
            tile_tokens: 170
        }
        .estimate_tokens(960, 720),
        765
    );
    assert_eq!(
        ImageTokenModel::OpenAiHighDetail {
            base_tokens: 85,
            tile_tokens: 170
        }
        .estimate_tokens(4000, 2000),
        1105
    );
    assert_eq!(
        ImageTokenModel::AnthropicPatches28.estimate_tokens(960, 720),
        910
    );
    assert_eq!(
        ImageTokenModel::GeminiTiles768.estimate_tokens(300, 300),
        258
    );
    assert_eq!(
        ImageTokenModel::GeminiTiles768.estimate_tokens(960, 720),
        516
    );

    // 2. Zero double counting: IncludedInInputTokens ignores image_units in cost_microusd.
    let pricing = Pricing {
        input_microusd_per_million: 2_000_000,
        output_microusd_per_million: 10_000_000,
        image_billing: ImageBilling::IncludedInInputTokens,
    };
    assert_eq!(pricing.cost_microusd(1_000, 500, 765), 7_000);
    assert_eq!(pricing.conservative_debit(1_000, 500, 765), 8_400);

    // 3. Unpriceable remote model is blocked by budget gate.
    struct UnpricedRemote {
        models: [super::provider::ModelSpec; 1],
    }
    impl Provider for UnpricedRemote {
        fn models(&self) -> &[super::provider::ModelSpec] {
            &self.models
        }
        fn estimate(
            &self,
            request: &super::provider::Request,
        ) -> Result<super::provider::Estimate, ProviderError> {
            super::provider::estimate_with_pricing(&self.models, request)
        }
        fn generate(
            &self,
            _: &super::provider::AuthorizedRequest,
            _: &super::provider::Cancellation,
            emit: &mut dyn FnMut(super::provider::Event),
        ) {
            emit(super::provider::Event::Failed(
                ProviderError::InvalidRequest,
            ));
        }
    }
    let unpriced = UnpricedRemote {
        models: [super::provider::ModelSpec {
            provider_id: "unpriced".into(),
            recipient_id: "unpriced.example".into(),
            model_id: "unknown-cost-v1".into(),
            model_version: None,
            execution: super::provider::Execution::Remote,
            input_window: 16_000,
            output_limit: 1_000,
            image_limits: None,
            price_version: None,
            pricing: None,
            requires_credential: true,
        }],
    };
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let store = setup_store();
    let reg = ProviderRegistry::new(vec![Box::new(unpriced)]).unwrap();
    let chat_unpriced = Chat::with_registry(
        &profile.writer,
        reg,
        Arc::clone(&store) as Arc<dyn CredentialGate>,
        100_000,
    )
    .unwrap();
    let conv_u = chat_unpriced.create_conversation().unwrap();
    assert!(matches!(
        chat_unpriced.prepare_target(
            conv_u,
            &target("unpriced", "unpriced.example", "unknown-cost-v1"),
            "Test".into(),
            vec![],
            &[],
            100,
        ),
        Err(Failure::Budget)
    ));

    // 4. Actual provider usage exceeding initial reservation charges overrun and blocks next send.
    let server = LoopbackServer::start();
    let dir2 = tempfile::tempdir().unwrap();
    let profile2 = Profile::open(&dir2.path().join("profile")).unwrap();
    let budget: u64 = 10_000;
    let chat = Chat::with_registry(
        &profile2.writer,
        build_registry(&server),
        Arc::clone(&store) as Arc<dyn CredentialGate>,
        budget,
    )
    .unwrap();
    let conv = chat.create_conversation().unwrap();
    let oai = target(openai::PROVIDER_ID, openai::RECIPIENT_ID, "gpt-6.2-sol");

    server.push(openai_sse_text(&["Odpowiedź."], 5_000, 1_000));
    let prep1 = chat
        .prepare_target(conv, &oai, "Krótkie.".into(), vec![], &[], 200)
        .unwrap();
    assert!(prep1.manifest().reserved_microusd < budget);
    let appr1 = chat.approve(&prep1).unwrap();
    let att1 = chat.send(&prep1, Mode::Manual { approval: appr1 }).unwrap();
    assert_eq!(att1.status, Status::Complete);
    assert_eq!(att1.released_microusd, 0);

    let debited: i64 = profile2
        .writer
        .lock()
        .unwrap()
        .query_row("SELECT debited FROM ai_sessions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(debited, budget as i64);

    let prep2 = chat
        .prepare_target(
            conv,
            &oai,
            "Kolejne po przekroczeniu.".into(),
            vec![],
            &[],
            100,
        )
        .unwrap();
    let appr2 = chat.approve(&prep2).unwrap();
    assert!(matches!(
        chat.send(&prep2, Mode::Manual { approval: appr2 }),
        Err(Failure::Budget)
    ));
    assert_eq!(server.hits(), 1);
}

#[test]
fn r08_total_request_timeout_and_r09_bounded_ocr_response_and_sse_events() {
    use super::http_stream::Timeouts;

    let server = LoopbackServer::start();
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let store = setup_store();

    let fast_timeouts = Timeouts {
        connect: Duration::from_secs(2),
        chunk: Duration::from_secs(1),
        total: Duration::from_millis(200),
    };
    let registry = ProviderRegistry::new(vec![
        Box::new(
            OpenAiProvider::with_test_endpoint(format!("{}/v1/responses", server.addr))
                .with_test_timeouts(fast_timeouts),
        ),
        Box::new(
            AnthropicProvider::with_test_endpoint(format!("{}/v1/messages", server.addr))
                .with_test_timeouts(Timeouts::default()),
        ),
    ])
    .unwrap();
    let chat = Chat::with_registry(
        &profile.writer,
        registry,
        Arc::clone(&store) as Arc<dyn CredentialGate>,
        500_000,
    )
    .unwrap();
    let conv = chat.create_conversation().unwrap();
    let oai = target(openai::PROVIDER_ID, openai::RECIPIENT_ID, "gpt-6-luna");
    let ant = target(
        anthropic::PROVIDER_ID,
        anthropic::RECIPIENT_ID,
        "claude-haiku-5-5",
    );

    // R08: Slow-drip SSE frames every 30ms beat 1s chunk timeout but hit 200ms total deadline.
    server.push(ScriptedResponse::SlowDripSse {
        count: 30,
        interval: Duration::from_millis(30),
        frame: "event: response.output_text.delta\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"a\"}\n\n".into(),
    });
    let prep_slow = chat
        .prepare_target(conv, &oai, "Wolny strumień.".into(), vec![], &[], 200)
        .unwrap();
    let appr_slow = chat.approve(&prep_slow).unwrap();
    let att_slow = chat
        .send(
            &prep_slow,
            Mode::Manual {
                approval: appr_slow,
            },
        )
        .unwrap();
    assert_eq!(att_slow.status, Status::Failed);
    assert_eq!(att_slow.failure.as_deref(), Some("incomplete_response"));
    assert_eq!(att_slow.released_microusd, 0);

    // R09: Many small SSE deltas exceeding MAX_OCR_RESPONSE_BYTES (256 KiB) abort OCR safely.
    let image = Image::from_prepared(ImageMediaType::Png, 960, 720, PL_03.to_vec()).unwrap();
    let piece = "x".repeat(1024);
    let mut chunks = Vec::new();
    chunks.push((
        Duration::ZERO,
        "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":500}}}\n\n".to_owned(),
    ));
    for _ in 0..270 {
        chunks.push((
            Duration::ZERO,
            format!(
                "event: content_block_delta\ndata: {}\n\n",
                serde_json::json!({
                    "type": "content_block_delta",
                    "delta": { "type": "text_delta", "text": piece }
                })
            ),
        ));
    }
    server.push(ScriptedResponse::ChunkedSse {
        chunks,
        drop_midstream: false,
    });
    let prep_ocr = chat.prepare_ocr_target(conv, &ant, image, 600).unwrap();
    let appr_ocr = chat.approve_ocr(&prep_ocr).unwrap();
    let ocr_outcome = chat.send_ocr(&prep_ocr, appr_ocr).unwrap();
    assert_eq!(ocr_outcome.attempt.status, Status::Failed);
    assert_eq!(
        ocr_outcome.attempt.failure.as_deref(),
        Some("malformed_response")
    );
    assert!(ocr_outcome.draft.is_none());
    assert_eq!(ocr_outcome.attempt.released_microusd, 0);

    // R09: JSON with > MAX_BLOCKS (256) is rejected before allocating.
    let too_many_blocks = serde_json::json!({
        "blocks": (0..260).map(|_| serde_json::json!({"kind": "text", "content": "a"})).collect::<Vec<_>>(),
        "uncertainties": []
    })
    .to_string();
    assert_eq!(
        super::http_stream::parse_ocr_transcript_json(&too_many_blocks),
        Err(ProviderError::MalformedResponse)
    );
}

fn gemini_sse_text(
    deltas: &[&str],
    prompt_tokens: u32,
    cand_tokens: u32,
    thought_tokens: u32,
    finish_reason: &str,
) -> ScriptedResponse {
    let mut chunks = Vec::new();
    // Include an internal thought part to prove thought parts are ignored in output text
    // while still counted in billed output tokens.
    chunks.push((
        Duration::ZERO,
        format!(
            "data: {}\n\n",
            serde_json::json!({
                "candidates": [{
                    "content": { "role": "model", "parts": [{ "thought": true, "text": "internal thought" }] }
                }]
            })
        ),
    ));
    for (idx, delta) in deltas.iter().enumerate() {
        let is_last = idx + 1 == deltas.len();
        let payload = if is_last {
            serde_json::json!({
                "candidates": [{
                    "content": { "role": "model", "parts": [{ "text": delta }] },
                    "finishReason": finish_reason
                }],
                "usageMetadata": {
                    "promptTokenCount": prompt_tokens,
                    "candidatesTokenCount": cand_tokens,
                    "thoughtsTokenCount": thought_tokens,
                    "totalTokenCount": u64::from(prompt_tokens) + u64::from(cand_tokens) + u64::from(thought_tokens)
                }
            })
        } else {
            serde_json::json!({
                "candidates": [{
                    "content": { "role": "model", "parts": [{ "text": delta }] }
                }]
            })
        };
        chunks.push((Duration::ZERO, format!("data: {payload}\n\n")));
    }
    if deltas.is_empty() {
        chunks.push((
            Duration::ZERO,
            format!(
                "data: {}\n\n",
                serde_json::json!({
                    "candidates": [{ "finishReason": finish_reason }],
                    "usageMetadata": {
                        "promptTokenCount": prompt_tokens,
                        "candidatesTokenCount": cand_tokens,
                        "thoughtsTokenCount": thought_tokens,
                        "totalTokenCount": u64::from(prompt_tokens) + u64::from(cand_tokens) + u64::from(thought_tokens)
                    }
                })
            ),
        ));
    }
    ScriptedResponse::ChunkedSse {
        chunks,
        drop_midstream: false,
    }
}

fn ollama_ndjson_text(
    deltas: &[&str],
    prompt_eval: u32,
    eval_count: u32,
    done_reason: &str,
) -> ScriptedResponse {
    let mut body = String::new();
    for delta in deltas {
        body.push_str(
            &serde_json::json!({
                "message": { "role": "assistant", "content": delta },
                "done": false
            })
            .to_string(),
        );
        body.push('\n');
    }
    body.push_str(
        &serde_json::json!({
            "message": { "role": "assistant", "content": "" },
            "done": true,
            "done_reason": done_reason,
            "prompt_eval_count": prompt_eval,
            "eval_count": eval_count
        })
        .to_string(),
    );
    body.push('\n');
    ScriptedResponse::Raw {
        status_line: "HTTP/1.1 200 OK",
        extra_headers: "Content-Type: application/x-ndjson\r\n",
        body,
    }
}

#[test]
fn t38a_gemini_and_t38b_ollama_pass_shared_contract_discovery_and_four_provider_switch() {
    let server = LoopbackServer::start();

    let vision_digest = "abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890";
    let text_digest = "1122334455667788112233445566778811223344556677881122334455667788";
    // 1. T38b discovery: local server returns vision model, text-only model, and 3 cloud/remote stubs.
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 200 OK",
        extra_headers: "Content-Type: application/json\r\n",
        body: serde_json::json!({
            "models": [
                { "name": "qwen2.5vl:7b", "size": 5_200_000_000u64, "digest": vision_digest },
                { "name": "qwen2.5:14b", "size": 8_900_000_000u64, "digest": text_digest },
                { "name": "qwen3-vl:cloud", "size": 5_000_000_000u64, "digest": "cloud111" },
                { "name": "remote-proxy:latest", "size": 1_000u64, "remote_host": "https://ollama.com" },
                { "name": "empty-stub:latest", "size": 0u64, "digest": "stub000" }
            ]
        })
        .to_string(),
    });
    // /api/show for qwen2.5vl:7b -> vision capability present
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 200 OK",
        extra_headers: "Content-Type: application/json\r\n",
        body: serde_json::json!({
            "capabilities": ["completion", "vision"],
            "model_info": { "qwen25vl.context_length": 32768 }
        })
        .to_string(),
    });
    // /api/show for qwen2.5:14b -> text only (no vision)
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 200 OK",
        extra_headers: "Content-Type: application/json\r\n",
        body: serde_json::json!({
            "capabilities": ["completion"],
            "model_info": { "qwen2.context_length": 32768 }
        })
        .to_string(),
    });

    let discovered = OllamaProvider::discover_loopback(&server.addr).unwrap();
    assert_eq!(discovered.len(), 2);
    assert!(
        discovered
            .iter()
            .any(|m| m.model_id == "qwen2.5vl:7b" && m.image_limits.is_some())
    );
    assert!(
        discovered
            .iter()
            .any(|m| m.model_id == "qwen2.5:14b" && m.image_limits.is_none())
    );
    assert!(!discovered.iter().any(|m| m.model_id.contains("cloud")
        || m.model_id.contains("remote")
        || m.model_id.contains("stub")));
    server.take_requests();

    // Non-loopback Ollama URLs are strictly refused.
    for forbidden in [
        "http://192.168.1.50:11434",
        "https://ollama.com",
        "http://localhost:11434",
    ] {
        assert_eq!(
            OllamaProvider::discover_loopback(forbidden),
            Err(ProviderError::InvalidRequest)
        );
    }

    // 2. Build 4-provider registry (OpenAI, Anthropic, Gemini, Ollama) + credentials.
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("profile");
    let profile = Profile::open(&root).unwrap();
    let store = setup_store();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        store
            .0
            .set(
                &CredentialScope::new(gemini::PROVIDER_ID, gemini::RECIPIENT_ID).unwrap(),
                ApiKey::new(SYNTHETIC_GEMINI_KEY.into()).unwrap(),
            )
            .await
            .unwrap();
    });

    let ollama = OllamaProvider::with_models(server.addr.clone(), discovered).unwrap();
    let registry = ProviderRegistry::new(vec![
        Box::new(OpenAiProvider::with_test_endpoint(format!(
            "{}/v1/responses",
            server.addr
        ))),
        Box::new(AnthropicProvider::with_test_endpoint(format!(
            "{}/v1/messages",
            server.addr
        ))),
        Box::new(GeminiProvider::with_test_base_url(format!(
            "{}/v1beta",
            server.addr
        ))),
        Box::new(ollama),
    ])
    .unwrap();
    let chat = Chat::with_registry(
        &profile.writer,
        registry,
        Arc::clone(&store) as Arc<dyn CredentialGate>,
        500_000,
    )
    .unwrap();
    let conv = chat.create_conversation().unwrap();

    // 3. Gemini chat: key ONLY in x-goog-api-key header (never query), thought parts stripped,
    // thinking tokens billed in output, exact settlement refund.
    let gem = target(gemini::PROVIDER_ID, gemini::RECIPIENT_ID, "gemini-4-neon");
    server.push(gemini_sse_text(
        &["Granica ", "wynosi 0."],
        200,
        30,
        20,
        "STOP",
    ));
    let prep_g = chat
        .prepare_target(conv, &gem, "Policz granicę.".into(), vec![], &[], 400)
        .unwrap();
    let reserved_g = prep_g.manifest().reserved_microusd;
    let appr_g = chat.approve(&prep_g).unwrap();
    let att_g = chat
        .send(&prep_g, Mode::Manual { approval: appr_g })
        .unwrap();
    assert_eq!(att_g.status, Status::Complete);
    assert_eq!(att_g.response, "Granica wynosi 0.");
    // Gemini 4 Neon ($3/1M in, $15/1M out): 200*3 + (30+20)*15 = 600 + 750 = 1350 microUSD.
    assert_eq!(att_g.released_microusd, reserved_g - 1_350);
    let req_g = server.take_requests().pop().unwrap();
    assert!(req_g.headers.contains(SYNTHETIC_GEMINI_KEY));
    assert!(!req_g.headers.contains("?key="));
    assert!(!req_g.headers.contains("&key="));
    let body_g: Value = serde_json::from_str(&req_g.body).unwrap();
    assert!(body_g.get("tools").is_none());

    // 4. Gemini OCR + Ollama OCR on exact authorized image bytes + text-only Ollama rejection.
    let image = Image::from_prepared(ImageMediaType::Png, 960, 720, PL_03.to_vec()).unwrap();
    let ocr_json = ocr_json_payload();

    // Text-only Ollama model must reject image pre-send.
    let ollama_text = target(ollama::PROVIDER_ID, ollama::RECIPIENT_ID, "qwen2.5:14b");
    assert!(matches!(
        chat.prepare_ocr_target(conv, &ollama_text, image.clone(), 500),
        Err(Failure::Provider(ProviderError::UnsupportedImage))
    ));

    // Gemini OCR
    server.push(gemini_sse_text(&[&ocr_json], 800, 90, 0, "STOP"));
    let prep_g_ocr = chat
        .prepare_ocr_target(conv, &gem, image.clone(), 600)
        .unwrap();
    let appr_g_ocr = chat.approve_ocr(&prep_g_ocr).unwrap();
    let res_g_ocr = chat.send_ocr(&prep_g_ocr, appr_g_ocr).unwrap();
    assert_eq!(res_g_ocr.attempt.status, Status::Complete);
    assert_eq!(
        res_g_ocr.draft.as_ref().unwrap().origin().image_sha256,
        image.sha256()
    );
    let req_g_ocr = server.take_requests().pop().unwrap();
    let parsed_g_ocr: Value = serde_json::from_str(&req_g_ocr.body).unwrap();
    assert_eq!(
        parsed_g_ocr["generationConfig"]["responseMimeType"],
        "application/json"
    );
    assert_eq!(
        parsed_g_ocr["generationConfig"]["responseJsonSchema"]["type"],
        "object"
    );
    let sent_g_b64 = parsed_g_ocr["contents"][0]["parts"][0]["inlineData"]["data"]
        .as_str()
        .unwrap();
    assert_eq!(
        crate::storage::hex_digest(&Sha256::digest(BASE64.decode(sent_g_b64).unwrap())),
        image.sha256()
    );

    // Ollama vision OCR (zero API cost, zero credentials, R12 pre-inference verification + NDJSON streaming)
    let ollama_vis = target(ollama::PROVIDER_ID, ollama::RECIPIENT_ID, "qwen2.5vl:7b");
    // R12: Live pre-inference check fetches /api/tags + /api/show directly before /api/chat.
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 200 OK",
        extra_headers: "Content-Type: application/json\r\n",
        body: serde_json::json!({
            "models": [
                { "name": "qwen2.5vl:7b", "size": 5_200_000_000u64, "digest": vision_digest }
            ]
        })
        .to_string(),
    });
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 200 OK",
        extra_headers: "Content-Type: application/json\r\n",
        body: serde_json::json!({
            "capabilities": ["completion", "vision"],
            "model_info": { "qwen25vl.context_length": 32768 }
        })
        .to_string(),
    });
    server.push(ollama_ndjson_text(
        &[&ocr_json[..40], &ocr_json[40..]],
        700,
        85,
        "stop",
    ));
    let prep_o_ocr = chat
        .prepare_ocr_target(conv, &ollama_vis, image.clone(), 600)
        .unwrap();
    assert_eq!(prep_o_ocr.manifest().reserved_microusd, 0);
    assert_eq!(
        prep_o_ocr.manifest().model_version.as_deref(),
        Some(vision_digest)
    );
    let appr_o_ocr = chat.approve_ocr(&prep_o_ocr).unwrap();
    let res_o_ocr = chat.send_ocr(&prep_o_ocr, appr_o_ocr).unwrap();
    assert_eq!(res_o_ocr.attempt.status, Status::Complete);
    let draft_o = res_o_ocr.draft.expect("valid Ollama OCR draft");
    assert_eq!(draft_o.origin().provider_id, ollama::PROVIDER_ID);
    assert_eq!(
        draft_o.origin().model_version.as_deref(),
        Some(vision_digest)
    );
    assert_eq!(draft_o.origin().image_sha256, image.sha256());
    let mut rev_o = OcrReview::from_draft(draft_o);
    rev_o.approve().unwrap();
    assert!(
        rev_o
            .export_tex()
            .unwrap()
            .contains(r"\frac{1}{\frac{1}{2}}=3")
    );
    let req_o_ocr = server.take_requests().pop().unwrap();
    let parsed_o_ocr: Value = serde_json::from_str(&req_o_ocr.body).unwrap();
    let sent_o_b64 = parsed_o_ocr["messages"][1]["images"][0].as_str().unwrap();
    assert_eq!(
        crate::storage::hex_digest(&Sha256::digest(BASE64.decode(sent_o_b64).unwrap())),
        image.sha256()
    );

    // 5. Ollama unloaded model (missing from live /api/tags -> UnknownModel); Gemini SAFETY -> Refused;
    //    Gemini key never persisted in SQLite.
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 200 OK",
        extra_headers: "Content-Type: application/json\r\n",
        body: serde_json::json!({ "models": [] }).to_string(),
    });
    let prep_missing = chat
        .prepare_target(conv, &ollama_vis, "Brak modelu.".into(), vec![], &[], 200)
        .unwrap();
    let appr_missing = chat.approve(&prep_missing).unwrap();
    let att_missing = chat
        .send(
            &prep_missing,
            Mode::Manual {
                approval: appr_missing,
            },
        )
        .unwrap();
    assert_eq!(att_missing.status, Status::Failed);
    assert_eq!(att_missing.failure.as_deref(), Some("unknown_model"));

    server.push(gemini_sse_text(&[], 50, 0, 0, "SAFETY"));
    let prep_ref = chat
        .prepare_target(conv, &gem, "Odmowa.".into(), vec![], &[], 200)
        .unwrap();
    let appr_ref = chat.approve(&prep_ref).unwrap();
    let att_ref = chat
        .send(&prep_ref, Mode::Manual { approval: appr_ref })
        .unwrap();
    assert_eq!(att_ref.status, Status::Failed);
    assert_eq!(att_ref.failure.as_deref(), Some("refused"));
    assert_eq!(att_ref.released_microusd, 0);

    // 6. Unavailable Ollama server (closed loopback port) -> Transport.
    let closed_port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    assert_eq!(
        OllamaProvider::discover_loopback(&format!("http://{closed_port}")),
        Err(ProviderError::Transport)
    );

    // 7. Production Gemini endpoint validation + zero key leakage to SQLite.
    assert!(
        super::http_stream::validate_endpoint(
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-4-neon:streamGenerateContent?alt=sse",
            gemini::RECIPIENT_ID,
            false
        )
        .is_ok()
    );
    let sqlite_bytes = std::fs::read(root.join("profile.sqlite3")).unwrap();
    assert!(
        !sqlite_bytes
            .windows(SYNTHETIC_GEMINI_KEY.len())
            .any(|w| w == SYNTHETIC_GEMINI_KEY.as_bytes())
    );
}

#[test]
fn r10_conversation_overrun_no_panic_and_r11_concurrent_refund_never_resurrects_budget() {
    // Part A (R10): Conversation consent overrun (actual > total) while session still has budget.
    // Must never underflow/panic, must block subsequent conversation attempts, and must preserve
    // exact unbounded actual_spent while allowing unrelated manual attempts within session budget.
    {
        let server = LoopbackServer::start();
        let dir = tempfile::tempdir().unwrap();
        let profile = Profile::open(&dir.path().join("profile")).unwrap();
        let store = setup_store();
        let chat = Chat::with_registry(
            &profile.writer,
            build_registry(&server),
            Arc::clone(&store) as Arc<dyn CredentialGate>,
            100_000,
        )
        .unwrap();
        let conv = chat.create_conversation().unwrap();
        let oai = target(openai::PROVIDER_ID, openai::RECIPIENT_ID, "gpt-6.2-sol");
        let consent = chat
            .allow_conversation(Consent {
                conversation: conv,
                target: oai.clone(),
                sources: vec![],
                per_attempt_microusd: 10_000,
                total_microusd: 10_000,
            })
            .unwrap();

        // Actual usage: 5_000 in ($2/1M = 10_000) + 1_000 out ($10/1M = 10_000) = 20_000 microUSD (> 10_000 consent total).
        server.push(openai_sse_text(&["Przekroczenie rozmowy."], 5_000, 1_000));
        let prep1 = chat
            .prepare_target(conv, &oai, "Pierwsze.".into(), vec![], &[], 200)
            .unwrap();
        assert!(prep1.manifest().reserved_microusd <= 10_000);
        let att1 = chat.send(&prep1, Mode::Conversation { consent }).unwrap();
        assert_eq!(att1.status, Status::Complete);
        assert_eq!(att1.actual_cost_microusd, Some(20_000));

        // Next conversation attempt must fail with Budget (NOT panic on u64 underflow!).
        let prep2 = chat
            .prepare_target(conv, &oai, "Drugie w rozmowie.".into(), vec![], &[], 200)
            .unwrap();
        assert!(matches!(
            chat.send(&prep2, Mode::Conversation { consent }),
            Err(Failure::Budget)
        ));
        assert_eq!(server.hits(), 1);

        // Verify durable unbounded actual_spent on both ai_consents and ai_sessions.
        let (consent_spent, consent_open, consent_debited): (i64, i64, i64) = profile
            .writer
            .lock()
            .unwrap()
            .query_row(
                "SELECT actual_spent, open_reserved, debited FROM ai_consents WHERE id = ?1",
                [consent.to_string()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(consent_spent, 20_000);
        assert_eq!(consent_open, 0);
        assert_eq!(consent_debited, 10_000);

        // Session still has 80_000 left -> manual attempt in same session succeeds cleanly.
        server.push(openai_sse_text(&["Ręczne ok."], 100, 20));
        let appr_manual = chat.approve(&prep2).unwrap();
        let att_manual = chat
            .send(
                &prep2,
                Mode::Manual {
                    approval: appr_manual,
                },
            )
            .unwrap();
        assert_eq!(att_manual.status, Status::Complete);
        assert_eq!(att_manual.actual_cost_microusd, Some(400));
    }

    // Part B (R11): Concurrent attempts A and B under session budget 12_000.
    // A overruns to actual_cost 20_000 while B is open; B then finishes with actual_cost 400
    // (refunding most of its reservation). B's refund MUST NOT resurrect fake budget!
    {
        let server = LoopbackServer::start();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("profile");
        let profile = Profile::open(&root).unwrap();
        let store = setup_store();
        let chat = Chat::with_registry(
            &profile.writer,
            build_registry(&server),
            Arc::clone(&store) as Arc<dyn CredentialGate>,
            12_000,
        )
        .unwrap();
        let conv = chat.create_conversation().unwrap();
        let oai = target(openai::PROVIDER_ID, openai::RECIPIENT_ID, "gpt-6.2-sol");

        let (b_arrived_tx, b_arrived_rx) = std::sync::mpsc::channel();
        // Queue B's delayed response first (B will connect first and hold headers open),
        // then A's immediate huge-overrun response.
        let b_sse = match openai_sse_text(&["Tanie B."], 100, 20) {
            ScriptedResponse::ChunkedSse { chunks, .. } => {
                chunks.into_iter().map(|(_, s)| s).collect::<String>()
            }
            _ => unreachable!(),
        };
        server.push(ScriptedResponse::DelayedHeaders {
            arrived: b_arrived_tx,
            header_delay: Duration::from_millis(250),
            body: b_sse,
        });
        server.push(openai_sse_text(&["Drogie A."], 5_000, 1_000));

        let prep_b = chat
            .prepare_target(conv, &oai, "Równoległe B.".into(), vec![], &[], 200)
            .unwrap();
        let appr_b = chat.approve(&prep_b).unwrap();
        let prep_a = chat
            .prepare_target(conv, &oai, "Równoległe A.".into(), vec![], &[], 200)
            .unwrap();
        let appr_a = chat.approve(&prep_a).unwrap();

        let (att_a, att_b) = thread::scope(|s| {
            let handle_b = s.spawn(|| {
                chat.send(&prep_b, Mode::Manual { approval: appr_b })
                    .unwrap()
            });

            // Wait until B is open in-flight on the server before launching A.
            b_arrived_rx
                .recv_timeout(Duration::from_secs(3))
                .expect("B reached server");

            // A runs and completes with actual cost 20_000 while B is still open!
            let att_a = chat
                .send(&prep_a, Mode::Manual { approval: appr_a })
                .unwrap();

            // B now completes with actual cost 400 (releasing most of its reservation).
            let att_b = handle_b.join().unwrap();
            (att_a, att_b)
        });
        assert_eq!(att_a.status, Status::Complete);
        assert_eq!(att_a.actual_cost_microusd, Some(20_000));
        assert_eq!(att_b.status, Status::Complete);
        assert_eq!(att_b.actual_cost_microusd, Some(400));
        assert!(att_b.released_microusd > 0);

        // Durable actual_spent must equal exact 20_400 (NOT clamped to 12_000 and NOT reduced below 12_000 by B's refund!).
        let (sess_spent, sess_open, sess_debited): (i64, i64, i64) = profile
            .writer
            .lock()
            .unwrap()
            .query_row(
                "SELECT actual_spent, open_reserved, debited FROM ai_sessions",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(sess_spent, 20_400);
        assert_eq!(sess_open, 0);
        assert_eq!(sess_debited, 12_000);

        // Attempt C MUST still be refused with Failure::Budget despite B's refund!
        let prep_c = chat
            .prepare_target(conv, &oai, "Próba C po zwrocie B.".into(), vec![], &[], 100)
            .unwrap();
        let appr_c = chat.approve(&prep_c).unwrap();
        assert!(matches!(
            chat.send(&prep_c, Mode::Manual { approval: appr_c }),
            Err(Failure::Budget)
        ));
        assert_eq!(server.hits(), 2);

        // Restart preserves full durable actual_spent and per-attempt actual_cost.
        drop(chat);
        drop(profile);
        let reopened = Profile::open(&root).unwrap();
        let reopened_spent: i64 = reopened
            .writer
            .lock()
            .unwrap()
            .query_row("SELECT actual_spent FROM ai_sessions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(reopened_spent, 20_400);
    }
}

#[test]
fn r12_ollama_pre_inference_verification_blocks_remote_swap_digest_change_and_oversized_metadata() {
    let server = LoopbackServer::start();

    // 1. Initial discovery sees a valid local vision model with pinned digest.
    let pinned_digest = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 200 OK",
        extra_headers: "Content-Type: application/json\r\n",
        body: serde_json::json!({
            "models": [
                { "name": "qwen2.5vl:7b", "size": 5_200_000_000u64, "digest": pinned_digest }
            ]
        })
        .to_string(),
    });
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 200 OK",
        extra_headers: "Content-Type: application/json\r\n",
        body: serde_json::json!({
            "capabilities": ["completion", "vision"],
            "modelfile": "FROM /var/lib/ollama/blobs/sha256-local",
            "model_info": { "qwen25vl.context_length": 32768 }
        })
        .to_string(),
    });
    let discovered = OllamaProvider::discover_loopback(&server.addr).unwrap();
    assert_eq!(discovered.len(), 1);
    assert_eq!(discovered[0].model_version.as_deref(), Some(pinned_digest));
    server.take_requests();

    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let store = setup_store();
    let ollama = OllamaProvider::with_models(server.addr.clone(), discovered).unwrap();
    let registry = ProviderRegistry::new(vec![Box::new(ollama)]).unwrap();
    let chat = Chat::with_registry(
        &profile.writer,
        registry,
        Arc::clone(&store) as Arc<dyn CredentialGate>,
        100_000,
    )
    .unwrap();
    let conv = chat.create_conversation().unwrap();
    let tgt = target(ollama::PROVIDER_ID, ollama::RECIPIENT_ID, "qwen2.5vl:7b");
    let image = Image::from_prepared(ImageMediaType::Png, 960, 720, PL_03.to_vec()).unwrap();

    // 2. SWAP-TO-REMOTE AFTER DISCOVERY: /api/tags still matches digest, but /api/show
    //    reveals the model was replaced with a cloud/remote proxy (remote_host / FROM https://).
    //    Inference MUST abort before /api/chat receives any user image!
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 200 OK",
        extra_headers: "Content-Type: application/json\r\n",
        body: serde_json::json!({
            "models": [
                { "name": "qwen2.5vl:7b", "size": 5_200_000_000u64, "digest": pinned_digest }
            ]
        })
        .to_string(),
    });
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 200 OK",
        extra_headers: "Content-Type: application/json\r\n",
        body: serde_json::json!({
            "capabilities": ["completion", "vision"],
            "remote_host": "https://api.ollama.com",
            "modelfile": "FROM https://ollama.com/library/qwen2.5vl:cloud"
        })
        .to_string(),
    });
    let prep1 = chat
        .prepare_ocr_target(conv, &tgt, image.clone(), 500)
        .unwrap();
    assert_eq!(
        prep1.manifest().model_version.as_deref(),
        Some(pinned_digest)
    );
    let appr1 = chat.approve_ocr(&prep1).unwrap();
    let res1 = chat.send_ocr(&prep1, appr1).unwrap();
    assert_eq!(res1.attempt.status, Status::Failed);
    assert_eq!(res1.attempt.failure.as_deref(), Some("invalid_request"));
    assert!(res1.draft.is_none());
    let reqs1 = server.take_requests();
    assert_eq!(reqs1.len(), 2);
    assert!(reqs1.iter().all(|r| !r.headers.contains("/api/chat")));

    // 3. DIGEST SWAP AFTER DISCOVERY: /api/tags returns a different digest for the same tag.
    //    Inference MUST abort before /api/chat!
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 200 OK",
        extra_headers: "Content-Type: application/json\r\n",
        body: serde_json::json!({
            "models": [
                { "name": "qwen2.5vl:7b", "size": 5_200_000_000u64, "digest": "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff" }
            ]
        })
        .to_string(),
    });
    let prep2 = chat
        .prepare_ocr_target(conv, &tgt, image.clone(), 500)
        .unwrap();
    let appr2 = chat.approve_ocr(&prep2).unwrap();
    let res2 = chat.send_ocr(&prep2, appr2).unwrap();
    assert_eq!(res2.attempt.status, Status::Failed);
    assert_eq!(res2.attempt.failure.as_deref(), Some("invalid_request"));
    let reqs2 = server.take_requests();
    assert_eq!(reqs2.len(), 1);
    assert!(reqs2.iter().all(|r| !r.headers.contains("/api/chat")));

    // 4. METADATA READ ERROR (/api/show 500): fail closed, zero /api/chat calls.
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 200 OK",
        extra_headers: "Content-Type: application/json\r\n",
        body: serde_json::json!({
            "models": [
                { "name": "qwen2.5vl:7b", "size": 5_200_000_000u64, "digest": pinned_digest }
            ]
        })
        .to_string(),
    });
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 500 Internal Server Error",
        extra_headers: "",
        body: "err".into(),
    });
    let prep3 = chat
        .prepare_ocr_target(conv, &tgt, image.clone(), 500)
        .unwrap();
    let appr3 = chat.approve_ocr(&prep3).unwrap();
    let res3 = chat.send_ocr(&prep3, appr3).unwrap();
    assert_eq!(res3.attempt.status, Status::Failed);
    assert_eq!(res3.attempt.failure.as_deref(), Some("transport"));
    let reqs3 = server.take_requests();
    assert!(reqs3.iter().all(|r| !r.headers.contains("/api/chat")));

    // 5. OVERSIZED /api/tags (> 1 MiB) is rejected before parsing.
    let huge_tags = format!(
        "{{\"models\":[{{\"name\":\"{}\"}}]}}",
        "a".repeat(ollama::MAX_TAGS_BYTES + 128)
    );
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 200 OK",
        extra_headers: "Content-Type: application/json\r\n",
        body: huge_tags,
    });
    assert_eq!(
        OllamaProvider::discover_loopback(&server.addr),
        Err(ProviderError::MalformedResponse)
    );
    server.take_requests();

    // 6. UNVERIFIED STATIC MODEL (OllamaProvider::new() with model_version: None) refuses inference.
    let unverified_reg = ProviderRegistry::new(vec![Box::new(OllamaProvider::new())]).unwrap();
    let chat_unv = Chat::with_registry(
        &profile.writer,
        unverified_reg,
        Arc::clone(&store) as Arc<dyn CredentialGate>,
        100_000,
    )
    .unwrap();
    let conv_u = chat_unv.create_conversation().unwrap();
    let prep_u = chat_unv
        .prepare_ocr_target(conv_u, &tgt, image, 500)
        .unwrap();
    assert_eq!(prep_u.manifest().model_version, None);
    let appr_u = chat_unv.approve_ocr(&prep_u).unwrap();
    let res_u = chat_unv.send_ocr(&prep_u, appr_u).unwrap();
    assert_eq!(res_u.attempt.status, Status::Failed);
    assert_eq!(res_u.attempt.failure.as_deref(), Some("invalid_request"));
    assert_eq!(server.take_requests().len(), 0);

    // 7. v10: Multi-byte UTF-8 lines in Modelfile never panic, and non-64-hex digests are rejected.
    let utf8_meta = serde_json::json!({
        "modelfile": "ąb🔥\nżółć\nFROM\t/local/qwen3-vl.gguf\n"
    });
    assert!(!ollama::is_remote_or_cloud_model("qwen3-vl:8b", &utf8_meta));
    let utf8_remote_meta = serde_json::json!({
        "modelfile": "ąb🔥\nFROM\thttps://ollama.com/library/qwen3-vl:cloud\n"
    });
    assert!(ollama::is_remote_or_cloud_model(
        "qwen3-vl:8b",
        &utf8_remote_meta
    ));
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 200 OK",
        extra_headers: "Content-Type: application/json\r\n",
        body: serde_json::json!({
            "models": [
                { "name": "short-digest:latest", "size": 5_000_000_000u64, "digest": "abcdef1234567890" },
                { "name": "too-long-digest:latest", "size": 5_000_000_000u64, "digest": "a".repeat(65) }
            ]
        })
        .to_string(),
    });
    let rejected_digests = OllamaProvider::discover_loopback(&server.addr).unwrap();
    assert!(rejected_digests.is_empty());
    server.take_requests();
}

#[test]
fn v10_distinguishes_confirmed_costs_from_conservatively_retained_reservations() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("profile");
    let server = LoopbackServer::start();

    let store = setup_store();
    let profile = Profile::open(&root).unwrap();
    let chat = Chat::with_registry(
        &profile.writer,
        build_registry(&server),
        Arc::clone(&store) as Arc<dyn CredentialGate>,
        50_000,
    )
    .unwrap();
    let conv = chat.create_conversation().unwrap();
    let tgt = target(openai::PROVIDER_ID, openai::RECIPIENT_ID, "gpt-6.2-sol");

    // 1. Confirmed cost (complete with authoritative final usage: 100 in @ 2/M = 200, 20 out @ 10/M = 200 -> 400).
    server.push(openai_sse_text(&["ok"], 100, 20));
    let p1 = chat
        .prepare_target(conv, &tgt, "q1".into(), vec![], &[], 500)
        .unwrap();
    let a1 = chat.approve(&p1).unwrap();
    let att1 = chat.send(&p1, Mode::Manual { approval: a1 }).unwrap();
    assert_eq!(att1.status, Status::Complete);
    assert_eq!(att1.actual_cost_microusd, Some(400));
    assert_eq!(att1.cost_kind, Some(crate::ai::CostKind::Confirmed));

    // 2. Conservative cost (HTTP 500 error after start -> reservation retained conservatively, NOT confirmed).
    server.push(ScriptedResponse::Raw {
        status_line: "HTTP/1.1 500 Internal Server Error",
        extra_headers: "",
        body: "upstream failure".into(),
    });
    let p2 = chat
        .prepare_target(conv, &tgt, "q2".into(), vec![], &[], 500)
        .unwrap();
    let reserved_p2 = p2.manifest().reserved_microusd;
    let a2 = chat.approve(&p2).unwrap();
    let att2 = chat.send(&p2, Mode::Manual { approval: a2 }).unwrap();
    assert_eq!(att2.status, Status::Failed);
    assert_eq!(att2.released_microusd, 0);
    assert_eq!(att2.actual_cost_microusd, Some(reserved_p2));
    assert_eq!(att2.cost_kind, Some(crate::ai::CostKind::Conservative));

    // 3. Verify SQLite session ledger keeps confirmed_spent and conservative_spent separate while
    //    actual_spent equals their sum for budget enforcement.
    let writer = profile.writer.lock().unwrap();
    let (actual_spent, confirmed_spent, conservative_spent): (i64, i64, i64) = writer
        .query_row(
            "SELECT actual_spent, confirmed_spent, conservative_spent FROM ai_sessions",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(confirmed_spent, 400);
    assert_eq!(conservative_spent, reserved_p2 as i64);
    assert_eq!(actual_spent, confirmed_spent + conservative_spent);
}

#[test]
fn cloud_ocr_native_manifest_gate_binds_approval_budget_and_request_for_all_providers() {
    use super::ocr_commands::{
        CloudOcrState, EstimateOcrInput, RunOllamaOcrInput, prepare_cloud_manifest, run_cloud_ocr,
        run_cloud_ocr_with_confirmation,
    };
    let server = LoopbackServer::start();
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let store = setup_store();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(store.0.set(
            &CredentialScope::new(gemini::PROVIDER_ID, gemini::RECIPIENT_ID).unwrap(),
            ApiKey::new(SYNTHETIC_GEMINI_KEY.into()).unwrap(),
        ))
        .unwrap();
    let registry = ProviderRegistry::new(vec![
        Box::new(OpenAiProvider::with_test_endpoint(
            server.url("/v1/responses"),
        )),
        Box::new(AnthropicProvider::with_test_endpoint(
            server.url("/v1/messages"),
        )),
        Box::new(GeminiProvider::with_test_base_url(server.url("/v1beta"))),
    ])
    .unwrap();
    let budget = 500_000;
    let chat = Arc::new(
        Chat::with_remote_registry_owned(
            Arc::new(std::sync::Mutex::new(profile.open_ai_connection().unwrap())),
            registry,
            store as Arc<dyn CredentialGate>,
            budget,
        )
        .unwrap(),
    );
    let state = CloudOcrState::with_test_budget(budget, 50_000);
    let zero = CloudOcrState::with_test_budget(budget, 0);
    let input = |provider: &str, recipient: &str, model: &str| EstimateOcrInput {
        provider_id: provider.into(),
        recipient_id: recipient.into(),
        model_id: model.into(),
        media_type: "image/png".into(),
        width: 960,
        height: 720,
        prepared_base64: BASE64.encode(
            Image::prepare_from_untrusted(ImageMediaType::Png, PL_03)
                .unwrap()
                .bytes(),
        ),
        output_cap: 600,
    };
    let raw = ocr_json_payload();
    for (provider, recipient, model, event) in [
        (
            "openai",
            "api.openai.com",
            "gpt-6.2-sol",
            openai_sse_text(&[&raw], 1000, 80),
        ),
        (
            "anthropic",
            "api.anthropic.com",
            "claude-sonnet-5-5",
            anthropic_sse_text(&[&raw], 1000, 80, "end_turn"),
        ),
        (
            "gemini",
            "generativelanguage.googleapis.com",
            "gemini-4-neon",
            gemini_sse_text(&[&raw], 1000, 80, 5, "STOP"),
        ),
    ] {
        let manifest =
            prepare_cloud_manifest(&state, Arc::clone(&chat), input(provider, recipient, model))
                .unwrap();
        assert_eq!(
            manifest.request_version.as_deref(),
            Some(super::ocr::CLOUD_REQUEST_VERSION)
        );
        assert!(manifest.reserved_microusd > manifest.cost_estimate_microusd);
        let run = |hash: String, confirmed| RunOllamaOcrInput {
            attempt_id: manifest.attempt_id.clone(),
            manifest_hash: hash,
            confirmed_by_user: confirmed,
        };
        assert_eq!(
            run_cloud_ocr(&state, run(manifest.manifest_hash.clone(), false))
                .unwrap_err()
                .code,
            "unapproved"
        );
        assert_eq!(
            run_cloud_ocr(&state, run("0".repeat(64), true))
                .unwrap_err()
                .code,
            "unapproved"
        );
        assert!(server.take_requests().is_empty());
        // Even a forged true checkbox supplies no native approval. The callback
        // sees the exact sealed crop and declining consumes the attempt.
        let declined =
            prepare_cloud_manifest(&state, Arc::clone(&chat), input(provider, recipient, model))
                .unwrap();
        let declined_run = || RunOllamaOcrInput {
            attempt_id: declined.attempt_id.clone(),
            manifest_hash: declined.manifest_hash.clone(),
            confirmed_by_user: true,
        };
        let before = chat.remaining_budget().unwrap();
        assert_eq!(
            run_cloud_ocr_with_confirmation(&state, declined_run(), |prepared| {
                assert_eq!(prepared.hash(), declined.manifest_hash);
                assert_eq!(prepared.image.sha256(), declined.image_sha256);
                Ok(false)
            })
            .unwrap_err()
            .code,
            "cancelled"
        );
        assert_eq!(
            run_cloud_ocr(&state, declined_run()).unwrap_err().code,
            "notFound"
        );
        assert_eq!(chat.remaining_budget().unwrap(), before);
        assert!(server.take_requests().is_empty());
        // Revoke while the native confirmation is outstanding. A late Accept
        // cannot resurrect the claimed manifest or consume the remaining budget.
        let revoked =
            prepare_cloud_manifest(&state, Arc::clone(&chat), input(provider, recipient, model))
                .unwrap();
        let revoked_run = || RunOllamaOcrInput {
            attempt_id: revoked.attempt_id.clone(),
            manifest_hash: revoked.manifest_hash.clone(),
            confirmed_by_user: true,
        };
        assert_eq!(
            run_cloud_ocr_with_confirmation(&state, revoked_run(), |_| {
                assert_eq!(
                    run_cloud_ocr(&state, revoked_run()).unwrap_err().code,
                    "notFound"
                );
                assert!(state.cancel_test_attempt(&revoked.attempt_id).unwrap());
                Ok(true)
            })
            .unwrap_err()
            .code,
            "cancelled"
        );
        assert_eq!(chat.remaining_budget().unwrap(), before);
        assert!(server.take_requests().is_empty());
        server.push(event);
        let result = run_cloud_ocr(&state, run(manifest.manifest_hash.clone(), true)).unwrap();
        assert_eq!(result.status, "complete");
        assert_eq!(result.raw_model_response.as_deref(), Some(raw.as_str()));
        assert_eq!(result.cost_kind, Some(CostKind::Confirmed));
        assert_eq!(
            result.actual_cost_microusd,
            Some(if provider == "gemini" { 4275 } else { 2800 })
        );
        let requests = server.take_requests();
        assert_eq!(requests.len(), 1);
        assert!(!requests[0].body.contains(SYNTHETIC_OPENAI_KEY));
        assert!(!requests[0].body.contains(SYNTHETIC_ANTHROPIC_KEY));
        assert!(!requests[0].body.contains(SYNTHETIC_GEMINI_KEY));
        let body: Value = serde_json::from_str(&requests[0].body).unwrap();
        if provider == "anthropic" {
            assert_eq!(body["service_tier"], "standard_only");
        } else if provider == "gemini" {
            assert_eq!(
                body["generationConfig"]["mediaResolution"],
                "MEDIA_RESOLUTION_HIGH"
            );
            assert_eq!(manifest.image_units_estimate, Some(1120));
        }
        assert_eq!(
            run_cloud_ocr(&state, run(manifest.manifest_hash.clone(), true))
                .unwrap_err()
                .code,
            "notFound"
        );
        assert!(server.take_requests().is_empty());
        // Every cloud route reports authorization and rate-limit errors with a
        // conservative settlement and no unintended retry.
        for (status_line, failure) in [
            ("HTTP/1.1 401 Unauthorized", "authentication"),
            ("HTTP/1.1 429 Too Many Requests", "rate_limited"),
        ] {
            let denied = prepare_cloud_manifest(
                &state,
                Arc::clone(&chat),
                input(provider, recipient, model),
            )
            .unwrap();
            server.push(ScriptedResponse::Raw {
                status_line,
                extra_headers: "",
                body: "{}".into(),
            });
            let result = run_cloud_ocr(
                &state,
                RunOllamaOcrInput {
                    attempt_id: denied.attempt_id,
                    manifest_hash: denied.manifest_hash,
                    confirmed_by_user: true,
                },
            )
            .unwrap();
            assert_eq!(result.status, "failed");
            assert_eq!(result.failure.as_deref(), Some(failure));
            assert_eq!(result.actual_cost_microusd, Some(denied.reserved_microusd));
            assert_eq!(result.cost_kind, Some(CostKind::Conservative));
            assert!(result.latex.is_none());
            assert_eq!(server.take_requests().len(), 1);
        }
        // Terminal usage with malformed JSON must be retained, and a reported
        // overrun must be debited instead of silently losing the counter.
        let malformed =
            prepare_cloud_manifest(&state, Arc::clone(&chat), input(provider, recipient, model))
                .unwrap();
        let bad = "not valid JSON";
        server.push(match provider {
            "openai" => openai_sse_text(&[bad], 20_000, 100),
            "anthropic" => anthropic_sse_text(&[bad], 20_000, 100, "end_turn"),
            _ => gemini_sse_text(&[bad], 20_000, 100, 5, "STOP"),
        });
        let result = run_cloud_ocr(
            &state,
            RunOllamaOcrInput {
                attempt_id: malformed.attempt_id,
                manifest_hash: malformed.manifest_hash,
                confirmed_by_user: true,
            },
        )
        .unwrap();
        assert_eq!(result.status, "failed");
        assert_eq!(result.failure.as_deref(), Some("malformed_response"));
        assert_eq!(result.raw_model_response.as_deref(), Some(bad));
        assert!(result.actual_cost_microusd.unwrap() > malformed.reserved_microusd);
        assert!(result.latex.is_none());
        assert_eq!(server.take_requests().len(), 1);
        let blocked =
            prepare_cloud_manifest(&zero, Arc::clone(&chat), input(provider, recipient, model))
                .unwrap();
        assert_eq!(
            run_cloud_ocr(
                &zero,
                RunOllamaOcrInput {
                    attempt_id: blocked.attempt_id.clone(),
                    manifest_hash: blocked.manifest_hash,
                    confirmed_by_user: true,
                }
            )
            .unwrap_err()
            .code,
            "budget"
        );
        assert!(zero.cancel_test_attempt(&blocked.attempt_id).unwrap());
        assert!(server.take_requests().is_empty());
    }
    assert!(chat.remaining_budget().unwrap() < budget);
}

#[test]
fn cloud_gemini_malformed_usage_timeout_and_cancel_keep_reservation() {
    use super::http_stream::Timeouts;
    let server = LoopbackServer::start();
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let store = setup_store();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(store.0.set(
            &CredentialScope::new(gemini::PROVIDER_ID, gemini::RECIPIENT_ID).unwrap(),
            ApiKey::new(SYNTHETIC_GEMINI_KEY.into()).unwrap(),
        ))
        .unwrap();
    let registry = ProviderRegistry::new(vec![Box::new(
        GeminiProvider::with_test_base_url(server.url("/v1beta")).with_test_timeouts(Timeouts {
            connect: Duration::from_secs(1),
            chunk: Duration::from_millis(150),
            total: Duration::from_millis(250),
        }),
    )])
    .unwrap();
    let chat = Chat::with_registry(
        &profile.writer,
        registry,
        store as Arc<dyn CredentialGate>,
        500_000,
    )
    .unwrap();
    let convo = chat.create_conversation().unwrap();
    let tgt = target(
        "gemini",
        "generativelanguage.googleapis.com",
        "gemini-4-neon",
    );
    let image = Image::from_prepared(ImageMediaType::Png, 960, 720, PL_03.to_vec()).unwrap();
    let raw = ocr_json_payload();
    let payload = serde_json::json!({
        "candidates": [{"content": {"parts": [{"text": raw}]}, "finishReason": "STOP"}],
        "usageMetadata": {"promptTokenCount": 1000, "candidatesTokenCount": 50, "thoughtsTokenCount": -1}
    });
    server.push(ScriptedResponse::ChunkedSse {
        chunks: vec![(Duration::ZERO, format!("data: {payload}\n\n"))],
        drop_midstream: false,
    });
    let prepared = chat
        .prepare_ocr_target(convo, &tgt, image.clone(), 600)
        .unwrap();
    let result = chat
        .send_ocr(&prepared, chat.approve_ocr(&prepared).unwrap())
        .unwrap();
    assert_eq!(result.attempt.status, Status::Complete);
    assert_eq!(result.attempt.cost_kind, Some(CostKind::Conservative));
    assert_eq!(
        result.attempt.actual_cost_microusd,
        Some(prepared.manifest().reserved_microusd)
    );

    for cancel in [false, true] {
        let (arrived, received) = std::sync::mpsc::channel();
        server.push(ScriptedResponse::DelayedHeaders {
            arrived,
            header_delay: Duration::from_millis(500),
            body: String::new(),
        });
        let prepared = chat
            .prepare_ocr_target(convo, &tgt, image.clone(), 600)
            .unwrap();
        let approved = chat.approve_ocr(&prepared).unwrap();
        let handle = Arc::clone(&prepared.cancel);
        let waiter = thread::spawn(move || {
            received.recv_timeout(Duration::from_secs(2)).unwrap();
            if cancel {
                handle.cancel();
            }
        });
        let result = chat.send_ocr(&prepared, approved).unwrap();
        waiter.join().unwrap();
        assert_eq!(
            result.attempt.status,
            if cancel {
                Status::Cancelled
            } else {
                Status::Failed
            }
        );
        assert_eq!(result.attempt.cost_kind, Some(CostKind::Conservative));
        assert_eq!(
            result.attempt.actual_cost_microusd,
            Some(prepared.manifest().reserved_microusd)
        );
        assert!(result.draft.is_none());
        // Allow this scripted server connection to finish before the next request.
        thread::sleep(Duration::from_millis(550));
    }

    // Inconsistent totals must not allow a refund, even for an otherwise valid
    // JSON result. The larger reported total establishes a conservative overrun.
    let payload = serde_json::json!({
        "candidates": [{"content": {"parts": [{"text": raw}]}, "finishReason": "STOP"}],
        "usageMetadata": {"promptTokenCount": 20, "candidatesTokenCount": 10, "totalTokenCount": 30_000}
    });
    server.push(ScriptedResponse::ChunkedSse {
        chunks: vec![(Duration::ZERO, format!("data: {payload}\n\n"))],
        drop_midstream: false,
    });
    let prepared = chat.prepare_ocr_target(convo, &tgt, image, 600).unwrap();
    let result = chat
        .send_ocr(&prepared, chat.approve_ocr(&prepared).unwrap())
        .unwrap();
    assert_eq!(result.attempt.status, Status::Complete);
    assert_eq!(result.attempt.cost_kind, Some(CostKind::Conservative));
    assert_eq!(result.attempt.actual_cost_microusd, Some(449_760));
    assert_eq!(result.attempt.released_microusd, 0);
}

#[test]
fn cloud_ocr_cumulative_usage_and_storage_failure_keep_known_overrun() {
    let server = LoopbackServer::start();
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(&dir.path().join("profile")).unwrap();
    let registry = ProviderRegistry::new(vec![
        Box::new(OpenAiProvider::with_test_endpoint(
            server.url("/v1/responses"),
        )),
        Box::new(AnthropicProvider::with_test_endpoint(
            server.url("/v1/messages"),
        )),
    ])
    .unwrap();
    let chat = Chat::with_registry(
        &profile.writer,
        registry,
        setup_store() as Arc<dyn CredentialGate>,
        100_000,
    )
    .unwrap();
    let conversation = chat.create_conversation().unwrap();
    let image = Image::from_prepared(ImageMediaType::Png, 960, 720, PL_03.to_vec()).unwrap();
    let raw = ocr_json_payload();
    let ant = target("anthropic", "api.anthropic.com", "claude-sonnet-5-5");
    let mut response = anthropic_sse_text(&[&raw], 100, 10, "end_turn");
    if let ScriptedResponse::ChunkedSse { chunks, .. } = &mut response {
        let terminal = serde_json::json!({"type":"message_delta", "delta":{"stop_reason":"end_turn"},
            "usage":{"input_tokens":2_000, "cache_read_input_tokens":500, "output_tokens":10}});
        let index = chunks.len() - 2;
        chunks[index].1 = format!("event: message_delta\ndata: {terminal}\n\n");
    }
    server.push(response);
    let prepared = chat
        .prepare_ocr_target(conversation, &ant, image.clone(), 600)
        .unwrap();
    let result = chat
        .send_ocr(&prepared, chat.approve_ocr(&prepared).unwrap())
        .unwrap();
    assert_eq!(result.attempt.actual_cost_microusd, Some(5100));
    assert_eq!(result.attempt.cost_kind, Some(CostKind::Confirmed));
    assert_eq!(result.attempt.status, Status::Complete);

    // A terminal response with inconsistent totals is conservative; if the
    // final SQLite write fails, the known overrun must nevertheless be charged.
    let oai = target("openai", "api.openai.com", "gpt-6.2-sol");
    profile
        .writer
        .lock()
        .unwrap()
        .execute_batch(
            "CREATE TEMP TRIGGER fail_completed_ocr BEFORE UPDATE OF status ON ai_attempts
         WHEN new.status = 'complete' BEGIN SELECT RAISE(FAIL, 'synthetic commit error'); END",
        )
        .unwrap();
    let mut response = openai_sse_text(&[&raw], 20, 10);
    if let ScriptedResponse::ChunkedSse { chunks, .. } = &mut response {
        let terminal = serde_json::json!({"type":"response.completed", "response":{"status":"completed",
            "usage":{"input_tokens":20, "output_tokens":10, "total_tokens":20_000}}});
        chunks.last_mut().unwrap().1 = format!("event: response.completed\ndata: {terminal}\n\n");
    }
    server.push(response);
    let prepared = chat
        .prepare_ocr_target(conversation, &oai, image.clone(), 600)
        .unwrap();
    let approval = chat.approve_ocr(&prepared).unwrap();
    assert!(matches!(
        chat.send_ocr(&prepared, approval),
        Err(Failure::Storage)
    ));
    let saved = chat
        .attempt(conversation, prepared.manifest().attempt)
        .unwrap();
    assert_eq!(saved.status, Status::Interrupted);
    assert_eq!(saved.actual_cost_microusd, Some(199_840));
    assert_eq!(saved.cost_kind, Some(CostKind::Conservative));
    assert_eq!(chat.remaining_budget().unwrap(), 0);
    let next = chat
        .prepare_ocr_target(conversation, &ant, image, 600)
        .unwrap();
    assert!(matches!(
        chat.send_ocr(&next, chat.approve_ocr(&next).unwrap()),
        Err(Failure::Budget)
    ));
    assert_eq!(server.take_requests().len(), 2);
    let (spent, reserved): (i64, i64) = profile
        .writer
        .lock()
        .unwrap()
        .query_row(
            "SELECT actual_spent, open_reserved FROM ai_sessions",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!((spent, reserved), (204_940, 0));
}
