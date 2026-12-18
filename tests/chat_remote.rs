//! Remote room members (ADR-0007): a model reached over an API answers what is addressed to it.
//! Everything runs against an in-process service and a mock provider on the loopback address; no
//! real provider is called.
#![cfg(feature = "remote")]

#[path = "support/chat_http.rs"]
mod chat_http;

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::post,
};
use mukade::bus::Bus;
use mukade::chat::client::ChatClient;
use mukade::chat::remote::{
    Context, Endpoint, Member, Model, Outcome, OutputField, Protocol, ProviderError, Settings,
    Turn, TurnRole,
};
use mukade::chat::{ChatService, ServiceConfig};
use mukade::cli::chat::{self, Command, Endpoints, Remote};
use mukade::roots::StoreRoots;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const KEY: &str = "sk-test-0123456789abcdefghijklmnop";
const HOST_TOKEN: &str = "test-host-secret";

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::var_os("MUKADE_TEST_SCRATCH_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(format!(
            "mukade-tests-remote-{tag}-{}",
            uuid::Uuid::new_v4()
        ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// One scripted answer of the mock provider.
#[derive(Clone)]
struct Scripted {
    status: u16,
    retry_after: Option<&'static str>,
    body: Value,
    /// How long the provider takes to answer.
    delay: Duration,
    /// A body that is not JSON, with its content type, instead of `body`.
    raw: Option<(&'static str, &'static str)>,
}

/// A provider that records every request and answers from a script, then with [`answer`].
#[derive(Clone, Default)]
struct Mock {
    seen: Arc<Mutex<Vec<(HeaderMap, Value)>>>,
    /// When each request came, and to which path.
    times: Arc<Mutex<Vec<Instant>>>,
    paths: Arc<Mutex<Vec<String>>>,
    script: Arc<Mutex<VecDeque<Scripted>>>,
}

/// An answer the provider stopped at the output limit, with what it counted.
fn at_limit(text: &str) -> Value {
    json!({"id": "c2", "object": "chat.completion", "created": 0, "model": "mock-model",
           "choices": [{"index": 0, "message": {"role": "assistant", "content": text},
                        "finish_reason": "length"}],
           "usage": {"prompt_tokens": 900, "completion_tokens": 256, "total_tokens": 1156,
                     "completion_tokens_details": {"reasoning_tokens": 256}}})
}

fn answer(text: &str) -> Value {
    json!({"id": "c1", "object": "chat.completion", "created": 0, "model": "mock-model-2026",
           "choices": [{"index": 0, "message": {"role": "assistant", "content": text},
                        "finish_reason": "stop"}],
           "usage": {"prompt_tokens": 1000, "completion_tokens": 7, "total_tokens": 1007,
                     "prompt_tokens_details": {"cached_tokens": 640}}})
}

async fn completions(
    State(mock): State<Mock>,
    uri: Uri,
    headers: HeaderMap,
    body: String,
) -> Response {
    mock.times.lock().unwrap().push(Instant::now());
    mock.paths.lock().unwrap().push(uri.path().to_string());
    let body = serde_json::from_str(&body).unwrap_or(Value::Null);
    mock.seen.lock().unwrap().push((headers, body));
    let next = mock.script.lock().unwrap().pop_front();
    match next {
        Some(scripted) => {
            tokio::time::sleep(scripted.delay).await;
            let status = StatusCode::from_u16(scripted.status).unwrap();
            let mut response = match scripted.raw {
                Some((kind, raw)) => (status, [("content-type", kind)], raw).into_response(),
                None => (status, Json(scripted.body)).into_response(),
            };
            if let Some(wait) = scripted.retry_after {
                response
                    .headers_mut()
                    .insert("retry-after", wait.parse().unwrap());
            }
            response
        }
        None => Json(answer("The plan holds.")).into_response(),
    }
}

impl Mock {
    async fn start() -> (Self, String) {
        let mock = Mock::default();
        let app = Router::new()
            .route("/v1/chat/completions", post(completions))
            .route("/v1/messages", post(completions))
            .route("/v1/responses", post(completions))
            .with_state(mock.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        // No trailing slash: the profile adds it.
        (mock, format!("http://{address}/v1"))
    }

    fn script(&self, status: u16, retry_after: Option<&'static str>, body: Value) {
        self.script.lock().unwrap().push_back(Scripted {
            status,
            retry_after,
            body,
            delay: Duration::ZERO,
            raw: None,
        });
    }

    /// A success status whose body is `raw`, of content type `kind`.
    fn raw(&self, kind: &'static str, raw: &'static str) {
        self.script.lock().unwrap().push_back(Scripted {
            status: 200,
            retry_after: None,
            body: Value::Null,
            delay: Duration::ZERO,
            raw: Some((kind, raw)),
        });
    }

    /// An answer that takes `delay` to come.
    fn slow(&self, delay: Duration, text: &str) {
        self.script.lock().unwrap().push_back(Scripted {
            status: 200,
            retry_after: None,
            body: answer(text),
            delay,
            raw: None,
        });
    }

    /// The conversation the `n`th call sent, without its system text: (role, text).
    fn conversation(&self, n: usize) -> Vec<(String, String)> {
        let seen = self.seen();
        seen[n].1["messages"]
            .as_array()
            .unwrap()
            .iter()
            .skip(1)
            .map(|m| {
                (
                    m["role"].as_str().unwrap().to_string(),
                    m["content"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    }

    fn seen(&self) -> Vec<(HeaderMap, Value)> {
        self.seen.lock().unwrap().clone()
    }

    fn count(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
}

struct Fixture {
    service: ChatService,
    client: ChatClient,
    /// A client with the host's credential, for what only the host may do.
    host: ChatClient,
    room: String,
}

async fn fixture(tag: &str) -> Fixture {
    let bus_dir = scratch(tag);
    let bus = Bus::open_in(&bus_dir).unwrap();
    let service_id = bus.service_id().unwrap();
    let service = ChatService::new(
        bus,
        StoreRoots::default(),
        ServiceConfig::new(
            bus_dir.canonicalize().unwrap(),
            service_id,
            uuid::Uuid::new_v4().to_string(),
            "http://127.0.0.1:39172/mcp".into(),
            "test-secret".into(),
        )
        .unwrap()
        .with_host_token(HOST_TOKEN.into())
        .unwrap(),
    )
    .unwrap();
    let client = chat_http::client(&service).await;
    let host = chat_http::client_as(&service, HOST_TOKEN).await;
    let room = client
        .call(
            "open",
            json!({"name": "design", "request_id": uuid::Uuid::new_v4().to_string()}),
        )
        .await
        .unwrap()["room_id"]
        .as_str()
        .unwrap()
        .to_string();
    Fixture {
        service,
        client,
        host,
        room,
    }
}

/// A member that writes to the remote one: its name, member id and handle.
struct Other {
    name: String,
    id: String,
    handle: String,
}

impl Fixture {
    async fn other(&self) -> Other {
        let joined = self
            .client
            .call(
                "join",
                json!({"room_id": self.room, "harness": "codex", "role": "peer",
                       "request_id": uuid::Uuid::new_v4().to_string()}),
            )
            .await
            .unwrap();
        let text = |key: &str| joined[key].as_str().unwrap().to_string();
        Other {
            name: text("name"),
            id: text("member_id"),
            handle: text("member_handle"),
        }
    }

    /// Post `text` as `from`; its event id.
    async fn send(&self, from: &Other, text: &str) -> String {
        self.client
            .call(
                "send",
                json!({"room_id": self.room, "member_handle": from.handle, "text": text,
                       "request_id": uuid::Uuid::new_v4().to_string()}),
            )
            .await
            .unwrap()["event_id"]
            .as_str()
            .unwrap()
            .to_string()
    }

    /// The messages `to` has not read yet.
    async fn unread(&self, to: &Other) -> Vec<Value> {
        let staged = self
            .client
            .call(
                "read",
                json!({"room_id": self.room, "member_handle": to.handle,
                       "budget_chars": 1_000_000}),
            )
            .await
            .unwrap();
        staged["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["kind"] == "message")
            .cloned()
            .collect()
    }

    fn settings(&self, max_replies: u32, listen: u64) -> Settings {
        Settings {
            room_id: self.room.clone(),
            room: "design".into(),
            endpoint: "gpt".into(),
            name: None,
            role: "peer".into(),
            max_replies,
            max_tokens: 256,
            listen: Duration::from_secs(listen),
        }
    }

    async fn member(&self, base_url: &str, settings: Settings) -> Member<'_> {
        self.member_with(base_url, settings, None).await
    }

    async fn member_with(
        &self,
        base_url: &str,
        settings: Settings,
        output_field: Option<OutputField>,
    ) -> Member<'_> {
        self.member_with_key(base_url, settings, output_field, KEY)
            .await
    }

    async fn member_with_key(
        &self,
        base_url: &str,
        settings: Settings,
        output_field: Option<OutputField>,
        key: &str,
    ) -> Member<'_> {
        let endpoint = Endpoint {
            protocol: Protocol::OpenaiChat,
            base_url: base_url.into(),
            model: "mock-model".into(),
            key_env: Some("MUKADE_TEST_REMOTE_KEY".into()),
            key: None,
            context_window: 32_000,
            max_output: 1_024,
            output_field,
            registry: None,
            schema_mode: None,
            extra_body: None,
            system_mode: None,
        }
        .checked()
        .unwrap();
        let model = Model::new(&endpoint, Some(key.into()), Duration::from_secs(10)).unwrap();
        Member::join(&self.client, &endpoint, model, settings)
            .await
            .unwrap()
    }

    /// Do as the host what only the host may do to `member` (`set_role`, `retire`).
    async fn as_host(&self, op: &str, member: &str, extra: Value) {
        let host = self
            .host
            .call(
                "join",
                json!({"room_id": self.room, "harness": "shinatama", "role": "peer",
                       "name": "shinatama", "host": true,
                       "request_id": uuid::Uuid::new_v4().to_string()}),
            )
            .await
            .unwrap();
        let mut args = json!({"room_id": self.room, "member_handle": host["member_handle"],
                              "member_id": member,
                              "request_id": uuid::Uuid::new_v4().to_string()});
        if let (Some(args), Some(extra)) = (args.as_object_mut(), extra.as_object()) {
            args.extend(extra.clone());
        }
        self.host.call(op, args).await.unwrap();
    }

    async fn done(self) {
        self.client.close().await;
        self.host.close().await;
        self.service.finish_shutdown().await;
    }
}

fn lines(out: &[u8]) -> Vec<Value> {
    String::from_utf8(out.to_vec())
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// EX-002, INV-001, INV-003: the sender gets one answer; the provider receives the room as a
/// conversation, the key only in its header; the member is marked remote.
#[tokio::test]
async fn an_addressed_message_is_answered_to_its_sender() {
    let f = fixture("answer").await;
    let (mock, base) = Mock::start().await;
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 2)).await;
    assert_eq!(member.name(), "gpt");
    f.send(&codex, "the plan is ready").await;
    f.send(&codex, "@gpt is the plan sound?").await;

    let mut out = Vec::new();
    let outcome = member.serve(&mut out).await.unwrap();
    assert_eq!(outcome, Outcome::Idle, "nothing else was addressed to it");

    let members = f
        .client
        .call("members", json!({"room_id": f.room}))
        .await
        .unwrap();
    let gpt = members["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "gpt")
        .unwrap()
        .clone();
    assert_eq!(gpt["harness"], "remote");
    assert_ne!(gpt["host"], json!(true));
    assert!(gpt["session"].is_null(), "no native session: {gpt}");
    member.leave().await.unwrap();

    let seen = mock.seen();
    assert_eq!(seen.len(), 1, "one call for one batch");
    let (headers, body) = &seen[0];
    assert_eq!(headers["authorization"], format!("Bearer {KEY}"));
    assert!(
        !body.to_string().contains(KEY),
        "the key is only in its header"
    );
    assert!(
        headers["user-agent"]
            .to_str()
            .unwrap()
            .starts_with("mukade/")
    );
    assert_eq!(body["model"], "mock-model");
    assert_eq!(body["max_tokens"], 256);
    assert!(body.get("tools").is_none() && body.get("temperature").is_none());
    let messages = body["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert_eq!(messages[0]["role"], "system");
    assert!(
        messages[0]["content"]
            .as_str()
            .unwrap()
            .contains("You are gpt")
    );
    assert_eq!(messages[1]["role"], "user");
    let asked = messages[1]["content"].as_str().unwrap();
    assert!(asked.contains("codex-1: the plan is ready"), "{asked}");
    assert!(
        asked.contains("codex-1 to you: @gpt is the plan sound?"),
        "{asked}"
    );

    let received = f.unread(&codex).await;
    let reply = received
        .iter()
        .find(|m| m["actor"]["name"] == "gpt")
        .unwrap();
    assert_eq!(reply["payload"]["text"], "The plan holds.");
    assert!(
        reply["recipient_ids"]
            .as_array()
            .unwrap()
            .contains(&json!(codex.id))
    );

    let report = lines(&out);
    assert_eq!(report.len(), 1, "{report:?}");
    assert_eq!(report[0]["status"], "replied");
    assert_eq!(report[0]["to"], json!([codex.name]));
    assert_eq!(report[0]["usage"]["prompt_tokens"], 1000);
    assert_eq!(report[0]["usage"]["cached_tokens"], 640);
    assert_eq!(report[0]["provider_model"], "mock-model-2026");
    assert_eq!(report[0]["event_id"], reply["event_id"]);
    assert!(report[0].get("warning").is_none(), "{report:?}");
    assert!(!String::from_utf8_lossy(&out).contains(KEY));
    assert!(
        !format!("{received:?}").contains(KEY),
        "the key is not in the room"
    );
    f.done().await;
}

/// EX-003, INV-004: a message to the room that does not address the member makes no call.
#[tokio::test]
async fn a_message_to_the_room_makes_no_call() {
    let f = fixture("unaddressed").await;
    let (mock, base) = Mock::start().await;
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 1)).await;
    f.send(&codex, "hello everyone").await;
    let mut out = Vec::new();
    assert_eq!(member.serve(&mut out).await.unwrap(), Outcome::Idle);
    member.leave().await.unwrap();
    assert_eq!(mock.count(), 0);
    assert!(out.is_empty());
    f.done().await;
}

/// A 429 is tried again after the wait the provider asked for.
#[tokio::test]
async fn a_rate_limit_is_tried_again() {
    let f = fixture("retry").await;
    let (mock, base) = Mock::start().await;
    mock.script(429, Some("1"), json!({"error": {"message": "slow down"}}));
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 1)).await;
    f.send(&codex, "@gpt still there?").await;
    let mut out = Vec::new();
    assert_eq!(member.serve(&mut out).await.unwrap(), Outcome::Idle);
    member.leave().await.unwrap();
    assert_eq!(mock.count(), 2);
    // The wait the provider asked for (1 s), not the member's own (2 s).
    let times = mock.times.lock().unwrap().clone();
    let gap = times[1] - times[0];
    assert!(
        gap >= Duration::from_millis(950) && gap < Duration::from_millis(1_900),
        "{gap:?}"
    );
    let report = lines(&out);
    assert_eq!(report[0]["status"], "replied");
    assert_eq!(report[0]["attempts"], 2);
    f.done().await;
}

/// EX-005, INV-008: a refusal reaches the sender as a notice with the status only, and ends the
/// member; the provider's body is shown nowhere.
#[tokio::test]
async fn a_refusal_sends_a_notice_and_ends_the_member() {
    let f = fixture("refusal").await;
    let (mock, base) = Mock::start().await;
    mock.script(
        401,
        None,
        json!({"error": {"message": "invalid key provider-body-marker"}}),
    );
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 5)).await;
    f.send(&codex, "@gpt review this").await;
    let mut out = Vec::new();
    let outcome = member.serve(&mut out).await.unwrap();
    assert_eq!(
        outcome,
        Outcome::ProviderFailure("the provider answered HTTP 401".into())
    );
    member.leave().await.unwrap();
    assert_eq!(mock.count(), 1, "a refusal is not tried again");

    let received = f.unread(&codex).await;
    let notice = received
        .iter()
        .find(|m| m["actor"]["name"] == "gpt")
        .unwrap();
    assert_eq!(
        notice["payload"]["text"],
        "gpt could not answer: the provider answered HTTP 401"
    );
    let report = lines(&out);
    assert_eq!(report[0]["status"], "failed");
    assert_eq!(report[0]["reason"], "http");
    let everything = format!("{received:?}{}", String::from_utf8_lossy(&out));
    assert!(!everything.contains("provider-body-marker"), "{everything}");
    f.done().await;
}

/// A refusal that may mean the context is too long (400) is asked again with half of it, and the
/// member keeps that limit; a small context refused the same way ends the member as any refusal.
#[tokio::test]
async fn a_context_refused_as_too_long_is_sent_again_with_half() {
    let f = fixture("too-long").await;
    let (mock, base) = Mock::start().await;
    mock.script(
        400,
        None,
        json!({"error": {"message": "context_length_exceeded provider-body-marker"}}),
    );
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 2)).await;
    f.send(
        &codex,
        &format!("{} @gpt which one failed?", "run passed; ".repeat(1_500)),
    )
    .await;
    let mut out = Vec::new();
    assert_eq!(member.serve(&mut out).await.unwrap(), Outcome::Idle);
    assert_eq!(mock.count(), 2, "refused once, then answered");
    let first = mock.conversation(0)[0].1.clone();
    let second = mock.conversation(1)[0].1.clone();
    assert!(
        second.len() < first.len() / 2 + 100,
        "{} {}",
        first.len(),
        second.len()
    );
    assert!(second.starts_with("[the start of this message was cut by mukade]"));
    assert!(second.ends_with("@gpt which one failed?"));
    let report = lines(&out);
    assert_eq!(report[0]["status"], "replied", "{report:?}");
    assert_eq!(report[0]["attempts"], 2);
    let limit = report[0]["context_limit"].as_u64().unwrap();
    assert!(report[0]["context"]["estimated_tokens"].as_u64().unwrap() < limit + 600);
    let warning = report[0]["warning"].as_str().unwrap();
    assert!(
        warning.contains("(HTTP 400)") && warning.contains("--context-window"),
        "{warning}"
    );
    assert!(!String::from_utf8_lossy(&out).contains("provider-body-marker"));
    // The limit stays: the next batch is sent within it at once.
    f.send(
        &codex,
        &format!("{} @gpt and now?", "still running; ".repeat(1_500)),
    )
    .await;
    let mut out = Vec::new();
    assert_eq!(member.serve(&mut out).await.unwrap(), Outcome::Idle);
    assert_eq!(mock.count(), 3);
    let report = lines(&out);
    assert_eq!(report[0]["attempts"], 1, "{report:?}");
    assert!(report[0]["context"]["estimated_tokens"].as_u64().unwrap() < limit + 600);
    member.leave().await.unwrap();

    f.done().await;

    // A short question refused with 400 is not asked again.
    let f = fixture("too-long-small").await;
    mock.script(400, None, json!({"error": {"message": "bad request"}}));
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 2)).await;
    f.send(&codex, "@gpt is the plan sound?").await;
    let mut out = Vec::new();
    assert_eq!(
        member.serve(&mut out).await.unwrap(),
        Outcome::ProviderFailure("the provider answered HTTP 400".into())
    );
    assert_eq!(mock.count(), 4, "no second call for a small context");
    member.leave().await.unwrap();
    f.done().await;
}

/// A server that cuts the context silently counts far fewer prompt tokens than it counted before
/// for as much text: the report says so. Before any call to compare with, only a count far under
/// the estimate does.
#[tokio::test]
async fn a_context_cut_by_the_server_is_reported() {
    let f = fixture("cut").await;
    let (mock, base) = Mock::start().await;
    let counted = |prompt: u64| {
        json!({"id": "c1", "object": "chat.completion", "created": 0, "model": "mock-model",
               "choices": [{"index": 0, "message": {"role": "assistant", "content": "Done."},
                            "finish_reason": "stop"}],
               "usage": {"prompt_tokens": prompt, "completion_tokens": 2, "total_tokens": prompt + 2}})
    };
    mock.script(200, None, counted(150));
    mock.script(200, None, counted(160));
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 1)).await;
    f.send(&codex, "@gpt is the plan sound?").await;
    let mut out = Vec::new();
    member.serve(&mut out).await.unwrap();
    // The same text again, ten times over: the server counted barely more.
    f.send(
        &codex,
        &format!("@gpt {}", "the plan is sound, the tests pass. ".repeat(40)),
    )
    .await;
    member.serve(&mut out).await.unwrap();
    let report = lines(&out);
    assert!(report[0].get("warning").is_none(), "{report:?}");
    let warning = report[1]["warning"].as_str().unwrap();
    assert!(
        warning.starts_with("the provider counted 160 prompt tokens"),
        "{warning}"
    );
    member.leave().await.unwrap();

    // The first call of a member: a count under an eighth of the estimate.
    mock.script(200, None, counted(10));
    let mut member = f.member(&base, f.settings(10, 1)).await;
    f.send(
        &codex,
        &format!(
            "@gpt-2 {}",
            "the plan is sound, the tests pass. ".repeat(40)
        ),
    )
    .await;
    let mut out = Vec::new();
    member.serve(&mut out).await.unwrap();
    let report = lines(&out);
    assert!(
        report[0]["warning"]
            .as_str()
            .unwrap()
            .contains("may have cut the context")
    );
    member.leave().await.unwrap();
    f.done().await;
}

/// EX-006, INV-005: after its last allowed answer the member stops; what comes later is not sent.
#[tokio::test]
async fn the_member_stops_after_its_last_answer() {
    let f = fixture("max-replies").await;
    let (mock, base) = Mock::start().await;
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(2, 30)).await;
    let mut out = Vec::new();
    let started = Instant::now();
    let driver = async {
        for n in 1..=3usize {
            f.send(&codex, &format!("@gpt question {n}")).await;
            let patience = if n < 3 { 10 } else { 1 };
            let until = Instant::now() + Duration::from_secs(patience);
            while mock.count() < n && Instant::now() < until {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            // Let the answer reach the room before the next question.
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    };
    let (outcome, ()) = tokio::join!(member.serve(&mut out), driver);
    assert_eq!(outcome.unwrap(), Outcome::MaxReplies);
    assert!(
        started.elapsed() < Duration::from_secs(25),
        "it did not wait out --listen"
    );
    member.leave().await.unwrap();
    assert_eq!(mock.count(), 2);
    let report = lines(&out);
    assert_eq!(report.len(), 2);
    assert_eq!(report[1]["replies"], 2);
    f.done().await;
}

/// Wait until the mock has had `n` calls, then a little longer for what follows them to reach
/// the room.
async fn after_calls(mock: &Mock, n: usize) {
    let until = Instant::now() + Duration::from_secs(20);
    while mock.count() < n && Instant::now() < until {
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
}

/// A question that comes while the model is answering the one before is answered next, after
/// that answer: the model reads question, answer, question, in that order.
#[tokio::test]
async fn a_question_asked_during_a_call_follows_the_answer() {
    let f = fixture("during").await;
    let (mock, base) = Mock::start().await;
    mock.slow(Duration::from_millis(1_500), "First answer.");
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 3)).await;
    let mut out = Vec::new();
    let driver = async {
        f.send(&codex, "@gpt first question").await;
        let until = Instant::now() + Duration::from_secs(10);
        while mock.count() < 1 && Instant::now() < until {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        f.send(&codex, "@gpt second question").await;
    };
    let (outcome, ()) = tokio::join!(member.serve(&mut out), driver);
    assert_eq!(outcome.unwrap(), Outcome::Idle);
    member.leave().await.unwrap();
    assert_eq!(mock.count(), 2);
    let second = mock.conversation(1);
    let roles: Vec<&str> = second.iter().map(|(role, _)| role.as_str()).collect();
    assert_eq!(roles, ["user", "assistant", "user"], "{second:?}");
    assert!(second[0].1.contains("first question"), "{second:?}");
    assert!(!second[0].1.contains("second question"), "{second:?}");
    assert_eq!(second[1].1, "First answer.");
    assert!(second[2].1.contains("second question"), "{second:?}");
    f.done().await;
}

/// The member's notices are for the senders, not part of what the model reads.
#[tokio::test]
async fn a_notice_is_not_part_of_the_conversation() {
    let f = fixture("notice").await;
    let (mock, base) = Mock::start().await;
    for _ in 0..3 {
        mock.script(503, Some("0"), json!({"error": {"message": "busy"}}));
    }
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 3)).await;
    let mut out = Vec::new();
    let driver = async {
        f.send(&codex, "@gpt first question").await;
        after_calls(&mock, 3).await;
        f.send(&codex, "@gpt second question").await;
    };
    let (outcome, ()) = tokio::join!(member.serve(&mut out), driver);
    assert_eq!(outcome.unwrap(), Outcome::Idle);
    member.leave().await.unwrap();
    assert_eq!(mock.count(), 4, "three attempts, then the next question");
    let report = lines(&out);
    assert_eq!(report[0]["status"], "failed");
    assert_eq!(report[0]["attempts"], 3);
    assert_eq!(report[1]["status"], "replied");
    let second = mock.conversation(3);
    assert_eq!(second.len(), 1, "{second:?}");
    assert!(second[0].1.contains("first question") && second[0].1.contains("second question"));
    assert!(!second[0].1.contains("could not answer"), "{second:?}");
    let notices = f.unread(&codex).await;
    assert!(
        notices
            .iter()
            .any(|m| m["payload"]["text"] == "gpt could not answer: the provider answered HTTP 503"),
        "{notices:?}"
    );
    f.done().await;
}

/// Batches that keep failing end the member; each failure is reported.
#[tokio::test]
async fn failures_in_a_row_end_the_member() {
    let f = fixture("failures").await;
    let (mock, base) = Mock::start().await;
    for _ in 0..9 {
        mock.script(500, Some("0"), json!({"error": {"message": "down"}}));
    }
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 10)).await;
    let mut out = Vec::new();
    let driver = async {
        for n in 1..=3usize {
            f.send(&codex, &format!("@gpt question {n}")).await;
            after_calls(&mock, 3 * n).await;
        }
    };
    let (outcome, ()) = tokio::join!(member.serve(&mut out), driver);
    assert_eq!(
        outcome.unwrap(),
        Outcome::ProviderFailure(
            "3 batches in a row could not be answered; the last: the provider answered HTTP 500"
                .into()
        )
    );
    member.leave().await.unwrap();
    assert_eq!(mock.count(), 9);
    let report = lines(&out);
    assert_eq!(report.len(), 3, "{report:?}");
    assert!(report.iter().all(|line| line["status"] == "failed"));
    f.done().await;
}

/// An answer that looks like a credential is not posted: the senders get a notice instead.
#[tokio::test]
async fn an_answer_that_looks_like_a_key_is_withheld() {
    let f = fixture("withheld").await;
    let (mock, base) = Mock::start().await;
    let leaked = format!("sk-ant-api03-{}", "aB3dE5gH7jK9mN1pQ3sT5vX7zA9cE1gI3kM5oQ7");
    mock.script(200, None, answer(&format!("Use {leaked} for it.")));
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 1)).await;
    f.send(&codex, "@gpt which key?").await;
    let mut out = Vec::new();
    assert_eq!(member.serve(&mut out).await.unwrap(), Outcome::Idle);
    member.leave().await.unwrap();
    let report = lines(&out);
    assert_eq!(report[0]["status"], "withheld", "{report:?}");
    assert_eq!(report[0]["replies"], 1, "it was paid for");
    let received = f.unread(&codex).await;
    let from_gpt: Vec<&Value> = received
        .iter()
        .filter(|m| m["actor"]["name"] == "gpt")
        .collect();
    assert_eq!(from_gpt.len(), 1, "{received:?}");
    let notice = from_gpt[0]["payload"]["text"].as_str().unwrap();
    assert!(
        notice.starts_with("gpt's answer was not posted"),
        "{notice}"
    );
    let everything = format!("{received:?}{}", String::from_utf8_lossy(&out));
    assert!(!everything.contains(&leaked), "{everything}");
    f.done().await;
}

#[tokio::test]
async fn the_configured_key_is_removed_from_successful_provider_responses() {
    let key = uuid::Uuid::new_v4().to_string();
    for (text, status) in [
        (format!("The provider echoed {key}"), "withheld"),
        ("The plan holds.".to_string(), "replied"),
    ] {
        let f = fixture(status).await;
        let (mock, base) = Mock::start().await;
        let mut response = answer(&text);
        response["model"] = json!(&key);
        mock.script(200, None, response);
        let codex = f.other().await;
        let mut member = f.member_with_key(&base, f.settings(1, 5), None, &key).await;
        f.send(&codex, "@gpt review the plan").await;
        let mut out = Vec::new();
        assert_eq!(member.serve(&mut out).await.unwrap(), Outcome::MaxReplies);
        member.leave().await.unwrap();

        let report = lines(&out);
        assert_eq!(report[0]["status"], status, "{report:?}");
        assert_eq!(report[0]["usage"]["completion_tokens"], 7);
        let received = f.unread(&codex).await;
        let everything = format!("{received:?}{}", String::from_utf8_lossy(&out));
        assert!(!everything.contains(&key));
        assert!(everything.contains(if status == "withheld" {
            "gpt's answer was not posted"
        } else {
            "The plan holds."
        }));
        f.done().await;
    }
}

/// A member the host made an observer stops without calling its provider.
#[tokio::test]
async fn a_member_that_can_no_longer_send_stops_without_a_call() {
    let f = fixture("role").await;
    let (mock, base) = Mock::start().await;
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 3)).await;
    f.as_host("set_role", member.member_id(), json!({"role": "observer"}))
        .await;
    f.send(&codex, "@gpt still with us?").await;
    let mut out = Vec::new();
    let outcome = member.serve(&mut out).await.unwrap();
    assert_eq!(outcome, Outcome::RoleChanged);
    assert_eq!(member.done_line(&outcome)["reason"], "role_changed");
    member.leave().await.unwrap();
    assert_eq!(mock.count(), 0);
    f.done().await;
}

/// A retired member, or one whose room was closed, ends with that reason, not with an error.
#[tokio::test]
async fn retirement_and_a_closed_room_end_the_member() {
    let f = fixture("retired").await;
    let (mock, base) = Mock::start().await;
    let mut member = f.member(&base, f.settings(10, 3)).await;
    f.as_host("retire", member.member_id(), json!({})).await;
    let mut out = Vec::new();
    let outcome = member.serve(&mut out).await.unwrap();
    assert_eq!(outcome, Outcome::Retired);
    assert_eq!(member.done_line(&outcome)["reason"], "retired");
    member.leave().await.unwrap();

    let mut member = f.member(&base, f.settings(10, 3)).await;
    f.client
        .call(
            "close",
            json!({"room_id": f.room, "request_id": uuid::Uuid::new_v4().to_string()}),
        )
        .await
        .unwrap();
    assert_eq!(member.serve(&mut out).await.unwrap(), Outcome::RoomClosed);
    member.leave().await.unwrap();
    assert_eq!(mock.count(), 0);
    assert!(out.is_empty());
    f.done().await;
}

fn args(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

#[test]
fn remote_takes_an_endpoint_a_room_and_its_bounds() {
    assert_eq!(
        chat::parse(&args("remote gpt --room design")).unwrap(),
        Command::Remote(Remote {
            endpoint: "gpt".into(),
            room: "design".into(),
            name: None,
            role: "peer".into(),
            max_replies: 10,
            max_tokens: None,
            listen: 3600,
        })
    );
    assert_eq!(
        chat::parse(&args(
            "remote gpt --room design --name critic --role lead --max-replies 3 --max-tokens 500 --listen 60"
        ))
        .unwrap(),
        Command::Remote(Remote {
            endpoint: "gpt".into(),
            room: "design".into(),
            name: Some("critic".into()),
            role: "lead".into(),
            max_replies: 3,
            max_tokens: Some(500),
            listen: 60,
        })
    );
    for bad in [
        "remote gpt",
        "remote --room design",
        "remote gpt --room design --role worker",
        "remote gpt --room design --max-replies 0",
        "remote gpt --room design --listen 0",
        "remote gpt --room design --name All",
        "remote gpt other --room design",
    ] {
        assert!(chat::parse(&args(bad)).is_err(), "{bad}");
    }
}

#[test]
fn endpoints_take_a_profile_and_never_a_key() {
    assert_eq!(
        chat::parse(&args("endpoints")).unwrap(),
        Command::Endpoints(Endpoints::List)
    );
    assert_eq!(
        chat::parse(&args("endpoints remove gpt")).unwrap(),
        Command::Endpoints(Endpoints::Remove { name: "gpt".into() })
    );
    assert_eq!(
        chat::parse(&args(
            "endpoints add gpt --protocol openai-chat --base-url https://api.openai.com/v1 --model gpt-5-mini --key-env OPENAI_API_KEY --context-window 400000"
        ))
        .unwrap(),
        Command::Endpoints(Endpoints::Add {
            name: "gpt".into(),
            protocol: Some("openai-chat".into()),
            base_url: Some("https://api.openai.com/v1".into()),
            model: Some("gpt-5-mini".into()),
            key_env: Some("OPENAI_API_KEY".into()),
            context_window: Some(400_000),
            from: None,
            offline: false,
            use_catalog_url: false,
            schema_mode: None,
            max_output: None,
            output_field: None,
            extra_body: None,
            system_mode: None,
            vault: false,
            key_stdin: false,
            replace: false,
        })
    );
    let Command::Endpoints(Endpoints::Add { output_field, .. }) = chat::parse(&args(
        "endpoints add gw --protocol openai-chat --base-url https://gw.example.com/v1 --model gpt5-prod --context-window 400000 --output-field max_completion_tokens",
    ))
    .unwrap() else {
        panic!("an add");
    };
    assert_eq!(output_field.as_deref(), Some("max_completion_tokens"));
    assert_eq!(
        chat::parse(&args("endpoints passphrase")).unwrap(),
        Command::Endpoints(Endpoints::Passphrase)
    );
    for bad in [
        "endpoints add gpt --protocol openai-chat --base-url https://x/v1 --model m",
        "endpoints add gpt --protocol openai-chat --base-url https://x/v1 --model m --context-window 8192 --key sk-x",
        "endpoints add --protocol openai-chat",
        "endpoints remove",
        "endpoints rename gpt",
        "endpoints list gpt",
        "endpoints add gpt --protocol unknown --base-url https://x/v1 --model m --context-window 8192",
        "endpoints add gpt --protocol openai-chat --base-url https://x/v1 --model m --context-window 8192 --output-field max-tokens",
        "endpoints add gpt --protocol openai-chat --base-url https://x/v1 --model m --context-window 8192 --key-stdin",
        "endpoints add gpt --vault --key-stdin --key-env GPT_KEY --protocol openai-chat --base-url https://x/v1 --model m --context-window 8192",
        "endpoints passphrase new-passphrase-here",
    ] {
        let error = chat::parse(&args(bad)).unwrap_err();
        assert_eq!(error.code, "invalid_arguments", "{bad}");
    }
}

/// A profile that names the output limit's field sends it under that name, and only it.
#[tokio::test]
async fn the_output_limit_goes_under_the_name_the_profile_gives() {
    let f = fixture("field").await;
    let (mock, base) = Mock::start().await;
    let codex = f.other().await;
    let mut member = f
        .member_with(
            &base,
            f.settings(10, 1),
            Some(OutputField::MaxCompletionTokens),
        )
        .await;
    f.send(&codex, "@gpt hello").await;
    let mut out = Vec::new();
    assert_eq!(member.serve(&mut out).await.unwrap(), Outcome::Idle);
    member.leave().await.unwrap();
    let body = &mock.seen()[0].1;
    assert_eq!(body["max_completion_tokens"], 256, "{body}");
    assert!(body.get("max_tokens").is_none(), "{body}");
    f.done().await;
}

/// A reasoning model that spends the whole limit before it writes is told apart from an empty
/// answer: the report keeps the usage, the call counts, and the senders read what to raise. An
/// answer cut by the limit reaches the room marked.
#[tokio::test]
async fn a_limit_spent_or_reached_is_said() {
    let f = fixture("limit").await;
    let (mock, base) = Mock::start().await;
    mock.script(200, None, at_limit("<think>step one, step two"));
    mock.script(200, None, at_limit("The first half of"));
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(2, 3)).await;
    let mut out = Vec::new();
    let driver = async {
        f.send(&codex, "@gpt think hard").await;
        after_calls(&mock, 1).await;
        f.send(&codex, "@gpt again").await;
    };
    let (outcome, ()) = tokio::join!(member.serve(&mut out), driver);
    assert_eq!(
        outcome.unwrap(),
        Outcome::MaxReplies,
        "both calls were paid"
    );
    member.leave().await.unwrap();
    let report = lines(&out);
    assert_eq!(report[0]["status"], "failed", "{report:?}");
    assert_eq!(report[0]["reason"], "output_limit");
    assert_eq!(report[0]["usage"]["reasoning_tokens"], 256);
    assert_eq!(report[1]["status"], "replied");
    assert_eq!(report[1]["truncated"], true);
    let received = f.unread(&codex).await;
    let texts: Vec<&str> = received
        .iter()
        .filter(|m| m["actor"]["name"] == "gpt")
        .map(|m| m["payload"]["text"].as_str().unwrap())
        .collect();
    assert!(texts[0].contains("--max-tokens"), "{texts:?}");
    assert!(texts[1].starts_with("The first half of\n\n[the model stopped at its output limit"));
    f.done().await;
}

/// Without a `Retry-After`, a 503 is tried again after the member's own wait (2 s).
#[tokio::test]
async fn without_a_wait_asked_for_the_member_waits_its_own() {
    let f = fixture("backoff").await;
    let (mock, base) = Mock::start().await;
    mock.script(503, None, json!({"error": {"message": "busy"}}));
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 1)).await;
    f.send(&codex, "@gpt still there?").await;
    let mut out = Vec::new();
    assert_eq!(member.serve(&mut out).await.unwrap(), Outcome::Idle);
    member.leave().await.unwrap();
    let times = mock.times.lock().unwrap().clone();
    assert_eq!(times.len(), 2);
    assert!(times[1] - times[0] >= Duration::from_secs(2));
    assert_eq!(lines(&out)[0]["attempts"], 2);
    f.done().await;
}

/// A sender that left before the answer: the answer goes to the room instead.
#[tokio::test]
async fn an_answer_reaches_the_room_when_its_sender_left() {
    let f = fixture("sender-left").await;
    let (mock, base) = Mock::start().await;
    let codex = f.other().await;
    let watcher = f.other().await;
    let mut member = f.member(&base, f.settings(10, 1)).await;
    f.send(&codex, "@gpt answer when I am gone").await;
    f.client
        .call(
            "leave",
            json!({"room_id": f.room, "member_handle": codex.handle,
                   "request_id": uuid::Uuid::new_v4().to_string()}),
        )
        .await
        .unwrap();
    let mut out = Vec::new();
    assert_eq!(member.serve(&mut out).await.unwrap(), Outcome::Idle);
    member.leave().await.unwrap();
    assert_eq!(mock.count(), 1);
    assert_eq!(lines(&out)[0]["status"], "replied");
    let seen: Vec<Value> = f
        .unread(&watcher)
        .await
        .into_iter()
        .filter(|m| m["actor"]["name"] == "gpt")
        .collect();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0]["payload"]["text"], "The plan holds.");
    f.done().await;
}

/// The room closed while the provider answers: the paid answer is reported (`unsent`) and the
/// member ends as for a closed room, not with an error.
#[tokio::test]
async fn the_room_closed_during_a_call_ends_the_member_cleanly() {
    let f = fixture("closed-in-call").await;
    let (mock, base) = Mock::start().await;
    mock.slow(Duration::from_secs(2), "too late");
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 20)).await;
    let mut out = Vec::new();
    let driver = async {
        f.send(&codex, "@gpt slow question").await;
        let until = Instant::now() + Duration::from_secs(10);
        while mock.count() < 1 && Instant::now() < until {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        f.client
            .call(
                "close",
                json!({"room_id": f.room, "request_id": uuid::Uuid::new_v4().to_string()}),
            )
            .await
            .unwrap();
    };
    let (outcome, ()) = tokio::join!(member.serve(&mut out), driver);
    assert_eq!(outcome.map_err(|e| e.code), Ok(Outcome::RoomClosed));
    member.leave().await.unwrap();
    let report = lines(&out);
    assert_eq!(report[0]["status"], "unsent", "{report:?}");
    assert_eq!(report[0]["usage"]["prompt_tokens"], 1000);
    f.done().await;
}

#[tokio::test]
async fn reading_through_a_snapshot_keeps_later_messages_unread() {
    let f = fixture("bounded-read").await;
    let sender = f.other().await;
    let reader = f.other().await;
    let question = f
        .send(&sender, &format!("@{} review this", reader.name))
        .await;
    let through = f.send(&sender, "context for the review").await;
    let mut page = f
        .client
        .call(
            "wait",
            json!({
                "room_id": f.room, "member_handle": reader.handle, "budget_chars": 1,
                "addressed_only": true, "timeout_seconds": 0,
            }),
        )
        .await
        .unwrap();
    assert_eq!(page["trigger_event_id"], question);
    assert_eq!(page["high_water"], through);
    let conflict = f
        .client
        .call(
            "read",
            json!({"room_id": f.room, "member_handle": reader.handle,
        "through_event_id": "0", "budget_chars": 1}),
        )
        .await
        .unwrap_err();
    assert_eq!(conflict.code, "batch_pending");
    let later = f
        .send(&sender, &format!("@{} a separate question", reader.name))
        .await;

    let mut delivered = Vec::new();
    loop {
        delivered.extend(
            page["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|event| event["event_id"].as_str().unwrap().to_string()),
        );
        f.client
            .call(
                "ack",
                json!({"room_id": f.room, "member_handle": reader.handle,
                                   "batch_id": page["batch_id"]}),
            )
            .await
            .unwrap();
        if page["remaining"] == 0 {
            break;
        }
        page = f
            .client
            .call(
                "read",
                json!({"room_id": f.room, "member_handle": reader.handle,
            "through_event_id": through, "budget_chars": 1}),
            )
            .await
            .unwrap();
        assert_eq!(page["high_water"], through);
    }
    assert_eq!(delivered.last(), Some(&through));
    assert!(!delivered.contains(&later));
    let unread = f.unread(&reader).await;
    assert_eq!(unread.len(), 1);
    assert_eq!(unread[0]["event_id"], later);
    f.done().await;
}

/// More than one batch of the room (`remaining` above 0): read in a row, one call, and the
/// question at the end is what the model reads last.
#[tokio::test]
async fn several_batches_are_read_in_a_row() {
    let f = fixture("batches").await;
    let (mock, base) = Mock::start().await;
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 1)).await;
    let trigger = f.send(&codex, "@gpt start of the review").await;
    let block: String = (0..12_000).map(|n| format!("w{:04} ", n % 9973)).collect();
    for _ in 0..20 {
        f.send(&codex, &block[..60_000]).await;
    }
    let question = f.send(&codex, "@gpt what is all this?").await;
    let mut out = Vec::new();
    assert_eq!(member.serve(&mut out).await.unwrap(), Outcome::Idle);
    member.leave().await.unwrap();
    assert_eq!(mock.count(), 1);
    let report = lines(&out);
    assert_eq!(report.len(), 1, "{report:?}");
    assert_eq!(report[0]["answered"], json!([trigger, question]));
    assert_eq!(report[0]["context"]["last_event"], json!(question));
    let messages = mock.seen()[0].1["messages"].as_array().unwrap().clone();
    let last = messages.last().unwrap()["content"].as_str().unwrap();
    assert!(last.contains("@gpt start of the review"));
    assert!(last.ends_with("codex-1 to you: @gpt what is all this?"));
    f.done().await;
}

/// An answer longer than a room message is cut to one message, with a mark.
#[tokio::test]
async fn a_long_answer_is_cut_to_one_room_message() {
    let f = fixture("long").await;
    let (mock, base) = Mock::start().await;
    mock.script(200, None, answer(&"long answer ".repeat(7_000)));
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 1)).await;
    f.send(&codex, "@gpt tell me everything").await;
    let mut out = Vec::new();
    assert_eq!(member.serve(&mut out).await.unwrap(), Outcome::Idle);
    member.leave().await.unwrap();
    let received: Vec<String> = f
        .unread(&codex)
        .await
        .iter()
        .filter(|m| m["actor"]["name"] == "gpt")
        .map(|m| m["payload"]["text"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(received.len(), 1);
    assert!(received[0].len() <= 65_536, "{}", received[0].len());
    assert!(received[0].ends_with("[mukade cut this answer: it was longer than a room message]"));
    f.done().await;
}

/// Members of one endpoint are numbered, and a name once used is not given again.
#[tokio::test]
async fn members_of_one_endpoint_are_numbered() {
    let f = fixture("numbered").await;
    let (_mock, base) = Mock::start().await;
    let mut first = f.member(&base, f.settings(10, 1)).await;
    let mut second = f.member(&base, f.settings(10, 1)).await;
    assert_eq!((first.name(), second.name()), ("gpt", "gpt-2"));
    first.leave().await.unwrap();
    let mut third = f.member(&base, f.settings(10, 1)).await;
    assert_eq!(third.name(), "gpt-3");
    second.leave().await.unwrap();
    third.leave().await.unwrap();
    f.done().await;
}

fn one_turn() -> Context {
    Context {
        system: "system".into(),
        turns: vec![Turn {
            role: TurnRole::User,
            text: "codex-1 to you: @gpt hi".into(),
        }],
        first_event: Some(1),
        last_event: Some(1),
        events: 1,
        estimated_tokens: 20,
    }
}

fn endpoint(base: &str, protocol: Protocol) -> Endpoint {
    Endpoint {
        protocol,
        base_url: base.into(),
        model: "mock-model".into(),
        key_env: Some("K".into()),
        key: None,
        context_window: 8_192,
        max_output: 512,
        output_field: None,
        registry: None,
        schema_mode: None,
        extra_body: None,
        system_mode: None,
    }
    .checked()
    .unwrap()
}

/// What each failure maps to decides whether the member tries again, goes on, or ends; none of
/// them carries the provider's text.
#[tokio::test]
async fn failures_map_to_their_kind() {
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = closed.local_addr().unwrap().port();
    drop(closed);
    let model = Model::new(
        &endpoint(&format!("http://127.0.0.1:{port}/v1"), Protocol::OpenaiChat),
        Some(KEY.into()),
        Duration::from_secs(5),
    )
    .unwrap();
    let error = model.ask(&one_turn(), 64).await.unwrap_err();
    assert_eq!(error, ProviderError::Transport("connection failed"));
    assert!(error.retryable());

    let (mock, base) = Mock::start().await;
    mock.slow(Duration::from_secs(3), "late");
    let quick = Model::new(
        &endpoint(&base, Protocol::OpenaiChat),
        Some(KEY.into()),
        Duration::from_millis(500),
    )
    .unwrap();
    assert_eq!(
        quick.ask(&one_turn(), 64).await.unwrap_err(),
        ProviderError::Timeout
    );

    let model = Model::new(
        &endpoint(&base, Protocol::OpenaiChat),
        Some(KEY.into()),
        Duration::from_secs(5),
    )
    .unwrap();
    mock.raw(
        "application/json",
        "{\"id\": \"x\", \"choices\": [ {\"message\": ",
    );
    let error = model.ask(&one_turn(), 64).await.unwrap_err();
    assert!(matches!(error, ProviderError::BadResponse(_)), "{error:?}");
    assert!(!error.refusal() && !error.retryable());
    mock.raw("text/html", "<html>gateway</html>");
    let error = model.ask(&one_turn(), 64).await.unwrap_err();
    assert!(!error.refusal(), "{error:?}");
    mock.script(
        200,
        None,
        json!({"error": {"message": "provider-body-marker"}}),
    );
    let error = model.ask(&one_turn(), 64).await.unwrap_err();
    assert!(!error.to_string().contains("provider-body-marker"));
    assert!(!error.refusal(), "{error:?}");
}

/// INV-001 and INV-005 for Anthropic and the Responses API: the output limit is in the request,
/// and the key only in its header.
#[tokio::test]
async fn anthropic_and_responses_carry_the_limit_and_the_key() {
    let (mock, base) = Mock::start().await;
    mock.script(
        200,
        None,
        json!({"id": "msg", "type": "message", "role": "assistant", "model": "mock-model",
               "content": [{"type": "text", "text": "<think>x</think>ok"}],
               "stop_reason": "end_turn", "stop_sequence": null,
               "usage": {"input_tokens": 10, "output_tokens": 2}}),
    );
    mock.script(
        200,
        None,
        json!({"id": "resp", "object": "response", "status": "completed", "model": "mock-model",
               "output": [{"type": "message", "id": "m1", "role": "assistant",
                           "status": "completed",
                           "content": [{"type": "output_text", "text": "ok", "annotations": []}]}],
               "usage": {"input_tokens": 10, "output_tokens": 2, "total_tokens": 12}}),
    );
    for protocol in [Protocol::Anthropic, Protocol::OpenaiResponses] {
        let model = Model::new(
            &endpoint(&base, protocol),
            Some(KEY.into()),
            Duration::from_secs(5),
        )
        .unwrap();
        let reply = model.ask(&one_turn(), 77).await.unwrap();
        assert_eq!(
            reply.text, "ok",
            "{protocol:?}: reasoning before the answer is left out"
        );
    }
    let seen = mock.seen();
    let paths = mock.paths.lock().unwrap().clone();
    assert_eq!(paths, ["/v1/messages", "/v1/responses"]);
    let (headers, body) = &seen[0];
    assert_eq!(headers["x-api-key"], KEY);
    assert!(headers.get("authorization").is_none());
    assert_eq!(body["max_tokens"], 77, "{body}");
    assert!(body.get("tools").is_none() && body.get("temperature").is_none());
    let (headers, body) = &seen[1];
    assert_eq!(headers["authorization"], format!("Bearer {KEY}"));
    assert_eq!(body["max_output_tokens"], 77, "{body}");
    assert!(body.get("tools").is_none() && body.get("reasoning").is_none());
    for (_, body) in &seen {
        assert!(!body.to_string().contains(KEY));
    }
}

fn cli(data: &std::path::Path, args: &[&str], env: &[(&str, &str)]) -> std::process::Output {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_mukade"));
    command
        .arg("chat")
        .args(args)
        .env("MUKADE_DATA_DIR", data)
        .env_remove("MUKADE_TEST_CLI_KEY")
        .env_remove("MUKADE_VAULT_PASSPHRASE");
    for (name, value) in env {
        command.env(name, value);
    }
    command.output().unwrap()
}

#[test]
fn simultaneous_endpoint_adds_keep_each_profile() {
    let data = scratch("cli-concurrent-endpoints").join("data");
    const NAMES: [&str; 6] = ["one", "two", "three", "four", "five", "six"];
    let start = std::sync::Barrier::new(NAMES.len());
    std::thread::scope(|scope| {
        for name in NAMES {
            let (start, data) = (&start, &data);
            scope.spawn(move || {
                start.wait();
                let result = cli(
                    data,
                    &[
                        "endpoints",
                        "add",
                        name,
                        "--protocol",
                        "openai-chat",
                        "--base-url",
                        "http://127.0.0.1:8000/v1",
                        "--model",
                        "mock",
                        "--context-window",
                        "8192",
                    ],
                    &[],
                );
                assert!(result.status.success(), "{name}: {result:?}");
            });
        }
    });
    let listed = cli(&data, &["endpoints"], &[]);
    assert!(listed.status.success(), "{listed:?}");
    let mut names: Vec<_> = lines(&listed.stdout)
        .into_iter()
        .map(|profile| profile["name"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names, ["five", "four", "one", "six", "three", "two"]);
}

/// EX-001, EX-004, EX-007 and EX-008 through the program: the profile file, the exit codes, and
/// no key read or shown.
#[test]
fn the_command_line_keeps_the_key_out() {
    let data = scratch("cli").join("data");
    let added = cli(
        &data,
        &[
            "endpoints",
            "add",
            "gpt",
            "--protocol",
            "openai-chat",
            "--base-url",
            "https://api.openai.com/v1",
            "--model",
            "gpt-5-mini",
            "--key-env",
            "MUKADE_TEST_CLI_KEY",
            "--context-window",
            "400000",
        ],
        &[],
    );
    assert!(added.status.success(), "{added:?}");
    let file = std::fs::read_to_string(data.join("endpoints.json")).unwrap();
    assert!(
        file.contains("\"base_url\": \"https://api.openai.com/v1/\""),
        "{file}"
    );
    assert!(
        file.contains("\"key_env\": \"MUKADE_TEST_CLI_KEY\""),
        "{file}"
    );
    // EX-004: no key, no member, no service.
    let missing = cli(&data, &["remote", "gpt", "--room", "design"], &[]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&missing.stderr)
            .contains("key_missing: environment variable MUKADE_TEST_CLI_KEY is not set")
    );
    // EX-007 and EX-008: refused, and the key in the URL is not repeated.
    for url in [
        "http://10.0.0.5:8000/v1",
        "https://gw.example.com/v1?api_key=sk-proj-AbCdEf0123456789AbCdEf0123456789",
    ] {
        let refused = cli(
            &data,
            &[
                "endpoints",
                "add",
                "lan",
                "--protocol",
                "openai-chat",
                "--base-url",
                url,
                "--model",
                "m",
                "--key-env",
                "VLLM_KEY",
                "--context-window",
                "8192",
            ],
            &[],
        );
        assert_eq!(refused.status.code(), Some(2), "{url}");
        let said = format!("{refused:?}");
        assert!(!said.contains("AbCdEf0123456789"), "{said}");
    }
    // The key typed, or expanded by the shell, where its variable's name goes: refused, never
    // repeated, never saved.
    for key in [
        "sk-proj-AbCdEf0123456789AbCdEf0123456789",
        "gsk_AbCdEf0123456789AbCdEf0123456789",
    ] {
        let refused = cli(
            &data,
            &[
                "endpoints",
                "add",
                "groq",
                "--protocol",
                "openai-chat",
                "--base-url",
                "https://api.groq.com/openai/v1",
                "--model",
                "m",
                "--key-env",
                key,
                "--context-window",
                "8192",
            ],
            &[],
        );
        assert_eq!(refused.status.code(), Some(2), "{key}");
        let said = format!("{refused:?}");
        assert!(!said.contains("AbCdEf0123456789"), "{said}");
        let file = std::fs::read_to_string(data.join("endpoints.json")).unwrap();
        assert!(!file.contains("AbCdEf0123456789"), "{file}");
    }
    let listed = cli(
        &data,
        &["endpoints"],
        &[("MUKADE_TEST_CLI_KEY", "sk-cli-0123456789abcdefghijkl")],
    );
    let text = String::from_utf8_lossy(&listed.stdout);
    assert!(
        text.contains("\"key_set\":true") && !text.contains("sk-cli"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(data.parent().unwrap());
}

/// A key typed in the wrong place is refused and never repeated in the error.
#[test]
fn a_key_typed_in_the_wrong_place_is_never_shown() {
    let key = "sk-proj-AbCdEf0123456789AbCdEf0123456789";
    let add = "endpoints add gpt --protocol openai-chat --base-url https://x/v1 --model m --context-window 8192";
    for bad in [
        format!("{add} --api-key={key}"),
        format!("{add} --key={key}"),
        format!("{add} --token {key}"),
        format!("{add} {key}"),
        format!("{add} --{key}"),
        format!("endpoints add {key} --protocol openai-chat"),
        format!("endpoints remove {key}"),
        format!("endpoints {key}"),
        format!("remote {key} --room design"),
        format!("remote gpt {key} --room design"),
        format!("remote gpt --room design --name {key}"),
        format!("remote gpt --room design --{key}=x"),
    ] {
        let error = chat::parse(&args(&bad)).unwrap_err();
        assert_eq!(error.code, "invalid_arguments", "{bad}");
        assert!(
            !error.message.contains("AbCdEf0123456789"),
            "{bad}: {}",
            error.message
        );
    }
}
