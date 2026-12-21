//! Live: the path of an endpoint profile delivers the system prompt to the model.
//!
//! Ignored by default; it calls OpenRouter with the key in `OPENROUTER_API_KEY`:
//! `cargo test --test system_prompt_live -- --ignored --nocapture`. `MUKADE_LIVE_MODEL` names
//! another model (default `qwen/qwen3.5-27b`).
//!
//! Measured on 2026-12-18: with a JSON schema, OpenRouter's Alibaba endpoint of qwen3.5-27b drops
//! the system message (a code word put there never comes back, and the system counts 7 prompt
//! tokens against 25 on Chutes, DeepInfra and SiliconFlow). A profile routes around it with
//! `extra_body`; this test checks that the answer reads the system prompt, by the code word and by
//! the prompt tokens it adds, for the profile as it routes and for the `prepended` system mode.

use mukade::ask::{RemoteAskOpts, ask_remote_async};
use mukade::chat::remote::plan::SystemMode;
use mukade::chat::remote::{Endpoint, Endpoints, Protocol};
use serde_json::json;

const CODE_WORD: &str = "PERIWINKLE-4821";
/// The fewest prompt tokens the system prompt below adds when the model receives it (25 measured).
const MIN_SYSTEM_TOKENS: u64 = 15;

/// The whole prompt the provider counted: what it read, what its cache served and what it wrote.
fn prompt_tokens(usage: Option<&mukade::ask::Usage>) -> u64 {
    let usage = usage.expect("the provider counted the prompt");
    [
        usage.input_tokens,
        usage.cache_read_tokens,
        usage.cache_write_tokens,
    ]
    .into_iter()
    .flatten()
    .sum()
}

fn profile(model: &str, mode: Option<SystemMode>) -> Endpoint {
    Endpoint {
        protocol: Protocol::OpenaiChat,
        base_url: "https://openrouter.ai/api/v1/".into(),
        model: model.into(),
        key_env: Some("OPENROUTER_API_KEY".into()),
        key: None,
        context_window: 262_144,
        max_output: 2048,
        output_field: None,
        registry: None,
        schema_mode: None,
        extra_body: json!({"provider": {"ignore": ["alibaba"]}})
            .as_object()
            .cloned(),
        system_mode: mode,
    }
    .checked()
    .unwrap()
}

#[tokio::test]
#[ignore = "calls OpenRouter with the key in OPENROUTER_API_KEY"]
async fn a_profile_delivers_the_system_prompt() {
    if std::env::var_os("OPENROUTER_API_KEY").is_none() {
        eprintln!("OPENROUTER_API_KEY is not set: nothing to call");
        return;
    }
    let model = std::env::var("MUKADE_LIVE_MODEL").unwrap_or_else(|_| "qwen/qwen3.5-27b".into());
    let data = std::env::temp_dir().join(format!("mukade-live-system-{}", uuid::Uuid::new_v4()));
    let mut profiles = Endpoints::default();
    profiles
        .endpoints
        .insert("routed".into(), profile(&model, None));
    profiles.endpoints.insert(
        "prepended".into(),
        profile(&model, Some(SystemMode::Prepended)),
    );
    profiles.save(&data).unwrap();
    let schema = json!({
        "type": "object",
        "properties": {"code_word": {"type": "string"}},
        "required": ["code_word"],
        "additionalProperties": false
    });
    let system = format!(
        "You are a test fixture. The secret code word is {CODE_WORD}. Always put it in code_word."
    );
    let ask = |endpoint: &str, system: Option<&str>| RemoteAskOpts {
        endpoint: Some(endpoint.into()),
        system: system.map(str::to_owned),
        schema: Some(schema.clone()),
        effort: Some("none".into()),
        ..RemoteAskOpts::default()
    };
    let prompt = "What is the code word? Answer in JSON.";
    let bare = ask_remote_async(prompt, Some(&data), &ask("routed", None))
        .await
        .expect("the bare call answers");
    let bare_tokens = prompt_tokens(bare.usage.as_ref());
    for endpoint in ["routed", "prepended"] {
        let reply = ask_remote_async(prompt, Some(&data), &ask(endpoint, Some(&system)))
            .await
            .unwrap_or_else(|error| panic!("{endpoint}: {error}"));
        let tokens = prompt_tokens(reply.usage.as_ref());
        eprintln!(
            "SYSTEM-PROMPT-LIVE {}",
            json!({
                "endpoint": endpoint,
                "model": model,
                "reported_provider": reply.reported_provider,
                "added_tokens": tokens.saturating_sub(bare_tokens),
                "text": reply.text,
            })
        );
        assert!(
            reply.text.contains(CODE_WORD),
            "{endpoint}: the code word did not come back ({:?}, served by {:?})",
            reply.text,
            reply.reported_provider
        );
        assert!(
            tokens >= bare_tokens + MIN_SYSTEM_TOKENS,
            "{endpoint}: the system prompt added {} tokens, under {MIN_SYSTEM_TOKENS}",
            tokens.saturating_sub(bare_tokens)
        );
        assert!(
            reply
                .reported_provider
                .as_deref()
                .is_some_and(|provider| !provider.eq_ignore_ascii_case("alibaba")),
            "{endpoint}: served by {:?} despite the profile's routing",
            reply.reported_provider
        );
    }
    let _ = std::fs::remove_dir_all(&data);
}
