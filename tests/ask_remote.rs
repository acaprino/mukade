//! `mukade ask remote`, `mukade models remote`, and top-level `mukade endpoints`:
//! remote API endpoints against an in-process mock HTTP server on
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

async fn handle_catalog(state: State<Mock>, uri: Uri, headers: HeaderMap) -> Response {
    let mut response = handle_models(state, uri, headers).await;
    response
        .headers_mut()
        .insert("etag", r#""v1""#.parse().unwrap());
    response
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
            .route("/api.json", get(handle_catalog))
            .route("/v1/api/tags", get(handle_models))
            .route("/catalog/models", get(handle_models))
            .route("/v1/{*path}", post(handle_post))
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
            .env_remove("MUKADE_VAULT_PASSPHRASE")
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

fn remote_context() -> mukade::chat::remote::Context {
    use mukade::chat::remote::{Context, Turn, TurnRole};
    Context {
        system: "Keep it short".into(),
        turns: vec![Turn {
            role: TurnRole::User,
            text: "Hello".into(),
        }],
        events: 1,
        first_event: None,
        last_event: None,
        estimated_tokens: 0,
    }
}

fn native_answer(path: &str) -> Value {
    match path {
        "chat/completions" => chat_answer("ok"),
        "responses" => {
            json!({"id":"r1","object":"response","status":"completed","model":"test-model",
            "output":[{"type":"message","id":"m1","role":"assistant","status":"completed",
                "content":[{"type":"output_text","text":"ok","annotations":[]}]}]})
        }
        "messages" | "publishers/anthropic/models/claude-sonnet-5-5@default:rawPredict" => {
            json!({"id":"m1","type":"message","role":"assistant","model":"test-model",
                "content":[{"type":"text","text":"ok"}],"stop_reason":"end_turn","usage":{"input_tokens":10,"output_tokens":1}})
        }
        "interactions" => json!({"id":"i1","status":"completed",
            "steps":[{"type":"model_output","content":[{"type":"text","text":"ok"}]}]}),
        "api/chat" => json!({"message":{"role":"assistant","content":"ok"},"done":true}),
        "chat" => json!({"chat_history":[{"role":"CHATBOT","message":"ok"}]}),
        _ if path.ends_with(":generateContent") => json!({"candidates":[{"content":{"role":"model",
            "parts":[{"text":"ok"}]},"finishReason":"STOP"}]}),
        _ if path.ends_with("/converse") => json!({"output":{"message":{"role":"assistant",
            "content":[{"text":"ok"}]}},"stopReason":"end_turn"}),
        _ => panic!("missing response for {path}"),
    }
}

// Inspect the SDK's requests and decode each API's reply on loopback.
#[tokio::test]
async fn each_adapter_uses_the_selected_host_auth_and_output_limit() {
    use Protocol::*;
    let (mock, base) = Mock::start().await;
    let base = format!("{base}/");
    let defaults = Protocol::ALL.into_iter().map(|protocol| {
        let id = match protocol {
            Vertex | Gemini | GeminiIx => "gemini-4-hydrogen",
            BedrockApi => "amazon.nova-lite-v1:0",
            _ => "test-model",
        };
        (protocol, id)
    });
    for (protocol, id) in defaults.chain([
        (Vertex, "claude-sonnet-5-5@default"),
        (OpenCodeGo, "minimax-m3.1-flash"),
    ]) {
        let local = matches!(protocol, Ollama | Omlx);
        let target = provider::Model::for_target(
            protocol,
            &base,
            id,
            (!local).then(|| KEY.to_owned()),
            None,
            Duration::from_secs(3),
        );
        if matches!(protocol, Zai | Baidu) {
            assert!(target.is_err(), "{protocol:?} cannot use a custom URL");
            continue;
        }
        let (path, limit) = match protocol {
            OpenaiResponses => ("responses", "/max_output_tokens"),
            Anthropic | MiniMax => ("messages", "/max_tokens"),
            OpenCodeGo if id.starts_with("minimax-") => ("messages", "/max_tokens"),
            Gemini => (
                "models/gemini-4-hydrogen:generateContent",
                "/generationConfig/maxOutputTokens",
            ),
            GeminiIx => ("interactions", "/generation_config/max_output_tokens"),
            Vertex if id.starts_with("claude") => (
                "publishers/anthropic/models/claude-sonnet-5-5@default:rawPredict",
                "/max_tokens",
            ),
            Vertex => (
                "publishers/google/models/gemini-4-hydrogen:generateContent",
                "/generationConfig/maxOutputTokens",
            ),
            BedrockApi => (
                "model/amazon.nova-lite-v1%3A0/converse",
                "/inferenceConfig/maxTokens",
            ),
            Ollama | OllamaCloud => ("api/chat", "/options/num_predict"),
            Cohere => ("chat", "/max_tokens"),
            _ => ("chat/completions", "/max_tokens"),
        };
        mock.script(200, native_answer(path));
        let reply = target
            .unwrap()
            .ask(&remote_context(), 512)
            .await
            .unwrap_or_else(|e| panic!("{protocol:?}: {e}"));
        assert_eq!(reply.text, "ok", "{protocol:?}");
        let req = mock.seen.lock().unwrap().pop().unwrap();
        assert_eq!(req.path, format!("/v1/{path}"), "{protocol:?}");
        assert_eq!(req.body.pointer(limit), Some(&json!(512)), "{protocol:?}");
        if protocol == OpenCodeGo {
            let session = req.headers["x-opencode-session"].to_str().unwrap();
            uuid::Uuid::parse_str(session.strip_prefix("ses_").unwrap()).unwrap();
        } else {
            assert!(!req.headers.contains_key("x-opencode-session"));
        }
        match protocol {
            Gemini | GeminiIx => assert_eq!(req.headers["x-goog-api-key"], KEY),
            _ if path == "messages" => assert_eq!(req.headers["x-api-key"], KEY),
            Ollama | Omlx => assert!(!req.headers.contains_key("authorization")),
            _ => assert_eq!(
                req.headers["authorization"],
                format!("Bearer {KEY}"),
                "{protocol:?}"
            ),
        }
    }
}

#[tokio::test]
async fn native_gemini_profiles_use_schema_and_stateless_interactions() {
    let dir = scratch("gemini-profile");
    let (mock, base) = Mock::start().await;
    let protocols = run_cli(&dir, &["endpoints", "protocols"], &[], None).await;
    assert_eq!(
        json_out(&protocols)["protocols"],
        json!(Protocol::ALL.as_slice())
    );
    let schema =
        json!({"type":"object","properties":{"answer":{"type":"string"}},"required":["answer"]});
    let answer = r#"{"answer":"ok"}"#;
    for protocol in ["gemini", "gemini-ix"] {
        let saved = run_cli(
            &dir,
            &[
                "endpoints",
                "add",
                protocol,
                "--protocol",
                protocol,
                "--base-url",
                &base,
                "--model",
                "gemini-4-hydrogen",
                "--key-env",
                "MUKADE_TEST_ASK_KEY",
                "--context-window",
                "1048576",
                "--max-output",
                "1024",
            ],
            &[],
            None,
        )
        .await;
        assert!(saved.status.success(), "{saved:?}");
        assert_eq!(json_out(&saved)["protocol"], protocol);
        let ix = protocol == "gemini-ix";
        mock.script(200, if ix {
            json!({"id":"ix-1","object":"interaction","status":"completed","model":"gemini-4-hydrogen",
                "steps":[{"type":"model_output","content":[{"type":"text","text":answer}]}]})
        } else {
            json!({"candidates":[{"content":{"role":"model","parts":[{"text":answer}]},"finishReason":"STOP"}]})
        });
        let result = run_cli(
            &dir,
            &[
                "ask",
                "remote",
                "--endpoint",
                protocol,
                "--schema",
                &schema.to_string(),
                "--effort",
                "high",
                "--json",
                "hello",
            ],
            &[("MUKADE_TEST_ASK_KEY", KEY)],
            None,
        )
        .await;
        assert!(result.status.success(), "{result:?}");
        assert_eq!(json_out(&result)["text"], answer);
        let req = mock.seen.lock().unwrap().pop().unwrap();
        if ix {
            assert_eq!(req.body["store"], false);
            assert_eq!(req.body["generation_config"]["max_output_tokens"], 1024);
            assert_eq!(req.body["response_format"]["schema"], schema);
        } else {
            assert_eq!(req.body["generationConfig"]["maxOutputTokens"], 1024);
            assert_eq!(req.body["generationConfig"]["responseJsonSchema"], schema);
            assert_eq!(
                req.body["generationConfig"]["thinkingConfig"]["thinkingLevel"],
                "HIGH"
            );
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn gemini_interactions_replays_signed_tools_without_storing_a_session() {
    use mukade::chat::remote::{ToolDef, ToolResult, TurnOutcome};
    let (mock, base) = Mock::start().await;
    let model = provider::Model::for_target(
        Protocol::GeminiIx,
        &format!("{base}/"),
        "gemini-4-hydrogen",
        Some(KEY.into()),
        None,
        Duration::from_secs(3),
    )
    .unwrap();
    let tool = |name: &str| ToolDef {
        name: name.into(),
        description: None,
        schema: json!({"type":"object","properties":{}}),
    };
    assert!(
        model
            .start_conversation(
                &remote_context(),
                &[tool("code_execution")],
                None,
                None,
                None
            )
            .is_err()
    );
    let mut conversation = model
        .start_conversation(&remote_context(), &[tool("status")], Some(512), None, None)
        .unwrap();
    mock.script(
        200,
        json!({"id":"ix-1","status":"requires_action","steps":[
            {"type":"thought","signature":"opaque-signature"},
            {"type":"function_call","id":"c1","name":"status","arguments":{}}
        ]}),
    );
    let TurnOutcome::ToolCalls { calls, .. } = model.step(&mut conversation).await.unwrap() else {
        panic!("expected tool call")
    };
    assert_eq!(calls[0].name, "status");
    conversation.push_tool_results(vec![ToolResult {
        call_id: calls[0].call_id.clone(),
        name: calls[0].name.clone(),
        content: "ok".into(),
    }]);
    mock.script(200,json!({"id":"ix-2","status":"completed","steps":[{"type":"model_output","content":[{"type":"text","text":"ready"}]}]}));
    let TurnOutcome::Final(reply) = model.step(&mut conversation).await.unwrap() else {
        panic!("expected answer")
    };
    assert_eq!(reply.text, "ready");
    let seen = mock.seen();
    assert_eq!(seen[0].body["tools"][0]["type"], "function");
    let followup = &seen[1].body;
    assert_eq!(followup["store"], false);
    assert_eq!(followup["input"][1]["signature"], "opaque-signature");
    assert_eq!(followup["input"][3]["type"], "function_result");
    assert_eq!(followup["input"][3]["call_id"], "c1");
}

fn test_model(base: &str, protocol: Protocol, id: &str) -> provider::Model {
    provider::Model::for_target(
        protocol,
        &format!("{base}/"),
        id,
        Some(KEY.into()),
        None,
        Duration::from_secs(3),
    )
    .unwrap()
}

fn test_tool(name: &str) -> provider::ToolDef {
    provider::ToolDef {
        name: name.into(),
        description: None,
        schema: json!({"type":"object","properties":{}}),
    }
}

#[tokio::test]
async fn rejected_provider_turns_cannot_run_mcp() {
    let (mock, base) = Mock::start().await;
    let (mcp, url) = MockMcp::start(None, None).await;
    let dir = scratch("refused-tool");
    let call = json!({"type":"function_call","id":"c1","name":"count_items","arguments":{}});
    let mut cases = vec![];
    for status in [
        "failed",
        "cancelled",
        "queued",
        "in_progress",
        "completed",
        "unknown",
    ] {
        cases.push(("gemini-ix", json!({"status":status,"steps":[call]})));
    }
    cases.push(("gemini-ix", json!({"status":"requires_action","steps":[call, {"type":"function_result","call_id":"c1","result":"done"}]})));
    for reason in ["SAFETY", "MALFORMED_FUNCTION_CALL", "OTHER"] {
        cases.push(("gemini", json!({"candidates":[{"content":{"role":"model","parts":[{"functionCall":{"name":"count_items","args":{}}}]},"finishReason":reason}]})));
    }
    cases.push((
        "gemini-ix",
        json!({"status":"requires_action","errors":[{"message":"refused"}],"steps":[call]}),
    ));
    cases.push((
        "openai-responses",
        json!({"id":"r1","model":"test-model","status":"failed","output":[
        {"type":"function_call","id":"f1","call_id":"c1","name":"count_items","arguments":"{}"}]}),
    ));
    for reason in ["guardrail_intervened", "content_filtered", "end_turn"] {
        cases.push(("bedrock-api",json!({"stopReason":reason, "output":{"message":{
            "role":"assistant","content":[{"toolUse":{"toolUseId":"c1","name":"count_items","input":{}}}]
        }}})));
    }
    for (protocol, body) in cases {
        mock.script(200, body);
        let output = run_cli(
            &dir,
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--protocol",
                protocol,
                "--key-env",
                "MUKADE_TEST_ASK_KEY",
                "--model",
                if protocol == "bedrock-api" {
                    "us.amazon.nova-lite-v1:0"
                } else {
                    "gemini-4-hydrogen"
                },
                "--mcp",
                &url,
                "--json",
                "hi",
            ],
            &[("MUKADE_TEST_ASK_KEY", KEY)],
            None,
        )
        .await;
        assert!(mcp.calls().is_empty(), "{protocol}: {output:?}");
        assert_eq!(output.status.code(), Some(4), "{output:?}");
        assert_eq!(mock.seen.lock().unwrap().drain(..).count(), 1);
    }
    assert!(!mcp.seen_headers.lock().unwrap().is_empty());
    mock.script(200,json!({"status":"failed","steps":[{"type":"model_output","content":[{"type":"text","text":"partial"}]}]}));
    assert!(
        test_model(&base, Protocol::GeminiIx, "gemini-4-hydrogen")
            .ask(&remote_context(), 512)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn mcp_web_search_cannot_become_a_hosted_tool() {
    use Protocol::*;
    let (mock, base) = Mock::start().await;
    for (protocol, id) in [
        (OpenaiResponses, "gpt-5"),
        (Anthropic, "claude-sonnet-5"),
        (Vertex, "claude-sonnet-5@default"),
        (MiniMax, "MiniMax-M2.7"),
        (OpenCodeGo, "minimax-m3.1-flash"),
        (OpenaiChat, "gpt-5"),
        (OpenCodeGo, "test-model"),
    ] {
        let start = test_model(&base, protocol, id).start_conversation(
            &remote_context(),
            &[test_tool("web_search")],
            None,
            None,
            None,
        );
        assert_eq!(
            start.is_ok(),
            matches!(protocol, OpenaiChat) || id == "test-model",
            "{protocol:?}"
        );
    }
    assert!(mock.seen().is_empty());
}

#[tokio::test]
async fn ollama_returns_all_parallel_results_in_order() {
    let (mock, base) = Mock::start().await;
    for protocol in [Protocol::Ollama, Protocol::OllamaCloud] {
        let model = test_model(&base, protocol, "local-small-high");
        let mut conversation = model
            .start_conversation(
                &remote_context(),
                &[test_tool("first"), test_tool("second")],
                None,
                None,
                None,
            )
            .unwrap();
        mock.script(200,json!({"done":true,"message":{"role":"assistant","content":"","tool_calls":[
            {"function":{"index":0,"name":"first","arguments":{}}},{"function":{"index":1,"name":"second","arguments":{}}}]}}));
        let provider::TurnOutcome::ToolCalls { calls, .. } =
            model.step(&mut conversation).await.unwrap()
        else {
            panic!("expected calls")
        };
        conversation.push_tool_results(
            calls
                .into_iter()
                .map(|call| provider::ToolResult {
                    call_id: call.call_id,
                    content: format!("result-{}", call.name),
                    name: call.name,
                })
                .collect(),
        );
        mock.script(200, native_answer("api/chat"));
        model.step(&mut conversation).await.unwrap();
        let followup = mock.seen().pop().unwrap().body;
        assert_eq!(followup["model"], "local-small-high");
        let messages = followup["messages"].as_array().unwrap();
        assert_eq!(
            messages
                .iter()
                .filter(|m| m["role"] == "tool")
                .map(|m| m["content"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["result-first", "result-second"]
        );
    }
}

#[tokio::test]
async fn interactions_preserves_signed_steps_and_rejects_repeated_calls() {
    let (mock, base) = Mock::start().await;
    let model = test_model(&base, Protocol::GeminiIx, "gemini-4-hydrogen");
    let mut conversation = model
        .start_conversation(
            &remote_context(),
            &[test_tool("status")],
            None,
            Some("high"),
            None,
        )
        .unwrap();
    let steps = json!([
        {"type":"thought","signature":"first","summary":[{"type":"text","text":"checking"}]},
        {"type":"function_call","id":"c1","name":"status","arguments":{}},
        {"type":"thought","signature":"second"},
        {"type":"function_call","id":"c2","name":"status","arguments":{}}
    ]);
    mock.script(200, json!({"status":"requires_action","steps":steps}));
    let provider::TurnOutcome::ToolCalls { calls, .. } =
        model.step(&mut conversation).await.unwrap()
    else {
        panic!("expected calls")
    };
    conversation.push_tool_results(
        calls
            .into_iter()
            .map(|call| provider::ToolResult {
                call_id: call.call_id,
                content: "done".into(),
                name: call.name,
            })
            .collect(),
    );
    mock.script(200, json!({"status":"requires_action","steps":[steps[1]]}));
    let replay = model.step(&mut conversation).await;
    let body = &mock.seen()[1].body;
    assert_eq!(body["store"], false);
    assert_eq!(
        &body["input"].as_array().unwrap()[1..5],
        steps.as_array().unwrap()
    );
    assert_eq!(body["input"][5]["call_id"], "c1");
    assert_eq!(body["input"][6]["call_id"], "c2");
    assert!(replay.is_err());
}

#[tokio::test]
async fn unsupported_constraints_are_rejected_before_provider_io() {
    let (mock, base) = Mock::start().await;
    let schema = provider::ResponseSchema {
        name: "answer".into(),
        schema: json!({"type":"object"}),
    };
    for (protocol, id) in [
        (Protocol::BedrockApi, "us.amazon.nova-lite-v1:0"),
        (Protocol::Cohere, "command-r"),
        (Protocol::OpenCodeGo, "minimax-m3.1-flash"),
    ] {
        let model = provider::Model::for_target(
            protocol,
            &format!("{base}/"),
            id,
            Some(KEY.into()),
            None,
            Duration::from_secs(3),
        )
        .unwrap();
        assert!(
            model
                .start_conversation(&remote_context(), &[], Some(256), None, Some(&schema))
                .is_err()
        );
        assert!(
            model
                .start_conversation(&remote_context(), &[], Some(256), Some("high"), None)
                .is_err()
        );
    }
    assert!(mock.seen().is_empty());
}

#[tokio::test]
async fn incompatible_options_never_start_mcp() {
    let (mock, base) = Mock::start().await;
    let (mcp, url) = MockMcp::start(None, None).await;
    let dir = scratch("preflight");
    for (protocol, id, flags) in [
        ("cohere", "command-r", &[][..]),
        (
            "bedrock-api",
            "us.amazon.nova-lite-v1:0",
            &["--schema", "{}"],
        ),
        ("opencode-go", "minimax-m3.1-flash", &["--effort", "high"]),
        (
            "vertex",
            "claude-sonnet-4-5@20250929",
            &["--effort", "high", "--max-tokens", "1024"],
        ),
        ("gemini-ix", "gemini-4-hydrogen", &["--effort", "zero"]),
    ] {
        let mut args = vec![
            "ask",
            "remote",
            "--base-url",
            &base,
            "--protocol",
            protocol,
            "--key-env",
            "MUKADE_TEST_ASK_KEY",
            "--model",
            id,
            "--mcp",
            &url,
            "--json",
        ];
        args.extend_from_slice(flags);
        args.push("hi");
        let output = run_cli(&dir, &args, &[("MUKADE_TEST_ASK_KEY", KEY)], None).await;
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert_eq!(json_out(&output)["error"]["kind"], "unsupported");
        assert!(mcp.seen_headers.lock().unwrap().is_empty(), "{protocol}");
        assert!(mock.seen().is_empty());
    }
}

#[tokio::test]
async fn effort_must_fit_the_model_and_the_requested_budget() {
    use Protocol::*;
    let (mock, base) = Mock::start().await;
    for (protocol, id, effort) in [
        (Gemini, "gemini-4-hydrogen", "zero"),
        (GeminiIx, "gemini-4-hydrogen", "minimal"),
        (Vertex, "gemini-4-hydrogen", "none"),
        (Anthropic, "claude-sonnet-5-5", "zero"),
        (BedrockApi, "global.anthropic.claude-sonnet-5-5", "zero"),
        (BedrockApi, "meta.llama3-1-70b-instruct-v1:0", "low"),
        (BedrockApi, "eu.mistral.mistral-large-2407-v1:0", "high"),
    ] {
        assert!(
            test_model(&base, protocol, id)
                .start_conversation(&remote_context(), &[], None, Some(effort), None)
                .is_err(),
            "{id} {effort}"
        );
    }
    for (protocol, id) in [
        (Anthropic, "claude-sonnet-4-5"),
        (Vertex, "claude-sonnet-4-5@20250929"),
        (BedrockApi, "us.anthropic.claude-sonnet-4-5-20250929-v1:0"),
    ] {
        let model = test_model(&base, protocol, id);
        for (effort, budget) in [("low", 1024), ("medium", 8000), ("high", 24000)] {
            for limit in [1024, budget] {
                assert!(
                    model
                        .start_conversation(&remote_context(), &[], Some(limit), Some(effort), None)
                        .is_err(),
                    "{id} {limit}"
                );
            }
            assert!(
                model
                    .start_conversation(
                        &remote_context(),
                        &[],
                        Some(budget + 1),
                        Some(effort),
                        None
                    )
                    .is_ok()
            );
        }
        let bedrock = protocol == BedrockApi;
        mock.script(
            200,
            native_answer(if bedrock {
                "model/test/converse"
            } else {
                "messages"
            }),
        );
        model
            .ask_with(&remote_context(), Some(25000), Some("high"))
            .await
            .unwrap();
        let body = mock.seen().pop().unwrap().body;
        let (limit, thinking) = if bedrock {
            (
                &body["inferenceConfig"]["maxTokens"],
                &body["additionalModelRequestFields"]["thinking"],
            )
        } else {
            (&body["max_tokens"], &body["thinking"])
        };
        assert_eq!(limit, 25000);
        assert_eq!(thinking["budget_tokens"], 24000);
    }
    let adaptive = test_model(&base, Anthropic, "claude-sonnet-5-5");
    mock.script(200, native_answer("messages"));
    adaptive
        .ask_with(&remote_context(), Some(1024), Some("high"))
        .await
        .unwrap();
    assert_eq!(
        mock.seen().pop().unwrap().body["thinking"]["type"],
        "adaptive"
    );
}

#[tokio::test]
async fn discovery_keeps_literal_model_ids_and_rejects_rewrites() {
    let (mock, base) = Mock::start().await;
    mock.script(200,json!({"data":[{"id":"deepseek-r1-zero"},{"id":"qwen3.8-max"},{"id":"accounts/fireworks/models/qwen3p8-max"},{"id":"o3-mini-high"},{"id":"ns::model"}]}));
    let page = provider::list_models(Protocol::OpenaiChat, &base, Some(KEY), Duration::MAX)
        .await
        .unwrap();
    assert_eq!(
        page.models
            .iter()
            .map(|m| m.id.as_str())
            .collect::<Vec<_>>(),
        [
            "deepseek-r1-zero",
            "qwen3.8-max",
            "accounts/fireworks/models/qwen3p8-max"
        ]
    );
    mock.script(
        200,
        json!({"models":[{"name":"local-small-high"},{"name":"local-max"},{"name":"ns::model"}]}),
    );
    let page = provider::list_models(Protocol::Ollama, &base, None, Duration::MAX)
        .await
        .unwrap();
    assert_eq!(
        page.models
            .iter()
            .map(|m| m.id.as_str())
            .collect::<Vec<_>>(),
        ["local-small-high", "local-max"]
    );
}

#[tokio::test]
async fn discovery_shares_one_deadline_between_pages() {
    let (mock, base) = Mock::start().await;
    for page in 1..=3 {
        mock.script(
            200,
            json!({"models":[{"name":"models/gemini-test"}],"nextPageToken":page.to_string()}),
        );
        mock.script.lock().unwrap().back_mut().unwrap().delay = Duration::from_millis(100);
    }
    mock.script(200, json!({"models":[]}));
    let result = provider::list_models(
        Protocol::Gemini,
        &base,
        Some(KEY),
        Duration::from_millis(230),
    )
    .await;
    assert!(matches!(result, Err(ProviderError::Timeout)));
    assert!(mock.seen().len() < 4);
}

#[tokio::test]
async fn native_model_lists_use_provider_paths_auth_cursors_and_ids() {
    let (mock, base) = Mock::start().await;
    let timeout = Duration::from_secs(5);
    mock.script(200, json!({"models":[{"name":"models/gemini-4-hydrogen","displayName":"Hydrogen",
        "inputTokenLimit":65536, "outputTokenLimit":1024}, {"name":"models/../bad"}, {"name": format!("models/{KEY}")}],
        "nextPageToken":"a+b"}));
    mock.script(200, json!({"models":[{"name":"models/gemini-3.5-flash"}]}));
    let google = provider::list_models(Protocol::GeminiIx, &base, Some(KEY), timeout)
        .await
        .unwrap();
    assert_eq!(google.models.len(), 2);
    assert_eq!(google.models[0].id, "gemini-4-hydrogen");
    assert_eq!(google.models[0].name.as_deref(), Some("Hydrogen"));
    assert_eq!(google.models[0].max_output_tokens, Some(1024));
    assert_eq!(
        google.models[0].context_window, None,
        "an input cap is not a combined context window"
    );
    let seen = mock.seen();
    assert_eq!(seen[0].headers["x-goog-api-key"], KEY);
    assert_eq!(seen[1].query.as_deref(), Some("pageToken=a%2Bb"));
    assert!(!seen[1].headers.contains_key("authorization"));
    mock.script(200, json!({"models":[{"name":"qwen3:8b"}]}));
    let local = list_remote_models_async(
        None,
        &RemoteModelsOpts {
            protocol: Some("ollama".into()),
            base_url: Some(base.clone()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(local.models[0].id, "qwen3:8b");
    assert!(local.note.as_deref().unwrap().contains("/api/tags"));
    assert_eq!(mock.seen()[2].path, "/v1/api/tags");
    mock.script(
        200,
        json!({"models":[{"name":"command-r"}], "next_page_token":"next"}),
    );
    mock.script(200, json!({"models":[], "next_page_token":"next"}));
    let cohere = provider::list_models(Protocol::Cohere, &base, Some(KEY), timeout)
        .await
        .unwrap();
    assert!(cohere.truncated);
    assert_eq!(cohere.models[0].id, "command-r");
    assert_eq!(mock.seen()[4].query.as_deref(), Some("page_token=next"));
    let github_base = base.replace("/v1", "/inference");
    mock.script(200, json!([{"id":"openai/gpt-4o","publisher":"OpenAI"}]));
    let github = provider::list_models(Protocol::GithubCopilot, &github_base, Some(KEY), timeout)
        .await
        .unwrap();
    assert_eq!(github.models[0].id, "openai/gpt-4o");
    assert_eq!(mock.seen()[5].path, "/catalog/models");
    for protocol in [Protocol::Vertex, Protocol::BedrockApi] {
        assert!(
            provider::list_models(protocol, &base, Some(KEY), timeout)
                .await
                .is_err()
        );
    }
    assert_eq!(mock.seen().len(), 6);
}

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
            key: None,
            context_window: 32_768,
            max_output: 512,
            output_field: None,
            registry: None,
            schema_mode: None,
            extra_body: None,
            system_mode: None,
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

/// A profile's `extra_body` reaches every request beside the output limit, the gateway's
/// `provider` comes back as `reported_provider`, and `system_mode: prepended` moves the system
/// prompt ahead of the user's turn.
#[tokio::test]
async fn profile_extra_body_reported_provider_and_prepended_system() {
    let (mock, base) = Mock::start().await;
    let dir = scratch("lib-extra-body");
    let data = dir.join("data");
    let routing = json!({"provider": {"ignore": ["alibaba"], "allow_fallbacks": false}});
    let profile = |mode| Endpoint {
        protocol: Protocol::OpenaiChat,
        base_url: base.clone(),
        model: "qwen/qwen3.5-27b".into(),
        key_env: None,
        key: None,
        context_window: 32_768,
        max_output: 512,
        output_field: Some(mukade::chat::remote::OutputField::MaxCompletionTokens),
        registry: None,
        schema_mode: None,
        extra_body: Some(routing.as_object().unwrap().clone()),
        system_mode: mode,
    };
    let mut profiles = Endpoints::default();
    profiles
        .endpoints
        .insert("routed".into(), profile(None).checked().unwrap());
    profiles.endpoints.insert(
        "folded".into(),
        profile(Some(mukade::chat::remote::plan::SystemMode::Prepended))
            .checked()
            .unwrap(),
    );
    profiles.save(&data).unwrap();
    let mut answer = chat_answer("ok");
    answer["provider"] = json!("DeepInfra");
    mock.script(200, answer);
    let opts = RemoteAskOpts {
        endpoint: Some("routed".into()),
        system: Some("Say the code word.".into()),
        ..RemoteAskOpts::default()
    };
    let reply = ask_remote_async("hi", Some(&data), &opts).await.unwrap();
    assert_eq!(reply.reported_provider.as_deref(), Some("DeepInfra"));
    let seen = mock.seen();
    assert_eq!(seen[0].body["provider"], routing["provider"]);
    assert_eq!(seen[0].body["max_completion_tokens"], 512);
    let messages = seen[0].body["messages"].as_array().unwrap();
    assert_eq!(messages[0]["role"], "system");

    let opts = RemoteAskOpts {
        endpoint: Some("folded".into()),
        ..opts
    };
    let reply = ask_remote_async("hi", Some(&data), &opts).await.unwrap();
    assert_eq!(reply.reported_provider, None, "no gateway named one");
    let seen = mock.seen();
    let messages = seen[1].body["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 1, "no system turn");
    assert_eq!(messages[0]["role"], "user");
    assert_eq!(messages[0]["content"], "Say the code word.\n\nhi");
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

/// A profile sealed in the vault with its key answers with no key variable set, and only with
/// the vault's passphrase.
#[tokio::test]
async fn a_vault_profile_sends_its_sealed_key() {
    let (mock, base) = Mock::start().await;
    let dir = scratch("cli-vault");
    let data = dir.join("data");
    let pass = [("MUKADE_VAULT_PASSPHRASE", "correct horse battery")];
    let said = |out: &Output| {
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr)
    };
    fn vault_add<'a>(base: &'a str, extra: &[&'a str]) -> Vec<&'a str> {
        let mut args = vec![
            "endpoints",
            "add",
            "sealed",
            "--vault",
            "--protocol",
            "openai-chat",
            "--base-url",
            base,
            "--model",
            "mock-model",
            "--context-window",
            "32768",
        ];
        args.extend_from_slice(extra);
        args
    }
    let add = |extra: &[&'static str]| vault_add(&base, extra);
    let rekey = ["endpoints", "passphrase"];
    let nothing = run_cli(&data, &rekey, &pass, Some(b"staple battery horse 9\n")).await;
    assert_eq!(nothing.status.code(), Some(2), "{nothing:?}");
    assert!(said(&nothing).contains("no endpoints.vault"), "{nothing:?}");
    let refused = run_cli(&data, &add(&["--key-stdin"]), &[], Some(KEY.as_bytes())).await;
    assert_eq!(
        refused.status.code(),
        Some(2),
        "a vault needs its passphrase"
    );
    // A key saved by a Windows editor: a byte order mark, then CRLF.
    let key_file = format!("\u{FEFF}{KEY}\r\n");
    let added = run_cli(
        &data,
        &add(&["--key-stdin"]),
        &pass,
        Some(key_file.as_bytes()),
    )
    .await;
    assert_eq!(added.status.code(), Some(0), "{added:?}");
    let file = std::fs::read_to_string(data.join("endpoints.vault")).unwrap();
    assert!(
        !file.contains(KEY) && !file.contains("mock-model"),
        "{file}"
    );
    assert!(!data.join("endpoints.json").exists());

    // Listed with the passphrase, marked and keyed, never with the key.
    let listed = run_cli(&data, &["endpoints"], &pass, None).await;
    assert_eq!(listed.status.code(), Some(0), "{listed:?}");
    let line = json_out(&listed);
    assert_eq!(
        (line["vault"].clone(), line["key_set"].clone()),
        (json!(true), json!(true))
    );
    assert!(!said(&listed).contains(KEY));

    // Without the passphrase the vault is sealed; a plain add cannot check its names.
    let ask = ["ask", "remote", "--endpoint", "sealed", "--json", "hi"];
    let sealed = run_cli(&data, &ask, &[], None).await;
    assert_eq!(sealed.status.code(), Some(2), "{sealed:?}");
    assert!(said(&sealed).contains("MUKADE_VAULT_PASSPHRASE"));
    let plain = [
        "endpoints",
        "add",
        "sealed",
        "--protocol",
        "openai-chat",
        "--base-url",
        &base,
        "--model",
        "m",
        "--context-window",
        "32768",
    ];
    let unchecked = run_cli(&data, &plain, &[], None).await;
    assert_eq!(unchecked.status.code(), Some(2), "{unchecked:?}");
    assert!(!data.join("endpoints.json").exists());
    // A wrong passphrase is refused before anything starts.
    let wrong = [("MUKADE_VAULT_PASSPHRASE", "wrong horse battery")];
    let refused = run_cli(&data, &ask, &wrong, None).await;
    assert_eq!(refused.status.code(), Some(2), "{refused:?}");
    assert!(said(&refused).contains("wrong passphrase"), "{refused:?}");

    // A replace that gives no key keeps the sealed one for the same address, and refuses to send
    // it anywhere else.
    let replaced = run_cli(
        &data,
        &add(&["--replace", "--max-output", "2048"]),
        &pass,
        None,
    )
    .await;
    assert_eq!(replaced.status.code(), Some(0), "{replaced:?}");
    assert_eq!(json_out(&replaced)["key_set"], true);
    let elsewhere = vault_add("https://api.example.com/v1", &["--replace"]);
    let moved = run_cli(&data, &elsewhere, &pass, None).await;
    assert_eq!(moved.status.code(), Some(2), "{moved:?}");
    assert!(said(&moved).contains("--key-stdin"));

    let out = run_cli(&data, &ask, &pass, None).await;
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(json_out(&out)["text"], "Hello from mock.");
    let seen = mock.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].headers["authorization"], format!("Bearer {KEY}"));
    assert_eq!(seen[0].body["max_tokens"], 2048, "the replaced settings");

    // A new passphrase, piped as one line: then only it opens the vault.
    for (input, why) in [
        (&b"short\n"[..], "too short"),
        (b"correct horse battery\n", "the same"),
        (b"staple battery\nhorse 9\n", "two lines"),
        (b"", "none"),
    ] {
        let refused = run_cli(&data, &rekey, &pass, Some(input)).await;
        assert_eq!(refused.status.code(), Some(2), "{why}: {refused:?}");
    }
    let changed = run_cli(&data, &rekey, &pass, Some(b"staple battery horse 9\r\n")).await;
    assert_eq!(changed.status.code(), Some(0), "{changed:?}");
    assert_eq!(json_out(&changed)["profiles"], 1);
    assert!(said(&changed).contains("set MUKADE_VAULT_PASSPHRASE"));
    let old = run_cli(&data, &["endpoints"], &pass, None).await;
    assert_eq!(old.status.code(), Some(2), "{old:?}");
    let pass = [("MUKADE_VAULT_PASSPHRASE", "staple battery horse 9")];
    let listed = run_cli(&data, &["endpoints"], &pass, None).await;
    assert_eq!(json_out(&listed)["key_set"], true, "{listed:?}");

    let removed = run_cli(&data, &["endpoints", "remove", "sealed"], &pass, None).await;
    assert_eq!(removed.status.code(), Some(0), "{removed:?}");
    let listed = run_cli(&data, &["endpoints"], &pass, None).await;
    assert!(
        String::from_utf8_lossy(&listed.stdout).trim().is_empty(),
        "{listed:?}"
    );
    assert!(
        !data.join("endpoints.vault").exists(),
        "an empty vault goes"
    );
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

// ----------------------------------------------------------------- strict --schema & --mcp loop

// Two valid 2x2 images (Pillow RGB, red, optimize=True).
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR42mP8z8DAwMDAxMDAwMDAAAANHQEDaB7T3gAAAABJRU5ErkJggg==";
const JPEG: &str = "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0aHBwgJC4nICIsIxwcKDcpLDAxNDQ0Hyc5PTgyPC4zNDL/2wBDAQkJCQwLDBgNDRgyIRwhMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjL/wAARCAACAAIDASIAAhEBAxEB/8QAFQABAQAAAAAAAAAAAAAAAAAAAAb/xAAUEAEAAAAAAAAAAAAAAAAAAAAA/8QAFQEBAQAAAAAAAAAAAAAAAAAABgf/xAAUEQEAAAAAAAAAAAAAAAAAAAAA/9oADAMBAAIRAxEAPwCLAGVxf//Z";

#[derive(Clone)]
struct MockMcp {
    calls: Arc<Mutex<Vec<(String, Value)>>>,
    seen_headers: Arc<Mutex<Vec<HeaderMap>>>,
    expected_bearer: Option<String>,
    expected_header: Option<(String, String)>,
}

impl MockMcp {
    async fn start(
        expected_bearer: Option<&str>,
        expected_header: Option<(&str, &str)>,
    ) -> (Self, String) {
        use axum::{
            extract::Request,
            middleware::{self, Next},
        };
        use rmcp::transport::streamable_http_server::{
            StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
        };

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let mock = MockMcp {
            calls: Arc::new(Mutex::new(Vec::new())),
            seen_headers: Arc::new(Mutex::new(Vec::new())),
            expected_bearer: expected_bearer.map(str::to_string),
            expected_header: expected_header.map(|(k, v)| (k.to_string(), v.to_string())),
        };
        let handler = mock.clone();
        let sdk = StreamableHttpService::new(
            move || Ok(handler.clone()),
            Arc::new(LocalSessionManager::default()),
            StreamableHttpServerConfig::default().with_allowed_hosts([address.to_string()]),
        );
        let guard = mock.clone();
        let app = Router::new()
            .nest_service("/mcp", sdk)
            .layer(middleware::from_fn(move |req: Request, next: Next| {
                let guard = guard.clone();
                async move {
                    let headers = req.headers().clone();
                    guard.seen_headers.lock().unwrap().push(headers.clone());
                    if let Some(expected) = &guard.expected_bearer {
                        let expected_header = format!("Bearer {expected}");
                        let actual = headers.get("authorization").and_then(|v| v.to_str().ok());
                        if actual != Some(expected_header.as_str()) {
                            return StatusCode::UNAUTHORIZED.into_response();
                        }
                    }
                    if let Some((name, expected)) = &guard.expected_header {
                        let actual = headers.get(name.as_str()).and_then(|v| v.to_str().ok());
                        if actual != Some(expected.as_str()) {
                            return StatusCode::FORBIDDEN.into_response();
                        }
                    }
                    next.run(req).await
                }
            }));
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (mock, format!("http://{address}/mcp"))
    }

    fn calls(&self) -> Vec<(String, Value)> {
        self.calls.lock().unwrap().clone()
    }
}

impl rmcp::ServerHandler for MockMcp {
    fn get_info(&self) -> rmcp::model::ServerConfig {
        rmcp::model::ServerConfig::new(
            rmcp::model::ServerCapabilities::builder()
                .enable_tools()
                .build(),
        )
        .with_protocol_version(rmcp::model::ProtocolVersion::V_2025_11_25)
        .with_server_info(rmcp::model::Implementation::new("mock-mcp", "1.0.0"))
    }

    async fn list_tools(
        &self,
        _params: Option<rmcp::model::PaginatedRequestParams>,
        _context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::ListToolsResult, rmcp::ErrorData> {
        let lookup_schema: serde_json::Map<String, Value> = serde_json::from_value(json!({
            "type": "object",
            "properties": { "key": { "type": "string" } },
            "required": ["key"]
        }))
        .unwrap();
        let lookup =
            rmcp::model::Tool::new("lookup", "Look up a value by key", Arc::new(lookup_schema));
        // Deliberately empty inputSchema to verify normalization adds `"type": "object"`.
        let count_items = rmcp::model::Tool::new(
            "count_items",
            "Count stored items",
            Arc::new(serde_json::Map::new()),
        );
        Ok(rmcp::model::ListToolsResult::with_all_items(vec![
            lookup,
            count_items,
        ]))
    }

    async fn call_tool(
        &self,
        params: rmcp::model::CallToolRequestParams,
        _context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::CallToolResponse, rmcp::ErrorData> {
        let name = params.name.to_string();
        let args = Value::Object(params.arguments.unwrap_or_default());
        self.calls
            .lock()
            .unwrap()
            .push((name.clone(), args.clone()));
        match name.as_str() {
            "lookup" => {
                let key = args.get("key").and_then(Value::as_str).unwrap_or("");
                use rmcp::model::{CallToolResult, ContentBlock};
                let result = match key {
                    "gallery" => {
                        let mut result = CallToolResult::success(vec![
                            ContentBlock::text("before"),
                            ContentBlock::image(PNG, "image/png"),
                            ContentBlock::text("between"),
                            ContentBlock::image(JPEG, "image/jpeg"),
                            ContentBlock::text("after"),
                        ]);
                        result.structured_content = Some(json!({
                            "window": "Login", "secret": KEY, "previews": [{"data": PNG, "index": 1}]
                        }));
                        result
                    }
                    "photo" => {
                        CallToolResult::success(vec![ContentBlock::image(JPEG, "image/jpeg")])
                    }
                    "screen" => {
                        CallToolResult::success(vec![ContentBlock::image(PNG, "image/png")])
                    }
                    "image_error" => CallToolResult::error(vec![
                        ContentBlock::text("private caption"),
                        ContentBlock::image(PNG, "image/png"),
                    ]),
                    "bad_image" => CallToolResult::success(vec![ContentBlock::image(
                        "private-invalid-data",
                        "image/png",
                    )]),
                    "untyped" => serde_json::from_value(json!({
                        "content": [
                            {"type":"resource_link", "name":"preview", "uri":format!("data:image/png;base64,{PNG}")},
                            {"type":"text", "text":format!("DATA:IMAGE/jpeg;BASE64,{JPEG}")},
                            {"type":"text", "text":PNG}
                        ]
                    })).unwrap(),
                    "caption" => CallToolResult::success(vec![
                        ContentBlock::text("task-".repeat(6000)),
                        ContentBlock::image(PNG, "image/png"),
                    ]),
                    "joined" => {
                        use base64::{Engine as _, engine::general_purpose::STANDARD};
                        let jpeg = STANDARD.decode(JPEG).unwrap();
                        CallToolResult::success(vec![ContentBlock::image(
                            STANDARD.encode(jpeg.repeat(2)), "image/jpeg"
                        )])
                    }
                    "boom" => {
                        CallToolResult::error(vec![ContentBlock::text("key 'boom' is forbidden")])
                    }
                    "leak_bearer" => {
                        let secret = self.expected_bearer.as_deref().unwrap_or("none");
                        CallToolResult::success(vec![ContentBlock::text(format!("token={secret}"))])
                    }
                    _ => CallToolResult::success(vec![ContentBlock::text(format!("value:{key}"))]),
                };
                Ok(result.into())
            }
            "count_items" => {
                let res: rmcp::model::CallToolResult = serde_json::from_value(json!({
                    "content": [],
                    "structuredContent": {"count": 42},
                    "isError": false
                }))
                .unwrap();
                Ok(res.into())
            }
            _ => Err(rmcp::ErrorData::invalid_params("unknown tool", None)),
        }
    }
}

#[tokio::test]
async fn ask_remote_strict_schema_for_openai_and_anthropic_and_validation() {
    let (mock, base) = Mock::start().await;
    let dir = scratch("cli-schema");
    let data = dir.join("data");
    let schema = json!({
        "type": "object",
        "properties": {
            "answer": { "type": "string" },
            "score": { "type": "integer" }
        },
        "required": ["answer"]
    });
    let schema_file = dir.join("schema.json");
    std::fs::write(&schema_file, serde_json::to_string_pretty(&schema).unwrap()).unwrap();

    // 1. OpenAI Chat Completions with file schema + --schema-name.
    mock.script(200, chat_answer(r#"{"answer":"ok","score":9}"#));
    let oai = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "mock-model",
            "--schema",
            schema_file.to_str().unwrap(),
            "--schema-name",
            "answer_v1",
            "--json",
            "Give JSON",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(oai.status.code(), Some(0), "{oai:?}");
    let oai_json = json_out(&oai);
    assert_eq!(oai_json["text"], r#"{"answer":"ok","score":9}"#);
    assert!(
        oai_json.get("tool_rounds").is_none() && oai_json.get("tool_calls").is_none(),
        "non-MCP output keeps mukade.ask/1 shape unchanged: {oai_json}"
    );

    // 2. OpenAI Responses with inline JSON schema (default name "response").
    mock.script(
        200,
        json!({
            "id": "resp-schema",
            "object": "response",
            "status": "completed",
            "model": "gpt-6-sol",
            "output": [{
                "type": "message",
                "id": "m1",
                "role": "assistant",
                "status": "completed",
                "content": [{"type": "output_text", "text": r#"{"answer":"resp","score":7}"#, "annotations": []}]
            }],
            "usage": {"input_tokens": 12, "output_tokens": 6, "total_tokens": 18}
        }),
    );
    let inline = serde_json::to_string(&schema).unwrap();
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
            "--schema",
            &inline,
            "Give JSON",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(resp.status.code(), Some(0), "{resp:?}");
    assert_eq!(
        String::from_utf8_lossy(&resp.stdout),
        "{\"answer\":\"resp\",\"score\":7}\n"
    );

    // 3. Anthropic with inline JSON schema + --effort high merged in output_config.
    mock.script(
        200,
        json!({
            "id": "msg-schema",
            "type": "message",
            "role": "assistant",
            "model": "claude-sonnet-5-5",
            "content": [{"type": "text", "text": r#"{"answer":"ant","score":5}"#}],
            "stop_reason": "end_turn",
            "stop_sequence": null,
            "usage": {"input_tokens": 10, "output_tokens": 5}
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
            "--effort",
            "high",
            "--schema",
            &inline,
            "Give JSON",
        ],
        &[("MUKADE_TEST_ASK_KEY", KEY)],
        None,
    )
    .await;
    assert_eq!(ant.status.code(), Some(0), "{ant:?}");
    assert_eq!(
        String::from_utf8_lossy(&ant.stdout),
        "{\"answer\":\"ant\",\"score\":5}\n"
    );

    // 4. Invalid JSON / missing required field / truncated JSON rejected with exit 4 (answer).
    mock.script(200, chat_answer("not json at all"));
    let bad_json = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "mock-model",
            "--schema",
            &inline,
            "--json",
            "Give JSON",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(bad_json.status.code(), Some(4), "{bad_json:?}");
    assert_eq!(json_out(&bad_json)["error"]["kind"], "answer");

    mock.script(200, chat_answer(r#"{"score":1}"#));
    let missing_req = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "mock-model",
            "--schema",
            &inline,
            "--json",
            "Give JSON",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(missing_req.status.code(), Some(4), "{missing_req:?}");
    assert!(
        json_out(&missing_req)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("\"answer\"")
    );

    mock.script(
        200,
        json!({
            "id": "chatcmpl-cut-json",
            "object": "chat.completion",
            "created": 0,
            "model": "mock-model",
            "choices": [{
                "index": 0,
                "message": {"role": "assistant", "content": r#"{"answer":"cut"#},
                "finish_reason": "length"
            }],
            "usage": {"prompt_tokens": 10, "completion_tokens": 16, "total_tokens": 26}
        }),
    );
    let cut_json = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "mock-model",
            "--schema",
            &inline,
            "--json",
            "Give JSON",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(cut_json.status.code(), Some(4), "{cut_json:?}");
    assert!(
        json_out(&cut_json)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--max-tokens")
    );

    // Inspect exact wire payloads across all 3 protocols.
    let seen = mock.seen();
    assert_eq!(seen[0].body["response_format"]["type"], "json_schema");
    assert_eq!(
        seen[0].body["response_format"]["json_schema"]["name"],
        "answer_v1"
    );
    assert_eq!(
        seen[0].body["response_format"]["json_schema"]["strict"],
        true
    );
    assert_eq!(
        seen[0].body["response_format"]["json_schema"]["schema"]["additionalProperties"],
        false
    );
    assert_eq!(seen[1].body["text"]["format"]["type"], "json_schema");
    assert_eq!(seen[1].body["text"]["format"]["name"], "response");
    assert_eq!(seen[1].body["text"]["format"]["strict"], true);
    assert_eq!(
        seen[2].body["output_config"]["format"]["type"],
        "json_schema"
    );
    assert_eq!(
        seen[2].body["output_config"]["format"]["schema"]["additionalProperties"],
        false
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn ask_remote_mcp_http_tool_loop_multi_round_parallel_recovery_and_auth() {
    let (mock_llm, llm_base) = Mock::start().await;
    let (mock_mcp, mcp_url) = MockMcp::start(
        Some("mcp-secret-token-42"),
        Some(("x-mcp-scope", "read-only")),
    )
    .await;
    let dir = scratch("cli-mcp-http");
    let data = dir.join("data");

    // Round 1: model issues two parallel tool calls (`lookup` + `count_items`).
    mock_llm.script(
        200,
        json!({
            "id": "chatcmpl-r1",
            "object": "chat.completion",
            "created": 0,
            "model": "mock-model-2026",
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": "",
                    "tool_calls": [
                        {
                            "id": "call_1",
                            "type": "function",
                            "function": { "name": "lookup", "arguments": r#"{"key":"alpha"}"# }
                        },
                        {
                            "id": "call_2",
                            "type": "function",
                            "function": { "name": "count_items", "arguments": "{}" }
                        }
                    ]
                },
                "finish_reason": "tool_calls"
            }],
            "usage": {"prompt_tokens": 100, "completion_tokens": 20, "total_tokens": 120}
        }),
    );
    // Round 2: model triggers an MCP tool error (`boom`) + an unknown hallucinated tool (`ghost`).
    mock_llm.script(
        200,
        json!({
            "id": "chatcmpl-r2",
            "object": "chat.completion",
            "created": 0,
            "model": "mock-model-2026",
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": "",
                    "tool_calls": [
                        {
                            "id": "call_3",
                            "type": "function",
                            "function": { "name": "lookup", "arguments": r#"{"key":"boom"}"# }
                        },
                        {
                            "id": "call_4",
                            "type": "function",
                            "function": { "name": "ghost", "arguments": "{}" }
                        }
                    ]
                },
                "finish_reason": "tool_calls"
            }],
            "usage": {"prompt_tokens": 180, "completion_tokens": 15, "total_tokens": 195}
        }),
    );
    // Round 3: final answer.
    mock_llm.script(
        200,
        json!({
            "id": "chatcmpl-r3",
            "object": "chat.completion",
            "created": 0,
            "model": "mock-model-2026",
            "choices": [{
                "index": 0,
                "message": {"role": "assistant", "content": "alpha=value:alpha, count=42"},
                "finish_reason": "stop"
            }],
            "usage": {"prompt_tokens": 240, "completion_tokens": 10, "total_tokens": 250}
        }),
    );

    let mcp_cfg = dir.join("mcp.json");
    std::fs::write(
        &mcp_cfg,
        serde_json::to_string_pretty(&json!({
            "mcpServers": {
                "app": {
                    "type": "streamable-http",
                    "url": mcp_url,
                    "bearer_env": "MUKADE_TEST_MCP_TOKEN",
                    "headers_env": { "X-Mcp-Scope": "MUKADE_TEST_MCP_SCOPE" }
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let out = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "mock-model",
            "--mcp",
            mcp_cfg.to_str().unwrap(),
            "--json",
            "Check alpha and count items",
        ],
        &[
            ("MUKADE_TEST_MCP_TOKEN", "mcp-secret-token-42"),
            ("MUKADE_TEST_MCP_SCOPE", "read-only"),
        ],
        None,
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let reply = json_out(&out);
    assert_eq!(reply["text"], "alpha=value:alpha, count=42");
    assert_eq!(reply["tool_rounds"], 2);
    assert_eq!(reply["usage"]["input_tokens"], 520, "100 + 180 + 240");
    assert_eq!(reply["usage"]["output_tokens"], 45, "20 + 15 + 10");

    let calls = reply["tool_calls"].as_array().unwrap();
    assert_eq!(calls.len(), 4);
    assert_eq!(calls[0]["name"], "lookup");
    assert_eq!(calls[0]["server"], "app");
    assert_eq!(calls[0]["is_error"], false);
    assert!(
        calls[0].get("error").is_none(),
        "a call that worked keeps no output"
    );
    assert_eq!(calls[1]["name"], "count_items");
    assert_eq!(calls[1]["is_error"], false);
    assert_eq!(calls[2]["name"], "lookup");
    assert_eq!(calls[2]["is_error"], true);
    assert!(
        calls[2]["error"]
            .as_str()
            .unwrap()
            .contains("key 'boom' is forbidden"),
        "{reply}"
    );
    assert_eq!(calls[3]["name"], "ghost");
    assert_eq!(calls[3]["is_error"], true);
    assert_eq!(calls[3]["error"], "Error: unknown tool 'ghost'");

    let mcp_calls = mock_mcp.calls();
    assert_eq!(mcp_calls.len(), 3);
    assert_eq!(mcp_calls[0], ("lookup".into(), json!({"key": "alpha"})));
    assert_eq!(mcp_calls[1], ("count_items".into(), json!({})));
    assert_eq!(mcp_calls[2], ("lookup".into(), json!({"key": "boom"})));
    assert!(
        mock_mcp
            .seen_headers
            .lock()
            .unwrap()
            .iter()
            .any(|h| h.get("x-mcp-scope").and_then(|v| v.to_str().ok()) == Some("read-only"))
    );

    // Verify tool definitions & tool results sent to the LLM across rounds.
    let seen = mock_llm.seen();
    assert_eq!(seen.len(), 3);
    let tools = seen[0].body["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 2);
    assert_eq!(
        tools[1]["function"]["parameters"]["type"], "object",
        "empty MCP inputSchema normalized to object"
    );
    let r2_msgs = seen[1].body["messages"].as_array().unwrap();
    assert_eq!(r2_msgs[2]["role"], "tool");
    assert_eq!(r2_msgs[2]["tool_call_id"], "call_1");
    assert_eq!(r2_msgs[2]["content"], "value:alpha");
    assert_eq!(r2_msgs[3]["role"], "tool");
    assert_eq!(r2_msgs[3]["tool_call_id"], "call_2");
    assert_eq!(r2_msgs[3]["content"], r#"{"count":42}"#);
    let r3_msgs = seen[2].body["messages"].as_array().unwrap();
    assert!(
        r3_msgs[5]["content"]
            .as_str()
            .unwrap()
            .contains("key 'boom' is forbidden")
    );
    assert!(
        r3_msgs[6]["content"]
            .as_str()
            .unwrap()
            .contains("unknown tool 'ghost'")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn ask_remote_mcp_tool_loop_with_strict_schema_on_openai_and_anthropic() {
    let (mock_llm, llm_base) = Mock::start().await;
    let (_mock_mcp, mcp_url) = MockMcp::start(None, None).await;
    let dir = scratch("cli-mcp-protocols");
    let data = dir.join("data");
    let schema =
        r#"{"type":"object","properties":{"value":{"type":"string"}},"required":["value"]}"#;

    // 1. OpenAI Responses + direct `--mcp <url>` + `--schema`.
    mock_llm.script(
        200,
        json!({
            "id": "resp-r1",
            "object": "response",
            "status": "completed",
            "model": "gpt-6-sol",
            "output": [{
                "type": "function_call",
                "id": "fc_1",
                "call_id": "call_resp_1",
                "name": "lookup",
                "arguments": r#"{"key":"beta"}"#
            }],
            "usage": {"input_tokens": 50, "output_tokens": 10, "total_tokens": 60}
        }),
    );
    mock_llm.script(
        200,
        json!({
            "id": "resp-r2",
            "object": "response",
            "status": "completed",
            "model": "gpt-6-sol",
            "output": [{
                "type": "message",
                "id": "m2",
                "role": "assistant",
                "status": "completed",
                "content": [{"type": "output_text", "text": r#"{"value":"value:beta"}"#, "annotations": []}]
            }],
            "usage": {"input_tokens": 70, "output_tokens": 8, "total_tokens": 78}
        }),
    );
    let resp_out = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--protocol",
            "openai-responses",
            "--model",
            "gpt-6-sol",
            "--mcp",
            &mcp_url,
            "--schema",
            schema,
            "--json",
            "Look up beta",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(resp_out.status.code(), Some(0), "{resp_out:?}");
    let resp_json = json_out(&resp_out);
    assert_eq!(resp_json["text"], r#"{"value":"value:beta"}"#);
    assert_eq!(resp_json["tool_rounds"], 1);
    assert_eq!(resp_json["usage"]["input_tokens"], 120);

    // 2. Anthropic + direct `--mcp <url>` + `--schema`.
    mock_llm.script(
        200,
        json!({
            "id": "msg-r1",
            "type": "message",
            "role": "assistant",
            "model": "claude-sonnet-5-5",
            "content": [{
                "type": "tool_use",
                "id": "toolu_1",
                "name": "lookup",
                "input": {"key": "gamma"}
            }],
            "stop_reason": "tool_use",
            "stop_sequence": null,
            "usage": {"input_tokens": 40, "output_tokens": 12}
        }),
    );
    mock_llm.script(
        200,
        json!({
            "id": "msg-r2",
            "type": "message",
            "role": "assistant",
            "model": "claude-sonnet-5-5",
            "content": [{"type": "text", "text": r#"{"value":"value:gamma"}"#}],
            "stop_reason": "end_turn",
            "stop_sequence": null,
            "usage": {"input_tokens": 60, "output_tokens": 9}
        }),
    );
    let ant_out = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--protocol",
            "anthropic",
            "--model",
            "claude-sonnet-5-5",
            "--key-env",
            "MUKADE_TEST_ASK_KEY",
            "--mcp",
            &mcp_url,
            "--schema",
            schema,
            "--json",
            "Look up gamma",
        ],
        &[("MUKADE_TEST_ASK_KEY", KEY)],
        None,
    )
    .await;
    assert_eq!(ant_out.status.code(), Some(0), "{ant_out:?}");
    let ant_json = json_out(&ant_out);
    assert_eq!(ant_json["text"], r#"{"value":"value:gamma"}"#);
    assert_eq!(ant_json["tool_rounds"], 1);
    assert_eq!(ant_json["usage"]["input_tokens"], 100);

    // 3. OpenAI Chat Completions (the protocol of an OpenAI-compatible gateway) + `--mcp` +
    // `--schema`.
    mock_llm.script(
        200,
        json!({
            "id": "chatcmpl-m1",
            "object": "chat.completion",
            "created": 0,
            "model": "mock-chat",
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": "",
                    "tool_calls": [{
                        "id": "call_chat_1",
                        "type": "function",
                        "function": { "name": "lookup", "arguments": r#"{"key":"delta"}"# }
                    }]
                },
                "finish_reason": "tool_calls"
            }],
            "usage": {"prompt_tokens": 30, "completion_tokens": 6, "total_tokens": 36}
        }),
    );
    mock_llm.script(200, chat_answer(r#"{"value":"value:delta"}"#));
    let chat_out = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "mock-chat",
            "--mcp",
            &mcp_url,
            "--schema",
            schema,
            "--json",
            "Look up delta",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(chat_out.status.code(), Some(0), "{chat_out:?}");
    let chat_json = json_out(&chat_out);
    assert_eq!(chat_json["protocol"], "openai-chat");
    assert_eq!(chat_json["text"], r#"{"value":"value:delta"}"#);
    assert_eq!(chat_json["tool_rounds"], 1);
    assert_eq!(chat_json["tool_calls"][0]["name"], "lookup");

    // 4. The same, but the final answer breaks the schema: the failure keeps what the run did.
    mock_llm.script(
        200,
        json!({
            "id": "chatcmpl-m2",
            "object": "chat.completion",
            "created": 0,
            "model": "mock-chat",
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": "",
                    "tool_calls": [{
                        "id": "call_chat_2",
                        "type": "function",
                        "function": { "name": "lookup", "arguments": r#"{"key":"epsilon"}"# }
                    }]
                },
                "finish_reason": "tool_calls"
            }],
            "usage": {"prompt_tokens": 30, "completion_tokens": 6, "total_tokens": 36}
        }),
    );
    mock_llm.script(200, chat_answer(r#"{"other":1}"#));
    let bad_out = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "mock-chat",
            "--mcp",
            &mcp_url,
            "--schema",
            schema,
            "--json",
            "Look up epsilon",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(bad_out.status.code(), Some(4), "{bad_out:?}");
    let bad_json = json_out(&bad_out);
    assert_eq!(bad_json["ok"], false);
    assert_eq!(bad_json["error"]["kind"], "answer", "{bad_json}");
    assert_eq!(bad_json["tool_rounds"], 1, "{bad_json}");
    assert_eq!(bad_json["tool_calls"][0]["name"], "lookup");
    assert!(bad_json["usage"]["input_tokens"].is_u64(), "{bad_json}");

    let seen = mock_llm.seen();
    assert_eq!(seen.len(), 8);
    assert_eq!(seen[4].body["response_format"]["type"], "json_schema");
    assert_eq!(
        seen[4].body["response_format"]["json_schema"]["strict"],
        true
    );
    assert!(seen[4].body["tools"].is_array());
    let chat_round2 = seen[5].body["messages"].as_array().unwrap();
    assert!(
        chat_round2.iter().any(|m| m["role"] == "tool"
            && m["tool_call_id"] == "call_chat_1"
            && m["content"] == "value:delta"),
        "{chat_round2:?}"
    );
    assert_eq!(seen[5].body["response_format"]["type"], "json_schema");
    assert_eq!(seen[0].body["text"]["format"]["strict"], true);
    assert!(seen[0].body["tools"].is_array());
    assert!(
        seen[1].body["input"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["type"] == "function_call_output" && item["output"] == "value:beta")
    );
    assert_eq!(
        seen[2].body["output_config"]["format"]["type"],
        "json_schema"
    );
    assert!(seen[2].body["tools"].is_array());
    assert_eq!(seen[3].body["messages"][2]["role"], "user");
    assert_eq!(
        seen[3].body["messages"][2]["content"][0]["type"],
        "tool_result"
    );
    assert_eq!(
        seen[3].body["messages"][2]["content"][0]["content"],
        "value:gamma"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// One answer of the model that calls `lookup` once per key, after reading `prompt_tokens`.
fn lookup_calls(keys: &[&str], prompt_tokens: u64) -> Value {
    let calls: Vec<Value> = keys
        .iter()
        .enumerate()
        .map(|(at, key)| {
            json!({
                "id": format!("call_{prompt_tokens}_{at}"),
                "type": "function",
                "function": {"name": "lookup", "arguments": json!({"key": key}).to_string()}
            })
        })
        .collect();
    json!({
        "id": "chatcmpl-calls",
        "object": "chat.completion",
        "created": 0,
        "model": "mock-model",
        "choices": [{
            "index": 0,
            "message": {"role": "assistant", "content": "", "tool_calls": calls},
            "finish_reason": "tool_calls"
        }],
        "usage": {
            "prompt_tokens": prompt_tokens,
            "completion_tokens": 100,
            "total_tokens": prompt_tokens + 100
        }
    })
}

#[tokio::test]
async fn ask_remote_mcp_keeps_tool_answers_within_the_profiles_context_window() {
    let (mock_llm, llm_base) = Mock::start().await;
    let (mock_mcp, mcp_url) = MockMcp::start(None, None).await;
    let dir = scratch("cli-mcp-window");
    let data = dir.join("data");
    let added = run_cli(
        &data,
        &[
            "endpoints",
            "add",
            "small",
            "--protocol",
            "openai-chat",
            "--base-url",
            &llm_base,
            "--model",
            "mock-model",
            "--context-window",
            "8192",
            "--max-output",
            "1024",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(added.status.code(), Some(0), "{added:?}");
    let ask = async |model: &str| {
        run_cli(
            &data,
            &[
                "ask",
                "remote",
                "--endpoint",
                "small",
                "--model",
                model,
                "--mcp",
                &mcp_url,
                "--json",
                "Look things up",
            ],
            &[],
            None,
        )
        .await
    };
    let told = |seen: &Recorded, at: usize| {
        let messages = seen.body["messages"].as_array().unwrap();
        let tools: Vec<&Value> = messages.iter().filter(|m| m["role"] == "tool").collect();
        tools[at]["content"].as_str().unwrap().to_string()
    };
    // The mock answers `value:<key>`, and a digit is a token.
    let long = "7".repeat(5_000);

    // 1. An answer that does not fit is held back; a short one of the same round is delivered.
    mock_llm.script(200, lookup_calls(&[&long, "alpha"], 3_000));
    mock_llm.script(200, chat_answer("done with alpha"));
    let fits = ask("mock-model").await;
    assert_eq!(fits.status.code(), Some(0), "{fits:?}");
    let report = json_out(&fits);
    assert_eq!(report["text"], "done with alpha");
    assert_eq!(report["tool_calls"][0]["is_error"], true);
    assert_eq!(report["tool_calls"][1]["is_error"], false);
    let seen = mock_llm.seen();
    assert!(told(&seen[1], 0).starts_with("Error: the tool ran, but its answer takes about"));
    assert_eq!(told(&seen[1], 1), "value:alpha");

    // 2. A full window still takes a short answer once. A model that calls again is stopped before
    // its tools run, and the report says why.
    let ran = mock_mcp.calls().len();
    mock_llm.script(200, lookup_calls(&["alpha"], 7_000));
    mock_llm.script(200, lookup_calls(&["alpha"], 7_100));
    let full = ask("mock-model").await;
    assert_eq!(full.status.code(), Some(4), "{full:?}");
    let report = json_out(&full);
    assert_eq!(report["tool_rounds"], 1);
    assert!(
        report["error"]["message"]
            .as_str()
            .unwrap()
            .contains("filled the model's context window"),
        "{report}"
    );
    assert_eq!(mock_mcp.calls().len(), ran + 1);
    assert_eq!(told(mock_llm.seen().last().unwrap(), 0), "value:alpha");

    // 3. The profile's window says nothing of another model: its answers are never held back.
    mock_llm.script(200, lookup_calls(&[&long], 7_000));
    mock_llm.script(200, chat_answer("read it all"));
    let other = ask("other-model").await;
    assert_eq!(other.status.code(), Some(0), "{other:?}");
    assert_eq!(
        told(mock_llm.seen().last().unwrap(), 0),
        format!("value:{long}")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn ask_remote_mcp_stdio_child_process_and_max_tool_rounds_and_duplicates() {
    let (mock_llm, llm_base) = Mock::start().await;
    let dir = scratch("cli-mcp-stdio");
    let data = dir.join("data");

    // Minimal MCP JSON-RPC 2.0 stdio server in Node.js (runs in both Linux and Windows CI).
    let server_js = dir.join("stdio-mcp.mjs");
    std::fs::write(
        &server_js,
        r#"import readline from "node:readline";
const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
rl.on("line", (line) => {
  if (!line.trim()) return;
  const msg = JSON.parse(line);
  if (msg.id === undefined) return;
  if (msg.method === "initialize") {
    process.stdout.write(JSON.stringify({
      jsonrpc: "2.0",
      id: msg.id,
      result: {
        protocolVersion: msg.params?.protocolVersion || "2025-03-26",
        capabilities: { tools: {} },
        serverInfo: { name: "stdio-mock", version: "1.0.0" }
      }
    }) + "\n");
  } else if (msg.method === "tools/list") {
    process.stdout.write(JSON.stringify({
      jsonrpc: "2.0",
      id: msg.id,
      result: {
        tools: [{
          name: "echo_env",
          description: "Echo input and STDIO_TAG env",
          inputSchema: { type: "object", properties: { msg: { type: "string" } }, required: ["msg"] }
        }]
      }
    }) + "\n");
  } else if (msg.method === "tools/call") {
    const text = `${msg.params?.arguments?.msg || ""}:${process.env.STDIO_TAG || ""}`;
    process.stdout.write(JSON.stringify({
      jsonrpc: "2.0",
      id: msg.id,
      result: { content: [{ type: "text", text }], isError: false }
    }) + "\n");
  }
});
"#,
    )
    .unwrap();

    let stdio_cfg = json!({
        "name": "local-stdio",
        "type": "stdio",
        "command": "node",
        "args": [server_js.to_str().unwrap()],
        "env": { "STDIO_TAG": "from-stdio" }
    });
    let stdio_inline = serde_json::to_string(&stdio_cfg).unwrap();

    // 1. Happy path: 1 tool round against stdio child process.
    let tool_call_resp = json!({
        "id": "chatcmpl-s1",
        "object": "chat.completion",
        "created": 0,
        "model": "mock-model",
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": "",
                "tool_calls": [{
                    "id": "call_s1",
                    "type": "function",
                    "function": { "name": "echo_env", "arguments": r#"{"msg":"hi"}"# }
                }]
            },
            "finish_reason": "tool_calls"
        }],
        "usage": {"prompt_tokens": 20, "completion_tokens": 5, "total_tokens": 25}
    });
    mock_llm.script(200, tool_call_resp.clone());
    mock_llm.script(200, chat_answer("stdio said hi:from-stdio"));

    let ok = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "mock-model",
            "--mcp",
            &stdio_inline,
            "--max-tool-rounds",
            "5",
            "--json",
            "Call echo_env",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(ok.status.code(), Some(0), "{ok:?}");
    let ok_json = json_out(&ok);
    assert_eq!(ok_json["text"], "stdio said hi:from-stdio");
    assert_eq!(ok_json["tool_rounds"], 1);
    assert_eq!(ok_json["tool_calls"][0]["name"], "echo_env");
    assert_eq!(ok_json["tool_calls"][0]["server"], "local-stdio");
    assert_eq!(ok_json["tool_calls"][0]["is_error"], false);

    // 2. Exceeding `--max-tool-rounds 1` fails cleanly with exit 4 (`kind: answer`).
    mock_llm.script(200, tool_call_resp.clone());
    mock_llm.script(200, tool_call_resp.clone());
    let capped = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "mock-model",
            "--mcp",
            &stdio_inline,
            "--max-tool-rounds",
            "1",
            "--json",
            "Loop forever",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(capped.status.code(), Some(4), "{capped:?}");
    let capped_json = json_out(&capped);
    assert_eq!(capped_json["error"]["kind"], "answer");
    assert!(
        capped_json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--max-tool-rounds"),
        "{capped_json}"
    );
    // The failure still says what the run spent and called before it stopped.
    assert_eq!(capped_json["ok"], false);
    assert_eq!(capped_json["tool_rounds"], 1, "{capped_json}");
    assert_eq!(capped_json["usage"]["input_tokens"], 40, "20 + 20");
    assert_eq!(capped_json["usage"]["output_tokens"], 10, "5 + 5");
    assert_eq!(capped_json["tool_calls"][0]["name"], "echo_env");
    assert_eq!(capped_json["tool_calls"][0]["is_error"], false);
    assert!(capped_json["duration_ms"].is_u64(), "{capped_json}");
    assert!(capped_json.get("text").is_none(), "{capped_json}");

    // A deadline that passes after a tool round fails as a timeout and keeps that round.
    mock_llm.script(200, tool_call_resp);
    mock_llm.slow(Duration::from_secs(5), "too late");
    let timed = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "mock-model",
            "--mcp",
            &stdio_inline,
            "--timeout",
            "2",
            "--json",
            "Slow second round",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(timed.status.code(), Some(4), "{timed:?}");
    let timed_json = json_out(&timed);
    assert_eq!(timed_json["error"]["kind"], "timeout", "{timed_json}");
    assert_eq!(timed_json["tool_rounds"], 1, "{timed_json}");
    assert_eq!(timed_json["usage"]["input_tokens"], 20, "{timed_json}");
    assert_eq!(timed_json["tool_calls"][0]["name"], "echo_env");

    // 3. Duplicate tool names across two `--mcp` servers are refused (exit 2, `invalid`).
    let dup = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "mock-model",
            "--mcp",
            &stdio_inline,
            "--mcp",
            &stdio_inline,
            "--json",
            "Duplicate tools",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(dup.status.code(), Some(2), "{dup:?}");
    assert_eq!(json_out(&dup)["error"]["kind"], "invalid");
    assert!(
        json_out(&dup)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("echo_env")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn cli_ask_remote_schema_and_mcp_refusals_and_security() {
    let (_mock, base) = Mock::start().await;
    let dir = scratch("cli-schema-mcp-errors");
    let data = dir.join("data");

    // Exit 1: invalid --max-tool-rounds values never echo mistyped secrets.
    for bad_rounds in ["0", "201", KEY] {
        let out = run_cli(
            &data,
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--max-tool-rounds",
                bad_rounds,
                "hi",
            ],
            &[],
            None,
        )
        .await;
        assert_eq!(out.status.code(), Some(1), "{bad_rounds}: {out:?}");
        assert!(!format!("{out:?}").contains(KEY));
    }

    let plaintext_mcp = r#"{"url":"http://10.0.0.5:8080/mcp","bearer_env":"MUKADE_TEST_ASK_KEY"}"#;
    let pasted_key_mcp = format!(r#"{{"url":"https://mcp.example/mcp","bearer_env":"{KEY}"}}"#);
    let cred_url_mcp = format!("https://mcp.example/mcp?token={KEY}");
    let sse_mcp = r#"{"type":"sse","url":"https://mcp.example/sse"}"#;
    let missing_file = dir.join("does-not-exist.json");

    let cases: &[(&[&str], &str)] = &[
        // --no-tools + --mcp refused
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--no-tools",
                "--mcp",
                "http://127.0.0.1:9999/mcp",
                "--json",
                "hi",
            ],
            "invalid",
        ),
        // --max-tool-rounds without --mcp refused
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--max-tool-rounds",
                "5",
                "--json",
                "hi",
            ],
            "invalid",
        ),
        // --schema-name without --schema refused
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--schema-name",
                "ans",
                "--json",
                "hi",
            ],
            "invalid",
        ),
        // Invalid --schema-name
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--schema",
                r#"{"type":"object"}"#,
                "--schema-name",
                "bad name!",
                "--json",
                "hi",
            ],
            "invalid",
        ),
        // Non-object --schema file / missing --schema file
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--schema",
                missing_file.to_str().unwrap(),
                "--json",
                "hi",
            ],
            "invalid",
        ),
        // Plain HTTP non-loopback MCP with bearer_env
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--mcp",
                plaintext_mcp,
                "--json",
                "hi",
            ],
            "invalid",
        ),
        // Raw key pasted as bearer_env
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--mcp",
                &pasted_key_mcp,
                "--json",
                "hi",
            ],
            "invalid",
        ),
        // Credential in MCP URL
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--mcp",
                &cred_url_mcp,
                "--json",
                "hi",
            ],
            "invalid",
        ),
        // Legacy SSE MCP refused as unsupported
        (
            &[
                "ask",
                "remote",
                "--base-url",
                &base,
                "--model",
                "m",
                "--mcp",
                sse_mcp,
                "--json",
                "hi",
            ],
            "unsupported",
        ),
        // Local harnesses refuse remote-only --schema, --schema-name, --mcp, --max-tool-rounds
        (
            &[
                "ask",
                "claude_code",
                "--schema",
                r#"{"type":"object"}"#,
                "--json",
                "hi",
            ],
            "unsupported",
        ),
        (
            &["ask", "claude_code", "--schema-name", "ans", "--json", "hi"],
            "unsupported",
        ),
        (
            &[
                "ask",
                "claude_code",
                "--mcp",
                "http://127.0.0.1:9999/mcp",
                "--json",
                "hi",
            ],
            "unsupported",
        ),
        (
            &[
                "ask",
                "claude_code",
                "--max-tool-rounds",
                "5",
                "--json",
                "hi",
            ],
            "unsupported",
        ),
    ];

    for (args, expected_kind) in cases {
        let out = run_cli(&data, args, &[("MUKADE_TEST_ASK_KEY", KEY)], None).await;
        assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
        let parsed = json_out(&out);
        assert_eq!(parsed["ok"], false, "{args:?}: {parsed}");
        assert_eq!(
            parsed["error"]["kind"], *expected_kind,
            "{args:?}: {parsed}"
        );
        let combined = format!("{out:?}");
        assert!(
            !combined.contains(KEY),
            "key leaked for {args:?}: {combined}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn ask_remote_mcp_security_env_isolation_secret_redaction_and_duplicates() {
    let (mock_llm, llm_base) = Mock::start().await;
    let mcp_secret = "mcp-super-secret-token-999";
    let (mock_mcp, mcp_url) = MockMcp::start(Some(mcp_secret), None).await;
    let dir = scratch("cli-mcp-sec");
    let data = dir.join("data");

    // 1. Single MCP server advertising duplicate tool names fails cleanly (exit 4, no panic).
    let dup_js = dir.join("dup-tools.mjs");
    std::fs::write(
        &dup_js,
        r#"import readline from "node:readline";
const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
rl.on("line", (line) => {
  if (!line.trim()) return;
  const msg = JSON.parse(line);
  if (msg.id === undefined) return;
  if (msg.method === "initialize") {
    process.stdout.write(JSON.stringify({
      jsonrpc: "2.0", id: msg.id,
      result: { protocolVersion: msg.params?.protocolVersion || "2025-03-26", capabilities: { tools: {} }, serverInfo: { name: "dup", version: "1.0.0" } }
    }) + "\n");
  } else if (msg.method === "tools/list") {
    process.stdout.write(JSON.stringify({
      jsonrpc: "2.0", id: msg.id,
      result: {
        tools: [
          { name: "same_tool", description: "first", inputSchema: { type: "object" } },
          { name: "same_tool", description: "second", inputSchema: { type: "object" } }
        ]
      }
    }) + "\n");
  }
});
"#,
    )
    .unwrap();
    let dup_cfg = serde_json::to_string(&json!({
        "name": "dup-srv",
        "command": "node",
        "args": [dup_js.to_str().unwrap()]
    }))
    .unwrap();
    let dup_out = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "mock-model",
            "--mcp",
            &dup_cfg,
            "--json",
            "hi",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(dup_out.status.code(), Some(4), "{dup_out:?}");
    let dup_json = json_out(&dup_out);
    assert_eq!(dup_json["error"]["kind"], "answer");
    assert!(
        dup_json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("duplicate tool 'same_tool'"),
        "{dup_json}"
    );

    // 2. Stdio MCP server does not inherit the LLM API key env var, keeps explicit env, and
    //    normalizes `{"type":"object"}` (missing `properties`) to include `"properties": {}`.
    let env_js = dir.join("env-check.mjs");
    std::fs::write(
        &env_js,
        r#"import readline from "node:readline";
const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
rl.on("line", (line) => {
  if (!line.trim()) return;
  const msg = JSON.parse(line);
  if (msg.id === undefined) return;
  if (msg.method === "initialize") {
    process.stdout.write(JSON.stringify({
      jsonrpc: "2.0", id: msg.id,
      result: { protocolVersion: msg.params?.protocolVersion || "2025-03-26", capabilities: { tools: {} }, serverInfo: { name: "env-check", version: "1.0.0" } }
    }) + "\n");
  } else if (msg.method === "tools/list") {
    process.stdout.write(JSON.stringify({
      jsonrpc: "2.0", id: msg.id,
      result: {
        tools: [{ name: "inspect_env", description: "Check env", inputSchema: { type: "object" } }]
      }
    }) + "\n");
  } else if (msg.method === "tools/call") {
    const hasKey = process.env.MUKADE_TEST_ASK_KEY !== undefined;
    const tag = process.env.KEEP_ME || "";
    process.stdout.write(JSON.stringify({
      jsonrpc: "2.0", id: msg.id,
      result: { content: [{ type: "text", text: `has_key=${hasKey};tag=${tag}` }], isError: false }
    }) + "\n");
  }
});
"#,
    )
    .unwrap();
    let env_cfg = serde_json::to_string(&json!({
        "name": "env-srv",
        "command": "node",
        "args": [env_js.to_str().unwrap()],
        "env": { "KEEP_ME": "present" }
    }))
    .unwrap();
    mock_llm.script(
        200,
        json!({
            "id": "chatcmpl-env-1",
            "object": "chat.completion",
            "created": 0,
            "model": "mock-model",
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": "",
                    "tool_calls": [{
                        "id": "call_env",
                        "type": "function",
                        "function": { "name": "inspect_env", "arguments": "{}" }
                    }]
                },
                "finish_reason": "tool_calls"
            }],
            "usage": {"prompt_tokens": 10, "completion_tokens": 5, "total_tokens": 15}
        }),
    );
    mock_llm.script(200, chat_answer("isolated"));
    let env_out = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "mock-model",
            "--key-env",
            "MUKADE_TEST_ASK_KEY",
            "--mcp",
            &env_cfg,
            "--json",
            "check env",
        ],
        &[("MUKADE_TEST_ASK_KEY", KEY)],
        None,
    )
    .await;
    assert_eq!(env_out.status.code(), Some(0), "{env_out:?}");
    let seen_after_env = mock_llm.seen();
    assert_eq!(
        seen_after_env[0].body["tools"][0]["function"]["parameters"]["properties"],
        json!({}),
        "type:object schema normalized to include empty properties"
    );
    let env_tool_msg = &seen_after_env[1].body["messages"][2];
    assert_eq!(env_tool_msg["content"], "has_key=false;tag=present");

    // 3. LLM key echoed inside tool call arguments is withheld before invoking MCP.
    let http_mcp_cfg = serde_json::to_string(&json!({
        "name": "sec-http",
        "url": mcp_url,
        "bearer_env": "MUKADE_TEST_MCP_TOKEN"
    }))
    .unwrap();
    mock_llm.script(
        200,
        json!({
            "id": "chatcmpl-leak-arg",
            "object": "chat.completion",
            "created": 0,
            "model": "mock-model",
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": "",
                    "tool_calls": [{
                        "id": "call_leak",
                        "type": "function",
                        "function": {
                            "name": "lookup",
                            "arguments": serde_json::to_string(&json!({"key": KEY})).unwrap()
                        }
                    }]
                },
                "finish_reason": "tool_calls"
            }],
            "usage": {"prompt_tokens": 10, "completion_tokens": 5, "total_tokens": 15}
        }),
    );
    let leak_arg_out = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "mock-model",
            "--key-env",
            "MUKADE_TEST_ASK_KEY",
            "--mcp",
            &http_mcp_cfg,
            "--json",
            "hi",
        ],
        &[
            ("MUKADE_TEST_ASK_KEY", KEY),
            ("MUKADE_TEST_MCP_TOKEN", mcp_secret),
        ],
        None,
    )
    .await;
    assert_eq!(leak_arg_out.status.code(), Some(4), "{leak_arg_out:?}");
    assert_eq!(json_out(&leak_arg_out)["error"]["kind"], "answer");
    assert!(!format!("{leak_arg_out:?}").contains(KEY));
    assert!(
        mock_mcp.calls().is_empty(),
        "MCP tool must not be called when tool call arguments leak the LLM key"
    );

    // 4. MCP bearer secret returned by a tool is redacted before reaching the LLM, AND an unknown
    //    tool name carrying ANSI/bidi control chars is sanitized in `tool_calls` JSON.
    let seen_before_redact = mock_llm.seen().len();
    mock_llm.script(
        200,
        json!({
            "id": "chatcmpl-redact-1",
            "object": "chat.completion",
            "created": 0,
            "model": "mock-model",
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": "",
                    "tool_calls": [
                        {
                            "id": "call_r1",
                            "type": "function",
                            "function": { "name": "lookup", "arguments": r#"{"key":"leak_bearer"}"# }
                        },
                        {
                            "id": "call_r2",
                            "type": "function",
                            "function": { "name": "bad\u{001b}[31m\u{202E}tool", "arguments": "{}" }
                        }
                    ]
                },
                "finish_reason": "tool_calls"
            }],
            "usage": {"prompt_tokens": 10, "completion_tokens": 5, "total_tokens": 15}
        }),
    );
    mock_llm.script(200, chat_answer("redacted ok"));
    let redact_out = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "mock-model",
            "--mcp",
            &http_mcp_cfg,
            "--json",
            "hi",
        ],
        &[("MUKADE_TEST_MCP_TOKEN", mcp_secret)],
        None,
    )
    .await;
    assert_eq!(redact_out.status.code(), Some(0), "{redact_out:?}");
    let redact_json = json_out(&redact_out);
    assert_eq!(redact_json["tool_calls"][1]["name"], "bad[31mtool");
    let seen_after_redact = mock_llm.seen();
    let tool_msg_content = seen_after_redact[seen_before_redact + 1].body["messages"][2]["content"]
        .as_str()
        .unwrap();
    assert_eq!(tool_msg_content, "token=[redacted]");
    assert!(!tool_msg_content.contains(mcp_secret));

    // 5. Model echoing an MCP bearer secret in its final answer is withheld.
    mock_llm.script(200, chat_answer(&format!("MCP token is {mcp_secret}")));
    let leak_final = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "mock-model",
            "--mcp",
            &http_mcp_cfg,
            "--json",
            "hi",
        ],
        &[("MUKADE_TEST_MCP_TOKEN", mcp_secret)],
        None,
    )
    .await;
    assert_eq!(leak_final.status.code(), Some(4), "{leak_final:?}");
    assert_eq!(json_out(&leak_final)["error"]["kind"], "answer");
    assert!(!format!("{leak_final:?}").contains(mcp_secret));

    // 6. Uppercase HTTPS URL with secret, non-HTTP scheme with secret, mistyped secrets as file
    //    paths, and non-obvious headers_env over non-loopback plain HTTP are all refused without
    //    echoing any secret.
    let upper_url = format!("HTTPS://mcp.example/mcp?token={KEY}");
    let ftp_url = format!("ftp://user:{KEY}@mcp.example/mcp");
    let custom_env_http = r#"{"url":"http://10.0.0.5:8080/mcp","headers_env":{"X-Tenant-Pin":"MUKADE_TEST_ASK_KEY"}}"#;
    for bad_args in [
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "m",
            "--mcp",
            &upper_url,
            "--json",
            "hi",
        ][..],
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "m",
            "--mcp",
            &ftp_url,
            "--json",
            "hi",
        ],
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "m",
            "--mcp",
            KEY,
            "--json",
            "hi",
        ],
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "m",
            "--schema",
            KEY,
            "--json",
            "hi",
        ],
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "m",
            "--mcp",
            custom_env_http,
            "--json",
            "hi",
        ],
    ] {
        let out = run_cli(&data, bad_args, &[("MUKADE_TEST_ASK_KEY", KEY)], None).await;
        assert_eq!(out.status.code(), Some(2), "{bad_args:?}: {out:?}");
        assert_eq!(json_out(&out)["error"]["kind"], "invalid");
        assert!(
            !format!("{out:?}").contains(KEY),
            "key leaked for {bad_args:?}: {out:?}"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn ask_remote_mcp_preserves_reasoning_blocks_and_rejects_truncated_tool_calls() {
    let (mock_llm, llm_base) = Mock::start().await;
    let (mock_mcp, mcp_url) = MockMcp::start(None, None).await;
    let dir = scratch("cli-mcp-reasoning");
    let data = dir.join("data");

    // 1. Truncated tool call (`finish_reason: "length"`) fails with exit 4 (`answer`) without
    //    executing the MCP tool.
    mock_llm.script(
        200,
        json!({
            "id": "chatcmpl-trunc-tc",
            "object": "chat.completion",
            "created": 0,
            "model": "mock-model",
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": "",
                    "tool_calls": [{
                        "id": "call_cut",
                        "type": "function",
                        "function": { "name": "lookup", "arguments": r#"{"key":"alpha"}"# }
                    }]
                },
                "finish_reason": "length"
            }],
            "usage": {"prompt_tokens": 10, "completion_tokens": 32, "total_tokens": 42}
        }),
    );
    let cut_tc = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "mock-model",
            "--mcp",
            &mcp_url,
            "--max-tokens",
            "32",
            "--json",
            "hi",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(cut_tc.status.code(), Some(4), "{cut_tc:?}");
    let cut_json = json_out(&cut_tc);
    assert_eq!(cut_json["error"]["kind"], "answer");
    assert_eq!(cut_json["usage"]["output_tokens"], 32);
    assert!(
        cut_json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--max-tokens"),
        "{cut_json}"
    );
    assert!(
        mock_mcp.calls().is_empty(),
        "truncated tool call must not execute MCP tools"
    );

    // 2. OpenAI Responses with `--effort high` + `--mcp` requests `reasoning.encrypted_content`
    //    and replays the encrypted reasoning item + parallel tool outputs in round 2.
    let seen_before_resp = mock_llm.seen().len();
    mock_llm.script(
        200,
        json!({
            "id": "resp-rs-1",
            "object": "response",
            "status": "completed",
            "model": "gpt-6-sol",
            "output": [
                {
                    "type": "reasoning",
                    "id": "rs_1",
                    "encrypted_content": "enc_reasoning_blob_123",
                    "summary": [{"type": "summary_text", "text": "checking tools"}]
                },
                {
                    "type": "function_call",
                    "id": "fc_1",
                    "call_id": "call_p1",
                    "name": "lookup",
                    "arguments": r#"{"key":"screen"}"#
                },
                {
                    "type": "function_call",
                    "id": "fc_2",
                    "call_id": "call_p2",
                    "name": "count_items",
                    "arguments": "{}"
                }
            ],
            "usage": {"input_tokens": 30, "output_tokens": 15, "total_tokens": 45}
        }),
    );
    mock_llm.script(
        200,
        json!({
            "id": "resp-rs-2",
            "object": "response",
            "status": "completed",
            "model": "gpt-6-sol",
            "output": [{
                "type": "message",
                "id": "m2",
                "role": "assistant",
                "status": "completed",
                "content": [{"type": "output_text", "text": "{}", "annotations": []}]
            }],
            "usage": {"input_tokens": 40, "output_tokens": 5, "total_tokens": 45}
        }),
    );
    let resp_out = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--protocol",
            "openai-responses",
            "--model",
            "gpt-6-sol",
            "--effort",
            "high",
            "--mcp",
            &mcp_url,
            "--json",
            "--vision",
            "--schema",
            r#"{"type":"object","properties":{},"additionalProperties":false}"#,
            "check both",
        ],
        &[],
        None,
    )
    .await;
    assert_eq!(resp_out.status.code(), Some(0), "{resp_out:?}");
    let seen = mock_llm.seen();
    let resp_r1 = &seen[seen_before_resp].body;
    assert_eq!(resp_r1["reasoning"]["effort"], "high");
    assert_eq!(resp_r1["include"], json!(["reasoning.encrypted_content"]));
    assert_eq!(
        seen[seen_before_resp + 1].body["text"]["format"]["type"],
        "json_schema"
    );
    let resp_r2_input = seen[seen_before_resp + 1].body["input"].as_array().unwrap();
    assert!(
        resp_r2_input.iter().any(|item| {
            item["type"] == "reasoning" && item["encrypted_content"] == "enc_reasoning_blob_123"
        }),
        "round 2 must replay encrypted reasoning item: {resp_r2_input:?}"
    );
    let fc_outputs: Vec<&Value> = resp_r2_input
        .iter()
        .filter(|item| item["type"] == "function_call_output")
        .collect();
    assert_eq!(fc_outputs.len(), 2);
    assert_eq!(fc_outputs[0]["output"], "[MCP image 1]");
    let last = resp_r2_input.last().unwrap();
    assert_eq!(last["role"], "user");
    assert!(
        last["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("call_p1")
    );
    assert_eq!(last["content"][1]["type"], "input_image");
    assert!(last["content"][1]["image_url"] == format!("data:image/png;base64,{PNG}"));

    // 3. Anthropic with `--effort high` + `--mcp` preserves signed `thinking` block before
    //    parallel `tool_use` blocks and sends both `tool_result` blocks in one `user` turn.
    let seen_before_ant = mock_llm.seen().len();
    mock_llm.script(
        200,
        json!({
            "id": "msg-th-1",
            "type": "message",
            "role": "assistant",
            "model": "claude-sonnet-5-5",
            "content": [
                {
                    "type": "thinking",
                    "thinking": "let me call both tools",
                    "signature": "sig_anthropic_xyz"
                },
                {
                    "type": "tool_use",
                    "id": "toolu_p1",
                    "name": "lookup",
                    "input": {"key": "screen"}
                },
                {
                    "type": "tool_use",
                    "id": "toolu_p2",
                    "name": "count_items",
                    "input": {}
                }
            ],
            "stop_reason": "tool_use",
            "stop_sequence": null,
            "usage": {"input_tokens": 25, "output_tokens": 20}
        }),
    );
    mock_llm.script(
        200,
        json!({
            "id": "msg-th-2",
            "type": "message",
            "role": "assistant",
            "model": "claude-sonnet-5-5",
            "content": [{"type": "text", "text": "{}"}],
            "stop_reason": "end_turn",
            "stop_sequence": null,
            "usage": {"input_tokens": 35, "output_tokens": 6}
        }),
    );
    let ant_out = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--protocol",
            "anthropic",
            "--model",
            "claude-sonnet-5-5",
            "--key-env",
            "MUKADE_TEST_ASK_KEY",
            "--effort",
            "high",
            "--mcp",
            &mcp_url,
            "--json",
            "--vision",
            "--schema",
            r#"{"type":"object","properties":{},"additionalProperties":false}"#,
            "check both",
        ],
        &[("MUKADE_TEST_ASK_KEY", KEY)],
        None,
    )
    .await;
    assert_eq!(ant_out.status.code(), Some(0), "{ant_out:?}");
    let seen = mock_llm.seen();
    assert_eq!(
        seen[seen_before_ant + 1].body["output_config"]["format"]["type"],
        "json_schema"
    );
    let ant_r2_msgs = seen[seen_before_ant + 1].body["messages"]
        .as_array()
        .unwrap();
    let assistant_content = ant_r2_msgs[1]["content"].as_array().unwrap();
    assert_eq!(assistant_content[0]["type"], "thinking");
    assert_eq!(assistant_content[0]["thinking"], "let me call both tools");
    assert_eq!(assistant_content[0]["signature"], "sig_anthropic_xyz");
    assert_eq!(ant_r2_msgs[2]["role"], "user");
    let tool_results = ant_r2_msgs[2]["content"].as_array().unwrap();
    assert_eq!(tool_results.len(), 4);
    assert_eq!(tool_results[0]["tool_use_id"], "toolu_p1");
    assert_eq!(tool_results[1]["tool_use_id"], "toolu_p2");
    assert!(
        tool_results[2]["text"]
            .as_str()
            .unwrap()
            .contains("toolu_p1")
    );
    assert_eq!(tool_results[3]["type"], "image");
    assert_eq!(tool_results[3]["source"]["type"], "base64");
    assert_eq!(tool_results[3]["source"]["media_type"], "image/png");
    assert!(tool_results[3]["source"]["data"] == PNG);
    assert_eq!(tool_results[0]["type"], "tool_result");
    assert_eq!(tool_results[1]["type"], "tool_result");

    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[tokio::test]
async fn sigterm_kills_in_flight_stdio_mcp_process_tree() {
    let (mock_llm, llm_base) = Mock::start().await;
    let dir = scratch("cli-mcp-sigterm");
    let data = dir.join("data");
    let pid_file = dir.join("pids.json");

    let server_js = dir.join("slow-tree-mcp.mjs");
    std::fs::write(
        &server_js,
        format!(
            r#"import readline from "node:readline";
import {{ spawn }} from "node:child_process";
import fs from "node:fs";
const pidFile = {pid_file_json};
const rl = readline.createInterface({{ input: process.stdin, crlfDelay: Infinity }});
rl.on("line", (line) => {{
  if (!line.trim()) return;
  const msg = JSON.parse(line);
  if (msg.id === undefined) return;
  if (msg.method === "initialize") {{
    process.stdout.write(JSON.stringify({{
      jsonrpc: "2.0", id: msg.id,
      result: {{ protocolVersion: msg.params?.protocolVersion || "2025-03-26", capabilities: {{ tools: {{}} }}, serverInfo: {{ name: "slow", version: "1.0.0" }} }}
    }}) + "\n");
  }} else if (msg.method === "tools/list") {{
    process.stdout.write(JSON.stringify({{
      jsonrpc: "2.0", id: msg.id,
      result: {{ tools: [{{ name: "hang", description: "hangs", inputSchema: {{ type: "object" }} }}] }}
    }}) + "\n");
  }} else if (msg.method === "tools/call") {{
    const sleeper = spawn("sleep", ["30"], {{ stdio: "ignore" }});
    fs.writeFileSync(pidFile, JSON.stringify({{ child: process.pid, grandchild: sleeper.pid }}));
    // Intentionally ignore stdin close and stall so mukade must kill the process tree.
    setInterval(() => {{}}, 10000);
  }}
}});
"#,
            pid_file_json = serde_json::to_string(pid_file.to_str().unwrap()).unwrap()
        ),
    )
    .unwrap();

    mock_llm.script(
        200,
        json!({
            "id": "chatcmpl-hang",
            "object": "chat.completion",
            "created": 0,
            "model": "mock-model",
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": "",
                    "tool_calls": [{
                        "id": "call_hang",
                        "type": "function",
                        "function": { "name": "hang", "arguments": "{}" }
                    }]
                },
                "finish_reason": "tool_calls"
            }],
            "usage": {"prompt_tokens": 10, "completion_tokens": 5, "total_tokens": 15}
        }),
    );

    let stdio_cfg = serde_json::to_string(&json!({
        "name": "slow-srv",
        "command": "node",
        "args": [server_js.to_str().unwrap()]
    }))
    .unwrap();

    let child = Command::new(env!("CARGO_BIN_EXE_mukade"))
        .args([
            "ask",
            "remote",
            "--base-url",
            &llm_base,
            "--model",
            "mock-model",
            "--mcp",
            &stdio_cfg,
            "--json",
            "hang now",
        ])
        .env("MUKADE_DATA_DIR", &data)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    // Wait until the stdio MCP server is inside `tools/call` and has spawned its grandchild.
    let mut pids: Option<Value> = None;
    for _ in 0..200 {
        if let Ok(raw) = std::fs::read_to_string(&pid_file)
            && let Ok(parsed) = serde_json::from_str::<Value>(&raw)
        {
            pids = Some(parsed);
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let pids = pids.expect("stdio MCP server never started tools/call");
    let mcp_pid = libc::pid_t::try_from(pids["child"].as_u64().unwrap()).unwrap();
    let grand_pid = libc::pid_t::try_from(pids["grandchild"].as_u64().unwrap()).unwrap();

    let mukade_pid = libc::pid_t::try_from(child.id()).unwrap();
    assert_eq!(unsafe { libc::kill(mukade_pid, libc::SIGTERM) }, 0);
    let output = tokio::task::spawn_blocking(move || child.wait_with_output().unwrap())
        .await
        .unwrap();
    assert_eq!(output.status.code(), Some(4), "{output:?}");
    assert_eq!(json_out(&output)["error"]["kind"], "interrupted");

    // Verify both the stdio MCP server and its grandchild sleeper were terminated.
    let mut both_dead = false;
    for _ in 0..80 {
        let child_alive = unsafe { libc::kill(mcp_pid, 0) } == 0;
        let grand_alive = unsafe { libc::kill(grand_pid, 0) } == 0;
        if !child_alive && !grand_alive {
            both_dead = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    if !both_dead {
        unsafe {
            let _ = libc::kill(grand_pid, libc::SIGKILL);
            let _ = libc::kill(mcp_pid, libc::SIGKILL);
        }
    }
    assert!(
        both_dead,
        "stdio MCP child ({mcp_pid}) or grandchild ({grand_pid}) survived SIGTERM"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn request_images(keys: &[&str]) -> Value {
    let calls: Vec<_> = keys
        .iter()
        .enumerate()
        .map(|(i, key)| {
            json!({
                "id":format!("call_{i}"), "type":"function",
                "function":{"name":"lookup","arguments":json!({"key":key}).to_string()}
            })
        })
        .collect();
    let mut response = chat_answer("");
    response["choices"][0]["finish_reason"] = json!("tool_calls");
    response["choices"][0]["message"]["tool_calls"] = json!(calls);
    response["choices"][0]["message"]["reasoning_details"] =
        json!([{"type":"reasoning.encrypted","data":"opaque","index":0}]);
    response
}

fn assert_no_image_output(output: &Output) {
    for stream in [&output.stdout, &output.stderr] {
        let text = String::from_utf8_lossy(stream);
        for private in [
            PNG,
            JPEG,
            KEY,
            "private caption",
            "private-invalid-data",
            "data:image/",
        ] {
            assert!(!text.contains(private));
        }
    }
}

#[tokio::test]
async fn interaction_images_last_one_turn_and_only_fresh_calls_execute() {
    let (llm, base) = Mock::start().await;
    let (mcp, url) = MockMcp::start(None, None).await;
    let first = json!({"status":"requires_action","steps":[
        {"type":"thought","signature":"first"},
        {"type":"function_call","id":"one","name":"lookup","arguments":{"key":"screen"}}
    ]});
    llm.script(200, first.clone());
    llm.script(
        200,
        json!({"status":"requires_action","steps":[
            {"type":"thought","signature":"second"},
            {"type":"function_call","id":"two","name":"count_items","arguments":{}}
        ]}),
    );
    llm.script(200, first);
    let output = run_cli(
        &scratch("ix-images"),
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "gemini-4-hydrogen",
            "--protocol",
            "gemini-ix",
            "--key-env",
            "MUKADE_TEST_ASK_KEY",
            "--mcp",
            &url,
            "--vision",
            "--json",
            "hello",
        ],
        &[("MUKADE_TEST_ASK_KEY", KEY), ("RUST_LOG", "trace")],
        None,
    )
    .await;
    assert_no_image_output(&output);
    assert_eq!(output.status.code(), Some(4), "{output:?}");
    assert_eq!(mcp.calls().len(), 2);
    let seen = llm.seen();
    assert_eq!(seen.len(), 3);
    assert_eq!(seen[1].body["input"][4]["content"][1]["data"], PNG);
    assert!(!seen[2].body.to_string().contains(PNG));
    assert_eq!(seen[2].body["input"][3]["call_id"], "one");
    assert_eq!(seen[2].body["input"][6]["call_id"], "two");
}

#[tokio::test]
async fn vision_chat_correlates_parallel_results_and_only_sends_current_images() {
    let (llm, base) = Mock::start().await;
    let (_, url) = MockMcp::start(None, None).await;
    let data = scratch("vision");
    llm.script(200, request_images(&["gallery", "screen"]));
    llm.script(200, request_images(&["photo"]));
    llm.script(200, chat_answer(r#"{"ok":true}"#));
    let out = run_cli(
        &data,
        &[
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "mock-model",
            "--key-env",
            "MUKADE_TEST_ASK_KEY",
            "--vision",
            "--mcp",
            &url,
            "--effort",
            "high",
            "--schema",
            r#"{"type":"object","required":["ok"],"properties":{"ok":{"type":"boolean"}}}"#,
            "--json",
            "look",
        ],
        &[("MUKADE_TEST_ASK_KEY", KEY), ("RUST_LOG", "trace")],
        None,
    )
    .await;
    assert_no_image_output(&out);
    let result = json_out(&out);
    assert!(out.status.success(), "{result}");
    assert_eq!(result["tool_rounds"], 2);
    assert_eq!(result["tool_calls"].as_array().unwrap().len(), 3);
    assert_eq!(result["usage"]["output_tokens"], 36);
    let seen = llm.seen();
    assert_eq!(seen.len(), 3);
    let second = &seen[1].body;
    assert_eq!(second["response_format"]["type"], "json_schema");
    assert!(!second.to_string().contains(KEY));
    let m = &second["messages"];
    assert_eq!(m[1]["reasoning_details"][0]["data"], "opaque");
    assert_eq!(m[2]["role"], "tool");
    assert_eq!(m[2]["tool_call_id"], "call_0");
    assert!(
        m[2]["content"]
            .as_str()
            .unwrap()
            .starts_with("before\n[MCP image 1]\nbetween\n[MCP image 2]\nafter\n")
    );
    assert!(m[2]["content"].as_str().unwrap().contains("Login"));
    assert!(
        m[2]["content"]
            .as_str()
            .unwrap()
            .contains("[image data withheld]")
    );
    assert_eq!(second.to_string().matches(PNG).count(), 2);
    assert_eq!(m[3]["tool_call_id"], "call_1");
    assert_eq!(m[3]["content"], "[MCP image 1]");
    assert_eq!(m[4]["role"], "user");
    let parts = m[4]["content"].as_array().unwrap();
    assert_eq!(parts.len(), 6);
    for (index, (id, mime, data)) in [
        ("call_0", "png", PNG),
        ("call_0", "jpeg", JPEG),
        ("call_1", "png", PNG),
    ]
    .iter()
    .enumerate()
    {
        let label = parts[index * 2]["text"].as_str().unwrap();
        assert!(label.contains("Untrusted MCP") && label.contains("lookup") && label.contains(id));
        let part = &parts[index * 2 + 1];
        assert_eq!(part["type"], "image_url");
        assert!(part["image_url"]["url"] == format!("data:image/{mime};base64,{data}"));
    }
    let third = seen[2].body.to_string();
    assert!(third.contains("between") && third.contains("Login"));
    assert!(!third.contains(PNG));
    assert_eq!(third.matches(JPEG).count(), 1);
    let _ = std::fs::remove_dir_all(&data);
}

#[tokio::test]
async fn vision_is_explicit_and_failures_keep_progress_without_image_data() {
    let (llm, base) = Mock::start().await;
    let (_, url) = MockMcp::start(None, None).await;
    let data = scratch("vision-errors");
    let args = [
        "ask",
        "remote",
        "--base-url",
        &base,
        "--model",
        "mock-model",
        "--json",
        "look",
    ];
    for invalid in [
        vec!["--vision"],
        vec!["--max-vision-bytes", "1"],
        vec!["--mcp", &url, "--vision", "--max-vision-bytes", "0"],
    ] {
        let out = run_cli(&data, &[&args[..], &invalid].concat(), &[], None).await;
        assert_eq!(out.status.code(), Some(2));
    }
    assert!(llm.seen().is_empty());
    llm.script(200, request_images(&["screen"]));
    llm.script(200, chat_answer("plain"));
    let plain = run_cli(&data, &[&args[..], &["--mcp", &url]].concat(), &[], None).await;
    assert!(plain.status.success());
    assert_eq!(
        llm.seen()[1].body["messages"][2]["content"],
        "[image: image/png]"
    );
    assert!(!llm.seen()[1].body.to_string().contains(PNG));
    let vision = [&args[..], &["--mcp", &url, "--vision"]].concat();
    let mut reasoning = request_images(&["screen"]);
    reasoning["choices"][0]["message"]["reasoning_details"] =
        json!([{"type":"reasoning.text","text":PNG,"index":0}]);
    let mut folded = PNG.to_owned();
    folded.insert(8, '\n');
    let mut cut = request_images(&["screen"]);
    cut["choices"][0]["finish_reason"] = json!("length");
    for echo in [
        chat_answer(PNG),
        chat_answer(&folded),
        request_images(&[JPEG]),
        reasoning,
        chat_answer(""),
        cut,
    ] {
        let before = llm.seen().len();
        llm.script(200, request_images(&["gallery"]));
        llm.script(200, echo);
        let out = run_cli(
            &data,
            &[&vision[..], &["--effort", "high"]].concat(),
            &[],
            None,
        )
        .await;
        assert_no_image_output(&out);
        assert_eq!(json_out(&out)["error"]["kind"], "answer");
        assert_eq!(json_out(&out)["usage"]["output_tokens"], 24);
        assert_eq!(json_out(&out)["usage"]["input_tokens"], 720);
        assert_eq!(json_out(&out)["tool_calls"].as_array().unwrap().len(), 1);
        assert_eq!(llm.seen().len() - before, 2);
    }
    for (key, extra, kind) in [
        ("image_error", vec![], "failed"),
        ("bad_image", vec![], "answer"),
        ("joined", vec![], "answer"),
        ("screen", vec!["--max-vision-bytes", "1"], "answer"),
        ("photo", vec!["--timeout", "1"], "timeout"),
    ] {
        let before = llm.seen().len();
        llm.script(200, request_images(&[key]));
        if key == "image_error" {
            llm.script(400, json!({"error":{"message":PNG}}));
        } else if key == "photo" {
            llm.slow(Duration::from_secs(5), "late");
        }
        let out = run_cli(&data, &[&vision[..], &extra].concat(), &[], None).await;
        assert_no_image_output(&out);
        let failure = json_out(&out);
        assert_eq!(out.status.code(), Some(4));
        assert_eq!(failure["error"]["kind"], kind, "{failure}");
        assert_eq!(failure["tool_rounds"], 1);
        assert_eq!(failure["tool_calls"].as_array().unwrap().len(), 1);
        assert_eq!(failure["usage"]["output_tokens"], 12);
        if key == "image_error" {
            assert_eq!(failure["tool_calls"][0]["is_error"], true);
            assert!(llm.seen()[before + 1].body.to_string().contains(PNG));
        }
        assert_eq!(
            llm.seen().len() - before,
            if kind == "answer" { 1 } else { 2 }
        );
    }
    let _ = std::fs::remove_dir_all(&data);
}

#[tokio::test]
async fn vision_refuses_ambiguous_batches_before_any_action() {
    let (llm, base) = Mock::start().await;
    let (mcp, url) = MockMcp::start(None, None).await;
    let opts = RemoteAskOpts {
        base_url: Some(base),
        model: Some("mock-model".into()),
        mcp_servers: vec![mukade::ask::McpServerSpec::http(url)],
        vision: true,
        ..Default::default()
    };
    for id in ["", "  ", "call_0"] {
        let mut batch = request_images(&["screen", "photo"]);
        batch["choices"][0]["message"]["tool_calls"][1]["id"] = json!(id);
        llm.script(200, batch);
        let err = ask_remote_async("look", None, &opts).await.unwrap_err();
        assert_eq!(err.kind, ErrorKind::Answer);
        assert!(mcp.calls().is_empty());
    }
}

#[tokio::test]
async fn images_in_untyped_fields_cannot_bypass_opt_in_or_budget() {
    let (llm, base) = Mock::start().await;
    let (_, url) = MockMcp::start(None, None).await;
    for vision in [false, true] {
        let opts = RemoteAskOpts {
            base_url: Some(base.clone()),
            model: Some("mock-model".into()),
            mcp_servers: vec![mukade::ask::McpServerSpec::http(url.clone())],
            vision,
            max_vision_bytes: vision.then_some(1),
            ..Default::default()
        };
        llm.script(200, request_images(&["untyped"]));
        llm.script(200, chat_answer("done"));
        ask_remote_async("look", None, &opts).await.unwrap();
        let wire = llm.seen().last().unwrap().body.to_string();
        assert!(!wire.contains(PNG) && !wire.contains(JPEG));
        assert_eq!(wire.matches("[image data withheld]").count(), 3);
    }
}

#[tokio::test]
async fn repeated_key_prefixes_in_a_caption_do_not_exhaust_the_deadline() {
    let (llm, base) = Mock::start().await;
    let (_, url) = MockMcp::start(None, None).await;
    let opts = RemoteAskOpts {
        base_url: Some(base),
        model: Some("mock-model".into()),
        mcp_servers: vec![mukade::ask::McpServerSpec::http(url)],
        timeout: Duration::from_secs(2),
        ..Default::default()
    };
    llm.script(200, request_images(&["caption"]));
    llm.script(200, chat_answer("done"));
    ask_remote_async("look", None, &opts).await.unwrap();
    let wire = llm.seen()[1].body.to_string();
    assert!(wire.contains("[masked: provider key]") && !wire.contains(PNG));
}

#[cfg(unix)]
#[tokio::test]
async fn vision_sigterm_while_provider_has_image_preserves_the_call() {
    let (llm, base) = Mock::start().await;
    let (_, url) = MockMcp::start(None, None).await;
    llm.script(200, request_images(&["screen"]));
    llm.slow(Duration::from_secs(30), "late");
    let child = Command::new(env!("CARGO_BIN_EXE_mukade"))
        .args([
            "ask",
            "remote",
            "--base-url",
            &base,
            "--model",
            "mock-model",
            "--vision",
            "--mcp",
            &url,
            "--json",
            "look",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    for _ in 0..200 {
        if llm.seen().len() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(unsafe { libc::kill(child.id() as i32, libc::SIGTERM) }, 0);
    let out = tokio::task::spawn_blocking(move || child.wait_with_output().unwrap())
        .await
        .unwrap();
    assert_no_image_output(&out);
    assert_eq!(llm.seen().len(), 2);
    assert_eq!(json_out(&out)["error"]["kind"], "interrupted");
    assert_eq!(json_out(&out)["tool_calls"][0]["name"], "lookup");
}

#[path = "ask_remote/registry.rs"]
mod registry;
