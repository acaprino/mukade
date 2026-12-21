//! Dedicated test binary so the global TRACE subscriber cannot affect other tests.
#![cfg(feature = "remote")]

use axum::{Json, Router, http::StatusCode, response::IntoResponse, routing::post};
use mukade::ask::{McpServerSpec, RemoteAskOpts, ask_remote_async};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use tracing::{
    Event, Metadata, Subscriber,
    field::{Field, Visit},
    span::{Attributes, Id, Record},
};

const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR42mP8z8DAwMDAxMDAwMDAAAANHQEDaB7T3gAAAABJRU5ErkJggg==";
static LEAK: AtomicBool = AtomicBool::new(false);
static HOST_TRACE: AtomicBool = AtomicBool::new(false);

struct Capture;
impl Visit for Capture {
    fn record_debug(&mut self, _: &Field, value: &dyn std::fmt::Debug) {
        let field = format!("{value:?}");
        if field.contains(PNG) {
            LEAK.store(true, Ordering::SeqCst);
        }
        if field.contains("host trace after ask") {
            HOST_TRACE.store(true, Ordering::SeqCst);
        }
    }
}

impl Subscriber for Capture {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, attrs: &Attributes<'_>) -> Id {
        attrs.record(&mut Capture);
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, values: &Record<'_>) {
        values.record(&mut Capture);
    }
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, event: &Event<'_>) {
        event.record(&mut Capture);
    }
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

// Plain HTTP fixtures keep server-side SDK logging out of the client observation.
async fn mcp(Json(message): Json<Value>) -> axum::response::Response {
    let result = match message["method"].as_str().unwrap() {
        "initialize" => json!({"protocolVersion":"2025-11-25","capabilities":{"tools":{}},
            "serverInfo":{"name":"fixture","version":"1"}}),
        "tools/list" => json!({"tools":[{"name":"screen","inputSchema":{"type":"object"}}]}),
        "tools/call" => json!({"content":[{"type":"image","mimeType":"image/png","data":PNG}]}),
        _ => return StatusCode::ACCEPTED.into_response(),
    };
    Json(json!({"jsonrpc":"2.0","id": message["id"], "result": result})).into_response()
}

async fn provider(Json(request): Json<Value>) -> axum::response::Response {
    if request["messages"].as_array().unwrap().len() > 1 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error":{"message":PNG}})),
        )
            .into_response();
    }
    Json(
        json!({"id":"a","object":"chat.completion","model":"test","created":0,
        "choices":[{"index":0,"message":{"role":"assistant","content":null,"tool_calls":[
            {"id":"one","type":"function","function":{"name":"screen","arguments":"{}"}}
        ]},"finish_reason":"tool_calls"}]}),
    )
    .into_response()
}

#[tokio::test]
async fn host_trace_receives_neither_mcp_events_nor_echoed_provider_bodies() {
    tracing::subscriber::set_global_default(Capture).unwrap();
    let app = Router::new()
        .route("/mcp", post(mcp))
        .route("/v1/chat/completions", post(provider));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    for vision in [false, true] {
        let opts = RemoteAskOpts {
            model: Some("test".into()),
            base_url: Some(format!("{url}/v1")),
            mcp_servers: vec![McpServerSpec::http(format!("{url}/mcp"))],
            vision,
            ..Default::default()
        };
        let error = ask_remote_async("look", None, &opts).await.unwrap_err();
        assert!(error.message.contains("400"), "{error}");
        assert_eq!(error.partial.unwrap()["tool_calls"][0]["is_error"], false);
        assert!(!LEAK.load(Ordering::SeqCst));
    }
    tracing::trace!("host trace after ask");
    assert!(HOST_TRACE.load(Ordering::SeqCst));
}
