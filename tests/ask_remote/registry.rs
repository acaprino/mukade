use super::*;

fn snapshot(base: &str, context: u32) -> Value {
    json!({
        "router":{"api":base,"npm":"@ai-sdk/openai-compatible","models":{
            "org/model":{"limit":{"context":context,"output":512},"tool_call":true,
                "structured_output":false,"status":"deprecated"}
        }},
        "unknown":{"api":"https://{account}.example/v1","npm":"@ai-sdk/openai",
            "models":{"model":{"limit":{"output":0}}}},
        "google":{"api":"https://unexpected.example","npm":"@ai-sdk/google",
            "models":{"model":{"limit":{"context":40000,"output":10000}}}}
    })
}

struct Fixture {
    data: PathBuf,
    url: String,
    base: String,
    mock: Mock,
}

impl Fixture {
    async fn start() -> Self {
        let (mock, base) = Mock::start().await;
        let url = format!("{}/api.json", base.strip_suffix("/v1").unwrap());
        Self {
            data: scratch("catalog").join("data"),
            url,
            base,
            mock,
        }
    }

    async fn run(&self, args: &[&str], sync: &str, success: bool) -> Output {
        let result = run_cli(
            &self.data,
            args,
            &[
                ("MUKADE_MODELS_URL", &self.url),
                ("MUKADE_MODELS_SYNC", sync),
                ("MUKADE_TEST_ASK_KEY", KEY),
            ],
            None,
        )
        .await;
        assert_eq!(result.status.success(), success, "{args:?} {result:?}");
        result
    }

    async fn ok(&self, args: &[&str]) -> Value {
        json_out(&self.run(args, "24", true).await)
    }

    async fn import(&self) -> Value {
        self.ok(&[
            "endpoints",
            "add",
            "target",
            "--from",
            "router/org/model",
            "--use-catalog-url",
            "--key-env",
            "MUKADE_TEST_ASK_KEY",
        ])
        .await
    }
}

#[tokio::test]
async fn registry_refresh_is_conditional_and_rejections_never_replace_a_good_snapshot() {
    let f = Fixture::start().await;
    let status = ["models", "status", "--json"];
    let sync = ["models", "sync", "--json"];
    let search = [
        "models",
        "search",
        "model",
        "--provider",
        "router",
        "--json",
    ];
    assert!(f.ok(&status).await["current"].is_null());
    f.run(&search, "off", false).await;
    let absent = f
        .run(
            &[
                "models",
                "inspect",
                "router/org/model",
                "--offline",
                "--json",
            ],
            "0",
            false,
        )
        .await;
    assert_eq!(json_out(&absent)["ok"], false);
    assert!(!f.data.join("models").exists());
    assert!(f.mock.seen().is_empty());

    f.mock.script(200, snapshot(&f.base, 8192));
    let applied = json_out(&f.run(&sync, "off", true).await);
    assert_eq!(applied["schema"], "mukade.models.registry/1");
    assert_eq!(applied["outcome"], "applied");
    assert_eq!(applied["current"]["variants"], 3);
    assert_eq!(applied["current"]["sha256"].as_str().unwrap().len(), 64);
    let matches = f.ok(&search).await;
    assert_eq!(matches["models"].as_array().unwrap().len(), 1);
    assert_eq!(matches["models"][0]["spec"], "router/org/model");
    assert_eq!(f.mock.seen().len(), 1);
    f.mock.script(304, Value::Null);
    assert_eq!(f.ok(&sync).await["outcome"], "unchanged");
    assert_eq!(f.mock.seen()[1].headers["if-none-match"], r#""v1""#);
    f.mock.raw("application/json", "{broken");
    let bad = json_out(&f.run(&sync, "24", false).await);
    assert_eq!(bad["ok"], false);
    let after = f.ok(&status).await;
    assert_eq!(after["current"]["id"], applied["current"]["id"]);
    assert!(after["previous"].is_null());
    assert_eq!(after["rejected"]["reason"], "invalid registry JSON");
    f.mock.redirect(302, "/v1/models");
    let cached = json_out(&f.run(&search, "0", true).await);
    assert!(cached["warning"].as_str().unwrap().contains("302"));
    assert_eq!(cached["models"], matches["models"]);
    let saved = f.import().await;
    assert_eq!(saved["max_output"], 512);
    assert_eq!(saved["origins"]["context_window"], "limit.context");
    let profile = std::fs::read(f.data.join("endpoints.json")).unwrap();
    f.mock.script(200, snapshot(&f.base, 4096));
    f.ok(&sync).await;
    let changes = f.ok(&status).await;
    assert_eq!(changes["differences"][0]["catalog_context"], 4096);
    let restored = f.ok(&["models", "sync", "--previous", "--json"]).await;
    assert_eq!(restored["current"]["id"], applied["current"]["id"]);
    assert_eq!(f.ok(&status).await["differences"], json!([]));
    assert_eq!(
        std::fs::read(f.data.join("endpoints.json")).unwrap(),
        profile
    );
    let seen = f.mock.seen();
    assert_eq!(seen.len(), 5);
    assert!(seen.iter().all(|r| r.path == "/api.json"
        && r.query.is_none()
        && r.body.is_null()
        && !r.headers.contains_key("authorization")));
}

#[tokio::test]
async fn registry_import_requires_consent_for_destinations_and_explicit_missing_values() {
    let f = Fixture::start().await;
    f.mock.script(200, snapshot(&f.base, 8192));
    let known = f
        .ok(&[
            "endpoints",
            "add",
            "native",
            "--from",
            "google/model",
            "--key-env",
            "MUKADE_TEST_ASK_KEY",
        ])
        .await;
    assert_eq!(known["protocol"], "gemini");
    assert_eq!(known["origins"]["base_url"], "built_in");
    assert!(
        known["base_url"]
            .as_str()
            .unwrap()
            .starts_with("https://generativelanguage.googleapis.com/")
    );
    assert_eq!(known["max_output"], 1024);
    for args in [
        &["router/org/model"][..],
        &[
            "router/org/model",
            "--use-catalog-url",
            "--max-output",
            "513",
        ],
        &[
            "router/org/model",
            "--model",
            "another",
            "--use-catalog-url",
        ],
        &[
            "unknown/model",
            "--base-url",
            &f.base,
            "--context-window",
            "2048",
        ],
        &[
            "unknown/model",
            "--protocol",
            "openai-chat",
            "--context-window",
            "2048",
            "--use-catalog-url",
        ],
        &[
            "unknown/model",
            "--protocol",
            "openai-chat",
            "--base-url",
            &f.base,
        ],
    ] {
        f.run(
            &[
                &["endpoints", "add", "invalid", "--offline", "--from"][..],
                args,
            ]
            .concat(),
            "0",
            false,
        )
        .await;
    }
    let saved = f
        .ok(&[
            "endpoints",
            "add",
            "manual",
            "--offline",
            "--from",
            "unknown/model",
            "--protocol",
            "openai-chat",
            "--base-url",
            &f.base,
            "--context-window",
            "1600",
            "--schema-mode",
            "prompt",
        ])
        .await;
    assert_eq!(saved["max_output"], 800);
    let info = f
        .ok(&[
            "models",
            "inspect",
            "--endpoint",
            "manual",
            "--json",
            "--offline",
        ])
        .await;
    assert_eq!(info["profile"]["schema_mode"], "prompt");
    assert_eq!(info["object_schema"]["structured_via"], "prompt");
    assert!(info["variant"]["api"].is_null());
    assert_eq!(f.mock.seen().len(), 1);
}

#[tokio::test]
async fn registry_structured_requests_use_the_exact_variant_and_never_learn() {
    let f = Fixture::start().await;
    f.mock.script(200, snapshot(&f.base, 8192));
    f.import().await;
    let db = f.data.join("models/registry.db");
    let profiles = f.data.join("endpoints.json");
    let before = (
        std::fs::read(&db).unwrap(),
        std::fs::read(&profiles).unwrap(),
    );
    let schema = r#"{"type":"object","properties":{"ok":{"type":"boolean"}},"required":["ok"]}"#;
    let args = [
        "ask",
        "remote",
        "--endpoint",
        "target",
        "--json",
        "--schema",
        schema,
        "reply",
    ];
    for (mode, extra) in [
        ("tool", &[][..]),
        ("strict", &["--schema-mode", "strict"]),
        ("json", &["--schema-mode", "json"]),
        ("prompt", &["--schema-mode", "prompt"]),
        ("strict", &["--model", "other"]),
    ] {
        let mut answer = chat_answer(r#"{"ok":true}"#);
        if mode == "tool" {
            answer["choices"][0]["message"] = json!({"role":"assistant","content":null,"tool_calls":[{"id":"call1","type":"function","function":{"name":"mukade_structured_response","arguments":"{\"ok\":true}"}}]});
            answer["choices"][0]["finish_reason"] = json!("tool_calls");
        }
        f.mock.script(200, answer);
        let result = json_out(&f.run(&[&args[..], extra].concat(), "0", true).await);
        assert_eq!(result["text"], r#"{"ok":true}"#);
        assert_eq!(result["structured_via"], mode);
        assert_eq!(
            result["warnings"].is_null(),
            extra.starts_with(&["--model"])
        );
        let req = f.mock.seen().pop().unwrap();
        assert_eq!(req.path, "/v1/chat/completions");
        assert_eq!(
            req.body
                .get("max_completion_tokens")
                .or_else(|| req.body.get("max_tokens")),
            Some(&json!(512))
        );
        match mode {
            "strict" => assert_eq!(req.body["response_format"]["type"], "json_schema"),
            "json" => assert_eq!(req.body["response_format"]["type"], "json_object"),
            "tool" => assert_eq!(
                req.body["tool_choice"]["function"]["name"],
                "mukade_structured_response"
            ),
            _ => {
                assert!(req.body.get("response_format").is_none());
                assert!(
                    req.body["messages"][0]["content"]
                        .to_string()
                        .contains("Return only JSON")
                );
            }
        }
    }
    f.mock
        .script(400, json!({"error":{"message":"unsupported field"}}));
    f.run(&args, "0", false).await;
    assert_eq!(f.mock.seen().len(), 7);
    assert_eq!(
        before,
        (std::fs::read(db).unwrap(), std::fs::read(profiles).unwrap())
    );
}

#[tokio::test]
async fn forced_schema_tool_stays_local_on_responses_and_anthropic_and_excludes_mcp() {
    let f = Fixture::start().await;
    let schema = r#"{"type":"object","properties":{"ok":{"type":"boolean"}},"required":["ok"]}"#;
    let tool = "mukade_structured_response";
    let args = [
        "ask",
        "remote",
        "--base-url",
        &f.base,
        "--model",
        "example",
        "--key-env",
        "MUKADE_TEST_ASK_KEY",
        "--schema",
        schema,
        "--schema-mode",
        "tool",
        "--json",
        "reply",
    ];
    for (protocol, answer) in [
        (
            "openai-responses",
            json!({
                "id":"r1","object":"response","status":"completed","model":"example",
                "output":[{"type":"function_call","id":"f1","call_id":"c1","name":tool,
                    "arguments":"{\"ok\":true}","status":"completed"}]
            }),
        ),
        (
            "anthropic",
            json!({"id":"m1","type":"message","role":"assistant","model":"example",
            "content":[{"type":"tool_use","id":"tool1","name":tool,"input":{"ok":true}}],
            "stop_reason":"tool_use","usage":{"input_tokens":10,"output_tokens":5}}),
        ),
    ] {
        f.mock.script(200, answer);
        let result = f.ok(&[&args[..], &["--protocol", protocol]].concat()).await;
        assert_eq!(result["text"], r#"{"ok":true}"#);
        assert!(result["tool_calls"].is_null());
        let request = f.mock.seen().pop().unwrap().body;
        assert_eq!(request["tool_choice"]["name"], tool, "{request}");
    }
    let conflict = f
        .run(&[&args[..], &["--mcp", &f.base]].concat(), "0", false)
        .await;
    assert!(json_out(&conflict)["error"].to_string().contains("no MCP"));
    assert_eq!(f.mock.seen().len(), 2);
}

#[tokio::test]
async fn registry_rejects_unsafe_sources_and_does_not_send_etags_to_a_different_origin() {
    let mut f = Fixture::start().await;
    let sync = ["models", "sync", "--json"];
    f.mock.script(200, snapshot(&f.base, 8192));
    f.ok(&sync).await;
    for url in [
        "http://example.org/api.json",
        "https://user:pass@example.org",
        "https://example.org/api.json?token=secret",
    ] {
        f.url = url.into();
        let err = f.run(&sync, "24", false).await;
        assert!(!format!("{err:?}").contains("secret"));
    }
    let other = Fixture::start().await;
    f.url = other.url;
    other.mock.script(200, snapshot(&other.base, 8192));
    f.ok(&sync).await;
    assert!(!other.mock.seen()[0].headers.contains_key("if-none-match"));
    assert_eq!(f.mock.seen().len(), 1);
}

#[tokio::test]
async fn auto_respects_schema_shape_and_a_missing_registry_never_blocks_an_ask() {
    let f = Fixture::start().await;
    let mut catalog = snapshot(&f.base, 8192);
    catalog["router"]["models"]["org/model"]["tool_call"] = json!(false);
    f.mock.script(200, catalog);
    f.import().await;
    let args = [
        "ask",
        "remote",
        "--endpoint",
        "target",
        "--json",
        "reply",
        "--schema",
    ];
    let object = r#"{"type":"object"}"#;
    for (schema, text, expected) in [
        (object, "{}", "json"),
        (r#"{"type":"array"}"#, "[]", "prompt"),
    ] {
        f.mock.script(200, chat_answer(text));
        let result = f.ok(&[&args[..], &[schema]].concat()).await;
        assert_eq!(result["structured_via"], expected);
    }
    let path = f.data.join("models/registry.db");
    std::fs::rename(&path, f.data.join("saved.db")).unwrap();
    f.mock.script(200, chat_answer("{}"));
    let fallback = json_out(&f.run(&[&args[..], &[object]].concat(), "0", true).await);
    assert_eq!(fallback["structured_via"], "strict");
    assert!(fallback["warnings"].is_null());
    assert!(!path.exists());
    assert_eq!(f.mock.seen().len(), 4);
}
