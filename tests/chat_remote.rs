//! Remote room members (ADR-0007): a model reached over an API answers what is addressed to it.
//! Everything runs against an in-process service and a mock provider on the loopback address; no
//! real provider is called.
#![cfg(feature = "remote")]

#[path = "support/chat_http.rs"]
mod chat_http;

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
};
use mukade::bus::Bus;
use mukade::chat::client::ChatClient;
use mukade::chat::remote::{Endpoint, Member, Model, Outcome, Protocol, Settings};
use mukade::chat::{ChatService, ServiceConfig};
use mukade::cli::chat::{self, Command, Endpoints, Remote};
use mukade::roots::StoreRoots;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const KEY: &str = "sk-test-0123456789abcdefghijklmnop";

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
}

/// A provider that records every request and answers from a script, then with [`answer`].
#[derive(Clone, Default)]
struct Mock {
    seen: Arc<Mutex<Vec<(HeaderMap, Value)>>>,
    script: Arc<Mutex<VecDeque<Scripted>>>,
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
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    mock.seen.lock().unwrap().push((headers, body));
    let next = mock.script.lock().unwrap().pop_front();
    match next {
        Some(scripted) => {
            let mut response = (
                StatusCode::from_u16(scripted.status).unwrap(),
                Json(scripted.body),
            )
                .into_response();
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
        });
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
        .unwrap(),
    )
    .unwrap();
    let client = chat_http::client(&service).await;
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

    async fn send(&self, from: &Other, text: &str) {
        self.client
            .call(
                "send",
                json!({"room_id": self.room, "member_handle": from.handle, "text": text,
                       "request_id": uuid::Uuid::new_v4().to_string()}),
            )
            .await
            .unwrap();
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
        let endpoint = Endpoint {
            protocol: Protocol::OpenaiChat,
            base_url: base_url.into(),
            model: "mock-model".into(),
            key_env: Some("MUKADE_TEST_REMOTE_KEY".into()),
            context_window: 32_000,
            max_output: 1_024,
        }
        .checked()
        .unwrap();
        let model = Model::new(&endpoint, Some(KEY.into()), Duration::from_secs(10)).unwrap();
        Member::join(&self.client, &endpoint, model, settings)
            .await
            .unwrap()
    }

    async fn done(self) {
        self.client.close().await;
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
    member.leave().await;

    let seen = mock.seen();
    assert_eq!(seen.len(), 1, "one call for one batch");
    let (headers, body) = &seen[0];
    assert_eq!(headers["authorization"], format!("Bearer {KEY}"));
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
    member.leave().await;
    assert_eq!(mock.count(), 0);
    assert!(out.is_empty());
    f.done().await;
}

/// A 429 is tried again after the wait the provider asked for.
#[tokio::test]
async fn a_rate_limit_is_tried_again() {
    let f = fixture("retry").await;
    let (mock, base) = Mock::start().await;
    mock.script(429, Some("0"), json!({"error": {"message": "slow down"}}));
    let codex = f.other().await;
    let mut member = f.member(&base, f.settings(10, 1)).await;
    f.send(&codex, "@gpt still there?").await;
    let mut out = Vec::new();
    assert_eq!(member.serve(&mut out).await.unwrap(), Outcome::Idle);
    member.leave().await;
    assert_eq!(mock.count(), 2);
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
    member.leave().await;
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
    member.leave().await;
    assert_eq!(mock.count(), 2);
    let report = lines(&out);
    assert_eq!(report.len(), 2);
    assert_eq!(report[1]["replies"], 2);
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
            protocol: "openai-chat".into(),
            base_url: "https://api.openai.com/v1".into(),
            model: "gpt-5-mini".into(),
            key_env: Some("OPENAI_API_KEY".into()),
            context_window: 400_000,
            max_output: None,
            replace: false,
        })
    );
    for bad in [
        "endpoints add gpt --protocol openai-chat --base-url https://x/v1 --model m",
        "endpoints add gpt --protocol openai-chat --base-url https://x/v1 --model m --context-window 8192 --key sk-x",
        "endpoints add --protocol openai-chat",
        "endpoints remove",
        "endpoints rename gpt",
    ] {
        let error = chat::parse(&args(bad)).unwrap_err();
        assert_eq!(error.code, "invalid_arguments", "{bad}");
    }
}
