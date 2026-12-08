//! `mukade models` as a library: how each harness's model listing is read, and which harnesses
//! have one (design `docs/superpowers/specs/2026-12-08-ask-and-models-design.md`).
//!
//! The listings under `fixtures/<harness>/ask/` are what the pinned harnesses printed in the live
//! lab: `codex debug models --bundled` (three of its models), `opencode models` and
//! `pi --list-models` with the mock provider configured.

use mukade::ask::ErrorKind;
use mukade::model::HarnessId;
use mukade::models::{self, ModelInfo, ModelSource, ModelsOpts};
use mukade::roots::StoreRoots;
use std::path::Path;

fn fixture(harness: HarnessId, name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(harness.as_str())
        .join("ask")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

#[test]
fn codex_models_carry_their_efforts_window_and_visibility() {
    let list =
        models::parse_models(HarnessId::Codex, &fixture(HarnessId::Codex, "models.json")).unwrap();
    let specs: Vec<&str> = list.iter().map(|model| model.spec.as_str()).collect();
    assert_eq!(specs, ["gpt-6.2-sol", "gpt-5.5", "codex-auto-review"]);
    let sol = &list[0];
    assert_eq!(
        sol,
        &ModelInfo {
            spec: "gpt-6.2-sol".into(),
            id: "gpt-6.2-sol".into(),
            provider: None,
            name: Some("GPT-6.2-Sol".into()),
            description: Some("Fast, go-to model for coding and everyday work.".into()),
            efforts: ["low", "medium", "high", "xhigh", "max", "ultra"]
                .map(String::from)
                .to_vec(),
            default_effort: Some("low".into()),
            context_window: Some(500_000),
            max_output_tokens: None,
            reasoning: Some(true),
            images: Some(true),
            alias: false,
            hidden: false,
        }
    );
    // `visibility: hide`: listed, not offered in Codex's own picker.
    assert!(list[2].hidden);
    assert!(!list[1].hidden);
}

#[test]
fn codex_listing_that_is_not_json_is_an_error() {
    assert!(models::parse_models(HarnessId::Codex, "Error: not logged in").is_err());
    assert!(models::parse_models(HarnessId::Codex, "{\"models\": 3}").is_err());
    // A bare list is read too, and an entry without a slug is skipped.
    let bare = models::parse_models(
        HarnessId::Codex,
        "[{\"slug\":\"m1\"},{\"display_name\":\"x\"}]",
    )
    .unwrap();
    assert_eq!(bare, [ModelInfo::named("m1")]);
}

#[test]
fn opencode_models_are_provider_slash_model_lines() {
    let list = models::parse_models(
        HarnessId::OpenCode,
        &fixture(HarnessId::OpenCode, "models.txt"),
    )
    .unwrap();
    assert_eq!(list.len(), 14);
    assert_eq!(list[0], ModelInfo::of_provider("mock", "mock-model"));
    assert_eq!(list[2].spec, "opencode/big-pickle");
    assert_eq!(list[2].provider.as_deref(), Some("opencode"));
    // A model id may hold slashes of its own; anything that is not a model line is skipped.
    let mixed =
        "Loading models...\nopenrouter/anthropic/claude-haiku-5.5\n\n/no-provider\nno-slash\n";
    let list = models::parse_models(HarnessId::OpenCode, mixed).unwrap();
    assert_eq!(
        list,
        [ModelInfo::of_provider(
            "openrouter",
            "anthropic/claude-haiku-5.5"
        )]
    );
    assert_eq!(list[0].spec, "openrouter/anthropic/claude-haiku-5.5");
}

#[test]
fn pi_models_are_read_from_its_table() {
    let list = models::parse_models(HarnessId::Pi, &fixture(HarnessId::Pi, "models.txt")).unwrap();
    assert_eq!(
        list,
        [
            ModelInfo {
                context_window: Some(128_000),
                max_output_tokens: Some(16_400),
                reasoning: Some(false),
                images: Some(true),
                ..ModelInfo::of_provider("mock", "mock-model")
            },
            ModelInfo {
                context_window: Some(128_000),
                max_output_tokens: Some(16_400),
                reasoning: Some(true),
                images: Some(false),
                ..ModelInfo::of_provider("mock", "mock-two")
            },
        ]
    );
    // Pi says so when no provider has credentials: no rows.
    assert_eq!(
        models::parse_models(HarnessId::Pi, "No models available. Set API keys.\n").unwrap(),
        []
    );
    let sizes = "provider  model  context  max-out  thinking  images\nanthropic  claude-fable-5-2  1.0M  128K  yes  yes\nlocal  tiny  8192  512  no  no\n";
    let list = models::parse_models(HarnessId::Pi, sizes).unwrap();
    assert_eq!(list[0].context_window, Some(1_000_000));
    assert_eq!(list[0].max_output_tokens, Some(128_000));
    assert_eq!(list[1].context_window, Some(8192));
}

#[test]
fn each_harness_says_where_its_models_come_from() {
    let sources: Vec<(HarnessId, Option<ModelSource>)> = HarnessId::ALL
        .into_iter()
        .map(|harness| (harness, models::source(harness)))
        .collect();
    assert_eq!(
        sources,
        [
            (HarnessId::ClaudeCode, Some(ModelSource::Catalog)),
            (HarnessId::Codex, Some(ModelSource::Harness)),
            (HarnessId::OpenCode, Some(ModelSource::Harness)),
            (HarnessId::Pi, Some(ModelSource::Harness)),
            (HarnessId::Hermes, None),
            (HarnessId::DeepSeekHarness, None),
            (HarnessId::Antigravity, None),
            (HarnessId::AntigravityIde, None),
            (HarnessId::VsCodeCopilot, None),
        ]
    );
}

#[test]
fn a_harness_without_a_listing_is_refused_without_starting_anything() {
    let opts = ModelsOpts {
        // Were it started, this would fail differently.
        exe: Some("/no/such/harness".into()),
        ..ModelsOpts::default()
    };
    for harness in [
        HarnessId::Hermes,
        HarnessId::DeepSeekHarness,
        HarnessId::VsCodeCopilot,
    ] {
        let error = models::list_models(harness, &StoreRoots::default(), &opts).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Unsupported, "{harness}");
        assert_eq!(error.exit_code(), 2);
    }
}

#[test]
fn claude_code_models_come_from_the_catalog_without_running_it() {
    let opts = ModelsOpts {
        exe: Some("/no/such/claude".into()),
        ..ModelsOpts::default()
    };
    let list = models::list_models(HarnessId::ClaudeCode, &StoreRoots::default(), &opts).unwrap();
    assert_eq!(list.source, ModelSource::Catalog);
    assert_eq!(list.command, None);
    assert_eq!(list.harness_version, None, "not found: no version");
    assert!(
        list.models
            .iter()
            .all(|model| model.alias && !model.efforts.is_empty())
    );
    assert!(list.note.unwrap().contains("claude-sonnet-5-5"));
}

#[test]
fn a_listing_command_that_cannot_start_is_a_spawn_error() {
    let opts = ModelsOpts {
        exe: Some("/no/such/codex".into()),
        ..ModelsOpts::default()
    };
    let error = models::list_models(HarnessId::Codex, &StoreRoots::default(), &opts).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Spawn);
    assert_eq!(error.exit_code(), 4);
    assert!(
        error.message.starts_with("/no/such/codex debug models"),
        "{}",
        error.message
    );
}
