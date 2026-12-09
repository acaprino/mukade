//! `mukade ask remote`, `mukade models remote`, and top-level `mukade endpoints`:
//! OpenAI-compatible and Anthropic API endpoints against an in-process mock HTTP server on
//! loopback; no real provider is called.
#![cfg(feature = "remote")]

use axum::{
    Json, Router,
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use mukade::ask::{ErrorKind, RemoteAskOpts, ask_remote_async};
use mukade::chat::remote::{Endpoint, Endpoints, Protocol, ProviderError, provider};
use mukade::models::{ModelSource, RemoteModelsOpts, list_remote_models_async};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const KEY: &str = "sk-test-0123456789abcdefghijklmnop";

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::var_os("MUKADE_TEST_SCRATCH_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(format!(
            "mukade-tests-ask-remote-{tag}-{}",
            uuid::Uuid::new_v4()
        ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[derive(Clone)]
struct Scripted {
    status: u16,
    body: Value,
    delay: Duration,
    location: Option<&'static str>,
    raw: Option<(&'static str, &'static str)>,
}

#[derive(Clone)]
struct Recorded {
    path: String,
    query: Option<String>,
    headers: HeaderMap,
    body: Value,
}

#[derive(Clone, Default)]
struct Mock {
    seen: Arc<Mutex<Vec<Recorded>>>,
    script: Arc<Mutex<VecDeque<Scripted>>>,
}

fn chat_answer(text: &str) -> Value {
    json!({
        "id": "chatcmpl-1",
        "object": "chat.completion",
        "created": 0,
        "model": "mock-model-2026",
        "choices": [{
            "index": 0,
            "message": {"role": "assistant", "content": text},
            "finish_reason": "stop"
        }],
        "usage": {
            "prompt_tokens": 1000,
            "completion_tokens": 12,
            "total_tokens": 1012,
            "prompt_tokens_details": {"cached_tokens": 640},
            "completion_tokens_details": {"reasoning_tokens": 4}
        }
    })
}

async fn handle_post(
    State(mock): State<Mock>,
    uri: Uri,
    headers: HeaderMap,
    body: String,
) -> Response {
    let parsed = serde_json::from_str(&body).unwrap_or(Value::Null);
    mock.seen.lock().unwrap().push(Recorded {
        path: uri.path().to_string(),
        query: uri.query().map(str::to_string),
        headers,
        body: parsed,
    });
    respond(&mock, || {
        Json(chat_answer("Hello from mock.")).into_response()
    })
    .await
}

async fn handle_models(State(mock): State<Mock>, uri: Uri, headers: HeaderMap) -> Response {
    mock.seen.lock().unwrap().push(Recorded {
        path: uri.path().to_string(),
        query: uri.query().map(str::to_string),
        headers,
        body: Value::Null,
    });
    respond(&mock, || {
        Json(json!({
            "object": "list",
            "data": [
                {
                    "id": "qwen3-32b",
                    "owned_by": "local",
                    "name": "Qwen 3 32B",
                    "description": "Local model",
                    "max_model_len": 32768
                },
                {
                    "id": "gpt-5-mini",
                    "owned_by": "openai",
                    "context_length": 400000,
                    "top_provider": {"max_completion_tokens": 16384}
                }
            ]
        }))
        .into_response()
    })
    .await
}

async fn respond(mock: &Mock, default: impl FnOnce() -> Response) -> Response {
    let next = mock.script.lock().unwrap().pop_front();
    match next {
        Some(scripted) => {
            if !scripted.delay.is_zero() {
                tokio::time::sleep(scripted.delay).await;
            }
            let status = StatusCode::from_u16(scripted.status).unwrap();
            let mut response = match scripted.raw {
                Some((kind, raw)) => (status, [("content-type", kind)], raw).into_response(),
                None => (status, Json(scripted.body)).into_response(),
            };
            if let Some(location) = scripted.location {
                response
                    .headers_mut()
                    .insert("location", location.parse().unwrap());
            }
            response
        }
        None => default(),
    }
}

impl Mock {
    async fn start() -> (Self, String) {
        let mock = Mock::default();
        let app = Router::new()
            .route("/v1/chat/completions", post(handle_post))
            .route("/v1/responses", post(handle_post))
            .route("/v1/messages", post(handle_post))
            .route("/v1/models", get(handle_models))
            .with_state(mock.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (mock, format!("http://{address}/v1"))
    }

    fn script(&self, status: u16, body: Value) {
        self.script.lock().unwrap().push_back(Scripted {
            status,
            body,
            delay: Duration::ZERO,
            location: None,
            raw: None,
        });
    }

    fn redirect(&self, status: u16, location: &'static str) {
        self.script.lock().unwrap().push_back(Scripted {
            status,
            body: Value::Null,
            delay: Duration::ZERO,
            location: Some(location),
            raw: None,
        });
    }

    fn raw(&self, kind: &'static str, raw: &'static str) {
        self.script.lock().unwrap().push_back(Scripted {
            status: 200,
            body: Value::Null,
            delay: Duration::ZERO,
            location: None,
            raw: Some((kind, raw)),
        });
    }

    fn slow(&self, delay: Duration, text: &str) {
        self.script.lock().unwrap().push_back(Scripted {
            status: 200,
            body: chat_answer(text),
            delay,
            location: None,
            raw: None,
        });
    }

    fn seen(&self) -> Vec<Recorded> {
        self.seen.lock().unwrap().clone()
    }
}

async fn run_cli(data: &Path, args: &[&str], env: &[(&str, &str)], stdin: Option<&[u8]>) -> Output {
    let data = data.to_path_buf();
    let args: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let env: Vec<(String, String)> = env
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect();
    let stdin = stdin.map(<[u8]>::to_vec);
    tokio::task::spawn_blocking(move || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_mukade"));
        command
            .args(&args)
            .env("MUKADE_DATA_DIR", &data)
            .env_remove("MUKADE_TEST_ASK_KEY")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(if stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            });
        for (name, value) in &env {
            command.env(name, value);
        }
        let mut child = command.spawn().unwrap();
        if let Some(input) = stdin {
            child.stdin.take().unwrap().write_all(&input).unwrap();
        }
        child.wait_with_output().unwrap()
    })
    .await
    .unwrap()
}

fn json_out(output: &Output) -> Value {
    let stdout = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(stdout.trim()).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

// ----------------------------------------------------------------------------- library async API

#[tokio::test]
async fn ask_remote_library_calls_openai_chat_and_subtracts_cached_input() {
    let (mock, base) = Mock::start().await;
    let opts = RemoteAskOpts {
        base_url: Some(base),
        model: Some("mock-model".into()),
        system: Some("Be brief.".into()),
        max_tokens: Some(256),
        effort: Some("high".into()),
        output_field: Some("max_completion_tokens".into()),
        ..RemoteAskOpts::default()
    };
    let reply = ask_remote_async("What is 2+2?", None, &opts).await.unwrap();
    assert_eq!(reply.harness, "remote");
    assert_eq!(reply.text, "Hello from mock.");
    assert_eq!(reply.session_id, None);
    assert!(reply.ephemeral);
    assert_eq!(reply.model.as_deref(), Some("mock-model"));
    assert_eq!(reply.provider.as_deref(), Some("openai-chat"));
    assert_eq!(reply.reported_model.as_deref(), Some("mock-model-2026"));
    assert_eq!(reply.endpoint, None);
    assert_eq!(reply.protocol, "openai-chat");
    assert!(!reply.truncated);
    let usage = reply.usage.unwrap();
    assert_eq!(usage.input_tokens, Some(360), "1000 less 640 cached");
    assert_eq!(usage.output_tokens, Some(12));
    assert_eq!(usage.cache_read_tokens, Some(640));
    assert_eq!(usage.reasoning_tokens, Some(4));

    let seen = mock.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].path, "/v1/chat/completions");
    assert_eq!(seen[0].body["model"], "mock-model");
    assert_eq!(seen[0].body["max_completion_tokens"], 256);
    assert_eq!(seen[0].body["reasoning_effort"], "high");
    let messages = seen[0].body["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["role"], "system");
    assert_eq!(messages[0]["content"], "Be brief.");
    assert_eq!(messages[1]["role"], "user");
    assert_eq!(messages[1]["content"], "What is 2+2?");
}

#[tokio::test]
async fn ask_remote_omits_system_message_when_unset_and_keeps_explicit_prompt_unmasked() {
    let (mock, base) = Mock::start().await;
    let prompt = "Check this example token: sk-proj-AbCdEf0123456789AbCdEf0123456789";
    let opts = RemoteAskOpts {
        base_url: Some(base),
        model: Some("local-model".into()),
        ..RemoteAskOpts::default()
    };
    let reply = ask_remote_async(prompt, None, &opts).await.unwrap();
    assert_eq!(reply.text, "Hello from mock.");
    let seen = mock.seen();
    let messages = seen[0].body["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 1, "no empty system turn sent");
    assert_eq!(messages[0]["role"], "user");
    assert_eq!(messages[0]["content"], prompt);
}

#[tokio::test]
async fn ask_remote_supports_saved_profile_and_model_override() {
    let (mock, base) = Mock::start().await;
    let dir = scratch("lib-profile");
    let data = dir.join("data");
    let mut profiles = Endpoints::default();
    profiles.endpoints.insert(
        "local".into(),
        Endpoint {
            protocol: Protocol::OpenaiChat,
            base_url: base,
            model: "default-model".into(),
            key_env: None,
            context_window: 32_768,
            max_output: 512,
            output_field: None,
        }
        .checked()
        .unwrap(),
    );
    profiles.save(&data).unwrap();

    let opts = RemoteAskOpts {
        endpoint: Some("local".into()),
        model: Some("override-model".into()),
        ..RemoteAskOpts::default()
    };
    let reply = ask_remote_async("hi", Some(&data), &opts).await.unwrap();
    assert_eq!(reply.endpoint.as_deref(), Some("local"));
    assert_eq!(reply.provider.as_deref(), Some("local"));
    assert_eq!(reply.model.as_deref(), Some("override-model"));
    let seen = mock.seen();
    assert_eq!(seen[0].body["model"], "override-model");
    assert_eq!(
        seen[0].body["max_tokens"], 512,
        "inherits profile max_output"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn list_remote_models_parses_openai_and_anthropic_listings_and_filters_key() {
    let (mock, base) = Mock::start().await;
    let list = list_remote_models_async(
        None,
        &RemoteModelsOpts {
            base_url: Some(format!("{base}?api-version=2026-01")),
            ..RemoteModelsOpts::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(list.harness, "remote");
    assert_eq!(list.source, ModelSource::Endpoint);
    assert_eq!(list.protocol, "openai-chat");
    assert_eq!(list.models.len(), 2);
    assert_eq!(list.models[0].spec, "qwen3-32b");
    assert_eq!(list.models[0].provider.as_deref(), Some("local"));
    assert_eq!(list.models[0].name.as_deref(), Some("Qwen 3 32B"));
    assert_eq!(list.models[0].context_window, Some(32768));
    assert_eq!(list.models[1].spec, "gpt-5-mini");
    assert_eq!(list.models[1].context_window, Some(400000));
    assert_eq!(list.models[1].max_output_tokens, Some(16384));

    let seen = mock.seen();
    assert_eq!(seen[0].path, "/v1/models");
    assert_eq!(seen[0].query.as_deref(), Some("api-version=2026-01"));
    assert!(seen[0].headers.get("authorization").is_none());

    // Anthropic headers + pagination (limit=1000 & after_id) + sanitization of unsafe IDs/metadata
    // + configured key stripped if ever echoed.
    mock.script(
        200,
        json!({
            "data": [
                {
                    "type": "model",
                    "id": "claude-sonnet-5-5",
                    "display_name": "Claude\x1b[31m\u{202E} Sonnet\n5.5",
                    "description": "Fast\tmodel\u{200B}"
                },
                {
                    "type": "model",
                    "id": format!("leaked-{KEY}")
                },
                {
                    "type": "model",
                    "id": "bad\nforged-line"
                },
                {
                    "type": "model",
                    "id": "bad\x1b[31mansi"
                },
                {
                    "type": "model",
                    "id": "-flag-like"
                },
                {
                    "type": "model",
                    "id": "has space"
                },
                {
                    "type": "model",
                    "id": "x".repeat(257)
                }
            ],
            "has_more": true,
            "last_id": "cursor-page-1"
        }),
    );
    mock.script(
        200,
        json!({
            "data": [
                {
                    "type": "model",
                    "id": "claude-haiku-5-5",
                    "display_name": "Claude Haiku 5.5"
                }
            ],
            "has_more": false,
            "last_id": "claude-haiku-5-5"
        }),
    );
    let page = provider::list_models(
        Protocol::Anthropic,
        // Deliberately omit trailing slash to verify `models_url` handles direct callers safely.
        &base,
        Some(KEY),
        Duration::from_secs(5),
    )
    .await
    .unwrap();
    assert!(!page.truncated);
    assert_eq!(page.models.len(), 2);
    assert_eq!(page.models[0].id, "claude-sonnet-5-5");
    // ANSI ESC (\x1b) and bidi override (\u{202E}) stripped; newline/tab turned into spaces.
    assert!(!page.models[0].name.as_deref().unwrap().contains('\x1b'));
    assert!(!page.models[0].name.as_deref().unwrap().contains('\u{202E}'));
    assert!(!page.models[0].name.as_deref().unwrap().contains('\n'));
    assert_eq!(page.models[0].description.as_deref(), Some("Fast model"));
    assert_eq!(page.models[1].id, "claude-haiku-5-5");
    let seen = mock.seen();
    assert_eq!(seen[1].headers["x-api-key"], KEY);
    assert_eq!(seen[1].headers["anthropic-version"], "2023-06-01");
    assert_eq!(seen[1].query.as_deref(), Some("limit=1000"));
    assert_eq!(
        seen[2].query.as_deref(),
        Some("limit=1000&after_id=cursor-page-1")
    );

    // Repeated cursor from a misbehaving server stops pagination and marks `truncated = true`.
    mock.script(
        200,
        json!({
            "data": [{"id": "claude-1"}],
            "has_more": true,
            "last_id": "same-cursor"
        }),
    );
    mock.script(
        200,
        json!({
            "data": [{"id": "claude-2"}],
            "has_more": true,
            "last_id": "same-cursor"
        }),
    );
    let capped = provider::list_models(
        Protocol::Anthropic,
        &format!("{base}/"),
        Some(KEY),
        Duration::from_secs(5),
    )
    .await
    .unwrap();
    assert!(capped.truncated);
    assert_eq!(capped.models.len(), 2);
}

#[tokio::test]
async fn list_remote_models_rejects_oversized_response_body() {
    let app = Router::new().route(
        "/v1/models",
        get(|| async {
            // Stream >16 MiB in chunks (no Content-Length header) to exercise bounded reading.
            let chunk = vec![b' '; 1024 * 1024];
            let chunks = (0..17).map(move |_| Ok::<Vec<u8>, std::io::Error>(chunk.clone()));
            Response::builder()
                .status(StatusCode::OK)
                .header("content-type", "application/json")
                .body(Body::from_stream(futures_util::stream::iter(chunks)))
                .unwrap()
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let error = provider::list_models(
        Protocol::OpenaiChat,
        &format!("http://{address}/v1/"),
        None,
        Duration::from_secs(5),
    )
    .await
    .unwrap_err();
    assert_eq!(error, ProviderError::BadResponse("response too large"));
}

// ----------------------------------------------------------------------------- CLI end-to-end

#[tokio::test]
async fn cli_ask_remote_supports_ad_hoc_protocols_profiles_stdin_and_json_contract() {
    let (mock, base) = Mock::start().await;
    let dir = scratch("cli-happy");
    let data = dir.join("data");

    // 1. Top-level `mukade endpoints` help + add + list (interoperable with `mukade chat endpoints`).
    let help = run_cli(&data, &["endpoints", "--help"], &[], None).await;
    assert_eq!(help.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&help.stdout).starts_with("mukade endpoints"),
        "{}",
        String::from_utf8_lossy(&help.stdout)
    );
    let chat_help = run_cli(&data, &["chat", "endpoints", "--help"], &[], None).await;
    assert_eq!(chat_help.status.code(), Some(0));

    let added = run_cli(
        &data,
        &[
            "endpoints",
            "add",
            "local-oai",
            "--protocol",
            "openai-chat",
            "--base-url",
            &base,
            "--model",
            "mock-model",
            "--key-env",
            "MUKADE_TEST_ASK_KEY",
            "--context-window",
            "32768",
            "--max-output",
            "1024",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(added.status.code(), Some(0), "{added:?}");
    let listed = run_cli(&data, &["chat", "endpoints"], &[], None).await;
    assert_eq!(listed.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&listed.stdout).contains("\"name\":\"local-oai\""),
        "{}",
        String::from_utf8_lossy(&listed.stdout)
    );

    // 2. Ask via saved profile (`--endpoint`), piped prompt on stdin, `--json`, `--ephemeral`, `--no-tools`.
    let out = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--endpoint",
            "local-oai",
            "--ephemeral",
            "--no-tools",
            "--json",
            "-",
        ],
        &[("MUKADE_TEST_ASK_KEY", KEY)],
        Some(b"Ping from stdin"),
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.starts_with("{\"schema\":\"mukade.ask/1\",\"ok\":true,"),
        "{stdout}"
    );
    let reply = json_out(&out);
    assert_eq!(reply["harness"], "remote");
    assert_eq!(reply["harness_version"], Value::Null);
    assert_eq!(reply["text"], "Hello from mock.");
    assert_eq!(reply["session_id"], Value::Null);
    assert_eq!(reply["ephemeral"], true);
    assert_eq!(reply["model"], "mock-model");
    assert_eq!(reply["provider"], "local-oai");
    assert_eq!(reply["endpoint"], "local-oai");
    assert_eq!(reply["protocol"], "openai-chat");
    assert_eq!(reply["reported_model"], "mock-model-2026");
    assert_eq!(reply["usage"]["input_tokens"], 360);
    assert_eq!(reply["usage"]["output_tokens"], 12);
    assert_eq!(reply["usage"]["cache_read_tokens"], 640);
    assert_eq!(reply["usage"]["reasoning_tokens"], 4);
    assert_eq!(reply["leftover"], Value::Null);
    assert_eq!(reply["truncated"], false);
    assert!(reply["duration_ms"].is_u64());

    // 3. Ad-hoc OpenAI Responses + Anthropic Messages, plain text output.
    mock.script(
        200,
        json!({
            "id": "resp-1",
            "object": "response",
            "status": "completed",
            "model": "gpt-6-sol",
            "output": [{
                "type": "message",
                "id": "m1",
                "role": "assistant",
                "status": "completed",
                "content": [{"type": "output_text", "text": "Responses reply", "annotations": []}]
            }],
            "usage": {"input_tokens": 10, "output_tokens": 3, "total_tokens": 13}
        }),
    );
    let resp = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--protocol",
            "openai-responses",
            "--model",
            "gpt-6-sol",
            "--key-env",
            "MUKADE_TEST_ASK_KEY",
            "Hello responses",
        ],
        &[("MUKADE_TEST_ASK_KEY", KEY)],
        None,
    )
    .await;
    assert_eq!(resp.status.code(), Some(0), "{resp:?}");
    assert_eq!(String::from_utf8_lossy(&resp.stdout), "Responses reply\n");

    mock.script(
        200,
        json!({
            "id": "msg-1",
            "type": "message",
            "role": "assistant",
            "model": "claude-sonnet-5-5",
            "content": [{"type": "text", "text": "<think>internal</think>Anthropic reply"}],
            "stop_reason": "end_turn",
            "stop_sequence": null,
            "usage": {
                "input_tokens": 20,
                "cache_creation_input_tokens": 100,
                "cache_read_input_tokens": 50,
                "output_tokens": 8
            }
        }),
    );
    let ant = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--protocol",
            "anthropic",
            "--model",
            "claude-sonnet-5-5",
            "--key-env",
            "MUKADE_TEST_ASK_KEY",
            "--json",
            "Hello anthropic",
        ],
        &[("MUKADE_TEST_ASK_KEY", KEY)],
        None,
    )
    .await;
    assert_eq!(ant.status.code(), Some(0), "{ant:?}");
    let ant_json = json_out(&ant);
    assert_eq!(ant_json["text"], "Anthropic reply");
    assert_eq!(ant_json["protocol"], "anthropic");
    assert_eq!(ant_json["usage"]["input_tokens"], 20);
    assert_eq!(ant_json["usage"]["cache_write_tokens"], 100);
    assert_eq!(ant_json["usage"]["cache_read_tokens"], 50);
    assert_eq!(ant_json["usage"]["output_tokens"], 8);

    // 4. `mukade models remote` via profile and ad-hoc.
    let models_txt = run_cli(
        &data,
        &["models", "remote", "--endpoint", "local-oai"],
        &[("MUKADE_TEST_ASK_KEY", KEY)],
        None,
    )
    .await;
    assert_eq!(models_txt.status.code(), Some(0), "{models_txt:?}");
    assert_eq!(
        String::from_utf8_lossy(&models_txt.stdout),
        "qwen3-32b\ngpt-5-mini\n"
    );

    let models_json = run_cli(
        &data,
        &["models", "remote", "--endpoint", "local-oai", "--json"],
        &[("MUKADE_TEST_ASK_KEY", KEY)],
        None,
    )
    .await;
    assert_eq!(models_json.status.code(), Some(0), "{models_json:?}");
    let listing = json_out(&models_json);
    assert_eq!(listing["schema"], "mukade.models/1");
    assert_eq!(listing["harnesses"][0]["harness"], "remote");
    assert_eq!(listing["harnesses"][0]["ok"], true);
    assert_eq!(listing["harnesses"][0]["source"], "endpoint");
    assert_eq!(listing["harnesses"][0]["endpoint"], "local-oai");
    assert_eq!(
        listing["harnesses"][0]["models"].as_array().unwrap().len(),
        2
    );

    // 5. Remove profile through top-level `mukade endpoints remove`.
    let removed = run_cli(&data, &["endpoints", "remove", "local-oai"], &[], None).await;
    assert_eq!(removed.status.code(), Some(0), "{removed:?}");

    let seen = mock.seen();
    assert_eq!(seen[0].headers["authorization"], format!("Bearer {KEY}"));
    assert_eq!(seen[1].path, "/v1/responses");
    assert_eq!(seen[2].path, "/v1/messages");
    assert_eq!(seen[2].headers["x-api-key"], KEY);
    assert_eq!(seen[3].path, "/v1/models");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn cli_ask_remote_refusals_security_and_failures_match_exit_codes() {
    let (mock, base) = Mock::start().await;
    let dir = scratch("cli-errors");
    let data = dir.join("data");

    // Exit 1: secret flags and mistyped secrets in timeout / extra positional args never echo key.
    let api_key_eq = format!("--api-key={KEY}");
    let api_token_eq = format!("--api-token={KEY}");
    for args in [
        &["ask", "remote", "--key", KEY, "hi"][..],
        &["ask", "remote", &api_key_eq, "hi"],
        &["ask", "remote", "--token", KEY, "hi"],
        &["models", "remote", &api_token_eq],
        &["ask", "remote", "--max-tokens", "0", "hi"],
        &["ask", "remote", "--timeout", KEY, "hi"],
        &["ask", "remote", "hi", KEY],
        &["models", "remote", KEY],
        &["models", "--base-url", &base],
    ] {
        let out = run_cli(&data, args, &[], None).await;
        assert_eq!(out.status.code(), Some(1), "{args:?}: {out:?}");
        let all = format!("{out:?}");
        assert!(!all.contains(KEY), "key leaked for {args:?}: {all}");
    }

    // Exit 2 (JSON + stderr): invalid/unsupported combinations and credential hygiene.
    let refused_cases: &[(&[&str], &str)] = &[
        (&["ask", "remote", "--json", "hi"], "invalid"),
        (
            &[
                "ask",
                "remote",
                "--endpoint",
                "a",
                "--base-url",
                &base,
                "--json",
                "hi",
            ],
            "invalid",
        ),
        (
            &["ask", "remote", "--base-url", &base, "--json", "hi"],
            "invalid",
        ),
        (
            &[
                "ask",
                "remote",
                "--endpoint",
                "a",
                "--protocol",
                "openai-chat",
                "--json",
                "hi",
            ],
            "invalid",
        ),
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--key-env",
                KEY,
                "--json",
                "hi",
            ],
            "invalid",
        ),
        (
            &[
                "ask",
                "remote",
                "--base-url",
                "https://gw.example.com/v1?api_key=sk-proj-AbCdEf0123456789AbCdEf0123456789",
                "--model",
                "m",
                "--json",
                "hi",
            ],
            "invalid",
        ),
        (
            &[
                "ask",
                "remote",
                "--base-url",
                "http://10.0.0.5:8000/v1",
                "--model",
                "m",
                "--key-env",
                "MUKADE_TEST_ASK_KEY",
                "--json",
                "hi",
            ],
            "invalid",
        ),
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--key-env",
                "MUKADE_TEST_ASK_KEY",
                "--json",
                "hi",
            ],
            "invalid",
        ),
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--effort",
                "turbo",
                "--json",
                "hi",
            ],
            "invalid",
        ),
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--effort",
                KEY,
                "--json",
                "hi",
            ],
            "invalid",
        ),
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--output-field",
                "max_completion_tokens",
                "--json",
                "hi",
            ],
            "invalid",
        ),
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--session",
                "s1",
                "--json",
                "hi",
            ],
            "unsupported",
        ),
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--provider",
                "openai",
                "--json",
                "hi",
            ],
            "unsupported",
        ),
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--cwd",
                ".",
                "--json",
                "hi",
            ],
            "unsupported",
        ),
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--root",
                "/tmp",
                "--json",
                "hi",
            ],
            "unsupported",
        ),
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--json",
                "hi",
                "--",
                "--extra",
            ],
            "unsupported",
        ),
        (
            &["ask", "pi", "--base-url", &base, "--json", "hi"],
            "unsupported",
        ),
        (
            &[
                "models",
                "remote",
                "--base-url",
                &base,
                "--offline",
                "--json",
            ],
            "unsupported",
        ),
        (
            &["models", "pi", "--base-url", &base, "--json"],
            "unsupported",
        ),
    ];
    for (args, expected_kind) in refused_cases {
        let out = run_cli(&data, args, &[], None).await;
        assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
        let body = json_out(&out);
        let kind = if args[0] == "models" {
            body["harnesses"][0]["error"]["kind"].as_str().unwrap()
        } else {
            body["error"]["kind"].as_str().unwrap()
        };
        assert_eq!(kind, *expected_kind, "{args:?}: {body}");
        let all = format!("{out:?}");
        assert!(!all.contains(KEY), "key leaked for {args:?}: {all}");
        assert!(
            !all.contains("AbCdEf0123456789"),
            "url credential leaked for {args:?}: {all}"
        );
    }

    // Exit 4: HTTP 401 never leaks provider error body.
    mock.script(401, json!({"error": {"message": "SECRET-PROVIDER-BODY"}}));
    let http_err = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "m",
            "--json",
            "hi",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(http_err.status.code(), Some(4));
    let body = json_out(&http_err);
    assert_eq!(body["ok"], false);
    assert_eq!(body["error"]["kind"], "failed");
    assert!(
        !format!("{http_err:?}").contains("SECRET-PROVIDER-BODY"),
        "provider body must never leak"
    );

    // Exit 4: HTTP 302 redirect is never followed.
    mock.redirect(302, "http://127.0.0.1:1/steal");
    let redir = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "m",
            "--json",
            "hi",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(redir.status.code(), Some(4));
    assert_eq!(json_out(&redir)["error"]["kind"], "failed");

    // Exit 4: malformed JSON -> kind "answer".
    mock.raw("application/json", "{\"choices\": [");
    let bad = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "m",
            "--json",
            "hi",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(bad.status.code(), Some(4));
    assert_eq!(json_out(&bad)["error"]["kind"], "answer");

    // Exit 4: response echoing the configured API key is withheld and never printed.
    mock.script(200, chat_answer(&format!("Here is your key: {KEY}")));
    let leaked = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "m",
            "--key-env",
            "MUKADE_TEST_ASK_KEY",
            "--json",
            "hi",
        ],
        &[("MUKADE_TEST_ASK_KEY", KEY)],
        None,
    )
    .await;
    assert_eq!(leaked.status.code(), Some(4));
    assert_eq!(json_out(&leaked)["error"]["kind"], "answer");
    assert!(
        !format!("{leaked:?}").contains(KEY),
        "echoed API key must never reach stdout or stderr"
    );

    // Exit 4: timeout -> kind "timeout".
    mock.slow(Duration::from_secs(5), "too late");
    let timed = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "m",
            "--timeout",
            "1",
            "--json",
            "hi",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(timed.status.code(), Some(4));
    assert_eq!(json_out(&timed)["error"]["kind"], "timeout");

    // Exit 4: `mukade models remote` HTTP 500 hides body.
    mock.script(500, json!({"error": "MODELS-SECRET-BODY"}));
    let models_err = run_cli(
        &data,
        &["models", "remote", "--base-url", &base, "--json"],
        &[],
        None,
    )
    .await;
    assert_eq!(models_err.status.code(), Some(4));
    assert_eq!(
        json_out(&models_err)["harnesses"][0]["error"]["kind"],
        "failed"
    );
    assert!(!format!("{models_err:?}").contains("MODELS-SECRET-BODY"));

    // Library validation checks.
    assert_eq!(
        ask_remote_async("   ", None, &RemoteAskOpts::default())
            .await
            .unwrap_err()
            .kind,
        ErrorKind::Invalid
    );
    assert_eq!(
        list_remote_models_async(
            None,
            &RemoteModelsOpts {
                offline: true,
                ..RemoteModelsOpts::default()
            }
        )
        .await
        .unwrap_err()
        .kind,
        ErrorKind::Unsupported
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn cli_ask_remote_handles_timeout_zero_truncation_output_limit_effort_and_git_dir() {
    let (mock, base) = Mock::start().await;
    let dir = scratch("cli-edges");
    let data = dir.join("data");

    // 1. `--timeout 0` (Duration::MAX) succeeds without panicking reqwest/tokio.
    let no_deadline = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "m",
            "--timeout",
            "0",
            "hi",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(no_deadline.status.code(), Some(0), "{no_deadline:?}");
    assert_eq!(
        String::from_utf8_lossy(&no_deadline.stdout),
        "Hello from mock.\n"
    );

    // 2. Truncated answer (`finish_reason: "length"`): plain text warns on stderr; JSON sets `truncated: true`.
    let cut_reply = json!({
        "id": "chatcmpl-cut",
        "object": "chat.completion",
        "created": 0,
        "model": "m",
        "choices": [{
            "index": 0,
            "message": {"role": "assistant", "content": "Partial answer"},
            "finish_reason": "length"
        }],
        "usage": {"prompt_tokens": 10, "completion_tokens": 64, "total_tokens": 74}
    });
    mock.script(200, cut_reply.clone());
    let plain_cut = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "m",
            "--max-tokens",
            "64",
            "hi",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(plain_cut.status.code(), Some(0), "{plain_cut:?}");
    assert_eq!(
        String::from_utf8_lossy(&plain_cut.stdout),
        "Partial answer\n"
    );
    assert!(
        String::from_utf8_lossy(&plain_cut.stderr).contains("stopped at its output limit"),
        "{}",
        String::from_utf8_lossy(&plain_cut.stderr)
    );

    mock.script(200, cut_reply);
    let json_cut = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "m",
            "--max-tokens",
            "64",
            "--json",
            "hi",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(json_cut.status.code(), Some(0), "{json_cut:?}");
    assert_eq!(json_out(&json_cut)["truncated"], true);

    // 3. Output limit spent before writing text -> exit 4, `kind: "answer"`, mentions `--max-tokens`.
    mock.script(
        200,
        json!({
            "id": "chatcmpl-empty-cut",
            "object": "chat.completion",
            "created": 0,
            "model": "m",
            "choices": [{
                "index": 0,
                "message": {"role": "assistant", "content": ""},
                "finish_reason": "length"
            }],
            "usage": {"prompt_tokens": 10, "completion_tokens": 64, "total_tokens": 74}
        }),
    );
    let empty_cut = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "m",
            "--max-tokens",
            "64",
            "--json",
            "hi",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(empty_cut.status.code(), Some(4), "{empty_cut:?}");
    let empty_json = json_out(&empty_cut);
    assert_eq!(empty_json["error"]["kind"], "answer");
    assert!(
        empty_json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--max-tokens"),
        "{empty_json}"
    );

    // 4. `--effort high` works across `openai-responses` and `anthropic`.
    mock.script(
        200,
        json!({
            "id": "resp-effort",
            "object": "response",
            "status": "completed",
            "model": "gpt-6-sol",
            "output": [{
                "type": "message",
                "id": "m1",
                "role": "assistant",
                "status": "completed",
                "content": [{"type": "output_text", "text": "ok-resp", "annotations": []}]
            }],
            "usage": {"input_tokens": 5, "output_tokens": 2, "total_tokens": 7}
        }),
    );
    let resp_effort = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--protocol",
            "openai-responses",
            "--model",
            "gpt-6-sol",
            "--effort",
            "high",
            "hi",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(resp_effort.status.code(), Some(0), "{resp_effort:?}");

    mock.script(
        200,
        json!({
            "id": "msg-effort",
            "type": "message",
            "role": "assistant",
            "model": "claude-sonnet-5-5",
            "content": [{"type": "text", "text": "ok-ant"}],
            "stop_reason": "end_turn",
            "stop_sequence": null,
            "usage": {"input_tokens": 5, "output_tokens": 2}
        }),
    );
    let ant_effort = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--protocol",
            "anthropic",
            "--model",
            "claude-sonnet-5-5",
            "--key-env",
            "MUKADE_TEST_ASK_KEY",
            "--effort",
            "high",
            "hi",
        ],
        &[("MUKADE_TEST_ASK_KEY", KEY)],
        None,
    )
    .await;
    assert_eq!(ant_effort.status.code(), Some(0), "{ant_effort:?}");

    // 5. Inside a `.git` repo, ad-hoc `--base-url` works while `--endpoint` refuses unsafe data dir.
    let git_repo = dir.join("repo");
    std::fs::create_dir_all(git_repo.join(".git")).unwrap();
    let git_data = git_repo.join("mukade-data");
    let adhoc_in_git = run_cli(
        &git_data,
        &["ask", "remote", "--base-url", &base, "--model", "m", "hi"],
        &[],
        None,
    )
    .await;
    assert_eq!(adhoc_in_git.status.code(), Some(0), "{adhoc_in_git:?}");
    let profile_in_git = run_cli(
        &git_data,
        &["ask", "remote", "--endpoint", "local", "--json", "hi"],
        &[],
        None,
    )
    .await;
    assert_eq!(profile_in_git.status.code(), Some(2), "{profile_in_git:?}");
    assert_eq!(json_out(&profile_in_git)["error"]["kind"], "invalid");

    let seen = mock.seen();
    assert_eq!(seen[4].body["reasoning"]["effort"], "high");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[tokio::test]
async fn sigterm_interrupts_in_flight_ask_remote() {
    let (mock, base) = Mock::start().await;
    mock.slow(Duration::from_secs(30), "never");
    let dir = scratch("cli-sigterm");
    let data = dir.join("data");
    let child = Command::new(env!("CARGO_BIN_EXE_mukade"))
        .args([
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "m",
            "--json",
            "hi",
        ])
        .env("MUKADE_DATA_DIR", &data)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Wait until the mock actually received the HTTP request so the signal hits during flight.
    for _ in 0..100 {
        if !mock.seen().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(!mock.seen().is_empty(), "request never reached mock");
    let pid = libc::pid_t::try_from(child.id()).unwrap();
    assert_eq!(unsafe { libc::kill(pid, libc::SIGTERM) }, 0);
    let output = tokio::task::spawn_blocking(move || child.wait_with_output().unwrap())
        .await
        .unwrap();
    assert_eq!(output.status.code(), Some(4), "{output:?}");
    assert_eq!(json_out(&output)["error"]["kind"], "interrupted");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[tokio::test]
async fn ignored_sighup_does_not_interrupt_ask_remote() {
    use std::os::unix::process::CommandExt;
    let (mock, base) = Mock::start().await;
    mock.slow(Duration::from_millis(300), "survived nohup");
    let dir = scratch("cli-nohup");
    let data = dir.join("data");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mukade"));
    cmd.args(["ask", "remote", "--base-url", &base, "--model", "m", "hi"])
        .env("MUKADE_DATA_DIR", &data)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // SAFETY: `libc::signal(SIGHUP, SIG_IGN)` is async-signal-safe before exec, emulating `nohup`.
    unsafe {
        cmd.pre_exec(|| {
            libc::signal(libc::SIGHUP, libc::SIG_IGN);
            Ok(())
        });
    }
    let child = cmd.spawn().unwrap();
    for _ in 0..100 {
        if !mock.seen().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(!mock.seen().is_empty(), "request never reached mock");
    let pid = libc::pid_t::try_from(child.id()).unwrap();
    assert_eq!(unsafe { libc::kill(pid, libc::SIGHUP) }, 0);
    let output = tokio::task::spawn_blocking(move || child.wait_with_output().unwrap())
        .await
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "survived nohup\n");
    let _ = std::fs::remove_dir_all(&dir);
}
