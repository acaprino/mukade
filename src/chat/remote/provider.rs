//! The one module that names the provider library (`genai`, ADR-0007 INV-006): one non-streaming
//! call per answer, with the profile's protocol, base URL, model and key, and nothing else.
//!
//! No genai type leaves this module, and none of genai's error texts does either: its `Display`
//! prints the provider's response body, and for an answer it cannot read the whole request (the
//! room's text). Every failure is mapped here to a short reason of mukade's own (INV-008).

mod interactions;

use super::context::{Context, TurnRole};
use super::plan::SchemaMode;
use super::profile::{self, Endpoint, OutputField};
use genai::adapter::AdapterKind;
use genai::chat::{
    ChatMessage, ChatOptions, ChatRequest, ChatResponseFormat, ChatRole, ContentPart, JsonSpec,
    ReasoningEffort, Tool as GenaiTool, ToolName as GenaiToolName,
    ToolResponse as GenaiToolResponse,
};
use genai::resolver::{AuthData, Endpoint as BaseUrl};
use genai::{Client, ModelIden, ServiceTarget};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use std::time::Duration;
use tracing::instrument::WithSubscriber;

/// How long a connection to the provider may take to open.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// The bearer a keyless OpenAI-compatible server is sent: the library refuses to call without one.
const NO_KEY: &str = "no-key";
/// The Anthropic API version header for `GET /models`.
const ANTHROPIC_VERSION: &str = "2023-06-01";
/// The longest `Retry-After` the member honours.
pub const MAX_RETRY_AFTER: Duration = Duration::from_secs(30);
/// The longest model name a provider's answer may report.
const MAX_PROVIDER_MODEL: usize = 128;
/// Maximum HTTP response body read from `GET /models` (16 MiB).
const MAX_MODELS_BODY: usize = 16 * 1024 * 1024;
/// Maximum pages followed for any paginated model list.
const MAX_MODEL_PAGES: usize = 10;
/// Maximum models kept from one `GET /models` listing.
const MAX_MODELS_COUNT: usize = 10_000;
/// Reasoning effort keywords accepted by the provider library (`genai 0.7.7`).
pub const EFFORTS: [&str; 8] = [
    "zero", "none", "low", "medium", "high", "xhigh", "max", "minimal",
];
/// Default name sent for strict structured output schemas when `--schema-name` is omitted.
pub const DEFAULT_SCHEMA_NAME: &str = "response";
const SCHEMA_TOOL: &str = "mukade_structured_response";
/// Maximum length of a schema name (OpenAI structured output requirement).
const MAX_SCHEMA_NAME: usize = 64;

/// Whether `effort` is a reasoning effort keyword the provider library accepts.
pub fn valid_effort(effort: &str) -> bool {
    ReasoningEffort::from_keyword(effort).is_some()
}

/// Whether `name` is a valid structured-output schema name (`^[A-Za-z0-9_-]{1,64}$`).
pub fn valid_schema_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_SCHEMA_NAME
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// JSON Schema passed to adapters that support structured output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponseSchema {
    pub name: String,
    pub schema: Value,
}

/// Provider-neutral tool definition offered to the model in a tool-enabled `ask remote` run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolDef {
    pub name: String,
    pub description: Option<String>,
    pub schema: Value,
}

/// One tool invocation requested by the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCall {
    pub call_id: String,
    pub name: String,
    pub arguments: Value,
}

/// Result of one executed tool call, paired back to the model by `call_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolResult {
    pub call_id: String,
    pub name: String,
    pub content: String,
}

/// Outcome of one provider call in a multi-turn conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnOutcome {
    /// The model produced a final text answer (no tool calls).
    Final(Reply),
    /// The model requested one or more tool invocations. Pass their results to
    /// [`Conversation::push_tool_results`] and invoke [`Model::step`] again.
    ToolCalls {
        calls: Vec<ToolCall>,
        reported_model: Option<String>,
        usage: Usage,
    },
}

/// Opaque multi-turn conversation state kept inside `provider.rs` so no `genai` type leaves this
/// module (ADR-0007 INV-006), while preserving provider continuation metadata (thinking blocks,
/// thought signatures, OpenRouter `reasoning_details`) across tool rounds.
pub struct Conversation {
    request: ChatRequest,
    options: ChatOptions,
    history: ToolHistory,
    pub(crate) vision: Option<super::vision::Vision>,
    /// The tokens it may take in the model's context window, when the window is known.
    pub(crate) budget: Option<u64>,
}

enum ToolHistory {
    Standard,
    SeparateResults,
    Interactions(interactions::History),
}

fn uses_messages(model: &ModelIden) -> bool {
    match model.adapter_kind {
        AdapterKind::Anthropic | AdapterKind::MiniMax => true,
        AdapterKind::Vertex => model.model_name.as_str().starts_with("claude"),
        AdapterKind::OpenCodeGo => model
            .model_name
            .as_str()
            .to_ascii_lowercase()
            .starts_with("minimax-"),
        _ => false,
    }
}

// Match genai 0.7.7 bedrock/converse.rs, including cross-region inference profiles.
fn bedrock_model(id: &str) -> (&str, &str) {
    let (prefix, rest) = id.split_once('.').unwrap_or((id, ""));
    match prefix {
        "us" | "us-gov" | "eu" | "apac" | "au" | "ca" | "jp" | "in" | "global" => {
            rest.split_once('.').unwrap_or((rest, ""))
        }
        _ => (prefix, rest),
    }
}

// The SDK's Messages and Converse builders use a fixed thinking budget only
// when the model lacks output_config.effort (ant_model.rs, ant_reasoning.rs).
// A manual budget must leave room for the reply. Never raise the user's cap.
fn validate_thinking(
    id: &str,
    effort: &ReasoningEffort,
    limit: Option<u32>,
    bedrock: bool,
) -> Result<(), &'static str> {
    let mut segments = id.strip_prefix("claude-").unwrap_or_default().split('-');
    let family = segments.next().unwrap_or_default();
    let mut version = || {
        segments
            .next()
            .filter(|s| s.len() <= 2)
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or_default()
    };
    let (major, minor) = (version(), version());
    let direct_effort = match family {
        "opus" => (major, minor) >= (4, 5),
        "sonnet" => (major, minor) == (4, 6) || major == 5,
        "haiku" => major >= 5,
        "fable" | "mythos" => true,
        _ => false,
    };
    let budget = match effort {
        ReasoningEffort::Zero => {
            // 0.7.7 either drops the opt-out on Bedrock or sends "disabled"
            // even for models that reject it (rust-genai #416).
            if (bedrock && major >= 5)
                || matches!(family, "fable" | "mythos")
                || id.starts_with("claude-sonnet-5-5")
                || id.starts_with("claude-opus-5-5")
            {
                return Err("this adapter cannot disable thinking for this model");
            }
            return Ok(());
        }
        _ if direct_effort => return Ok(()),
        ReasoningEffort::Minimal | ReasoningEffort::Low => 1024,
        ReasoningEffort::Medium => 8000,
        ReasoningEffort::High | ReasoningEffort::XHigh | ReasoningEffort::Max => 24000,
        ReasoningEffort::Budget(n) => *n,
    };
    if limit.is_some_and(|tokens| tokens <= budget) {
        return Err(
            "the output limit must exceed the thinking budget (low 1024, medium 8000, high 24000). Lower --effort or raise --max-tokens",
        );
    }
    Ok(())
}

// genai treats these custom names as provider-hosted tools. An MCP tool must always
// run on its configured server, even when its name collides with a built-in.
fn reserved_tool(model: &ModelIden, name: &str) -> bool {
    if name == "web_search"
        && (model.adapter_kind == AdapterKind::OpenAIResp || uses_messages(model))
    {
        return true;
    }
    match model.adapter_kind {
        AdapterKind::GeminiIx => matches!(
            name,
            "google_search"
                | "code_execution"
                | "url_context"
                | "file_search"
                | "computer_use"
                | "google_maps"
                | "mcp_server"
                | "retrieval"
        ),
        AdapterKind::Gemini | AdapterKind::Vertex if !uses_messages(model) => matches!(
            name,
            "googleSearch" | "googleSearchRetrieval" | "codeExecution" | "urlContext"
        ),
        _ => false,
    }
}

impl Conversation {
    /// Genai's ToolResponse is text-only. Attach this round's numbered images to
    /// the outbound copy only. All parallel calls must have their responses first.
    fn next_request(&mut self, model: &ModelIden) -> ChatRequest {
        let mut request = self.request.clone();
        let Some(vision) = &mut self.vision else {
            return request;
        };
        let images = vision.take_round();
        if images.is_empty() {
            return request;
        }
        let mut parts = Vec::with_capacity(images.len() * 2);
        for image in images {
            parts.push(ContentPart::from_text(image.label));
            parts.push(ContentPart::from_binary_base64(
                image.mime, image.data, None,
            ));
        }
        if uses_messages(model) {
            // Messages requires tool_result blocks first in a single user message.
            let results = request
                .messages
                .last_mut()
                .expect("images follow tool results");
            results.role = ChatRole::User;
            for part in parts {
                results.content.push(part);
            }
        } else {
            request.messages.push(ChatMessage::user(parts));
        }
        request
    }

    /// Append results in call order, using the grouping this protocol requires.
    pub fn push_tool_results(&mut self, results: Vec<ToolResult>) {
        if results.is_empty() {
            return;
        }
        if let ToolHistory::Interactions(history) = &mut self.history {
            history.push_results(results);
            return;
        }
        let responses: Vec<GenaiToolResponse> = results
            .into_iter()
            .map(|result| {
                GenaiToolResponse::new(result.call_id, result.content).with_fn_name(result.name)
            })
            .collect();
        // genai 0.7.7 overwrites earlier parts of a native Ollama tool message (#419).
        if matches!(self.history, ToolHistory::SeparateResults) {
            self.request
                .messages
                .extend(responses.into_iter().map(ChatMessage::from));
        } else {
            self.request.messages.push(ChatMessage::from(responses));
        }
    }
}

/// Why a call gave no answer. Its text never holds what the provider sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderError {
    /// The provider answered with an HTTP status other than success.
    Http {
        status: u16,
        /// The `Retry-After` it gave, in whole seconds.
        retry_after: Option<Duration>,
    },
    /// No answer within the member's timeout.
    Timeout,
    /// The provider could not be reached (DNS, connection, TLS, a dropped connection).
    Transport(&'static str),
    /// A success status with an answer that could not be read.
    BadResponse(&'static str),
    /// A readable answer with no text in it. It was paid for: `usage` is what the provider
    /// counted, and `cut` says it stopped at the output limit (a reasoning model can spend the
    /// whole limit before it writes a word).
    Empty { cut: bool, usage: Usage },
    /// The library refused to make the call.
    Other(&'static str),
}

impl ProviderError {
    /// Whether trying again may help: a timeout, a lost connection, 408, 409, 429 or a 5xx.
    pub fn retryable(&self) -> bool {
        match self {
            ProviderError::Http { status, .. } => {
                matches!(status, 408 | 409 | 429) || (500..=599).contains(status)
            }
            ProviderError::Timeout | ProviderError::Transport(_) => true,
            ProviderError::BadResponse(_)
            | ProviderError::Empty { .. }
            | ProviderError::Other(_) => false,
        }
    }

    /// Whether the endpoint refuses the member as it is configured, so that no later batch can be
    /// answered either: a redirect (not followed: the base URL is wrong), any other 4xx, or a call
    /// the library refused.
    pub fn refusal(&self) -> bool {
        match self {
            ProviderError::Http { status, .. } => (300..=499).contains(status) && !self.retryable(),
            ProviderError::Other(_) => true,
            _ => false,
        }
    }

    /// Whether the refusal may mean the context is longer than the model takes: 400, 413 or 422,
    /// the statuses providers give it. The body that would say so is never read.
    pub fn may_be_too_long(&self) -> bool {
        matches!(
            self,
            ProviderError::Http {
                status: 400 | 413 | 422,
                ..
            }
        )
    }

    /// The HTTP status of a refusal or a failure, when the provider answered with one.
    pub fn status(&self) -> Option<u16> {
        match self {
            ProviderError::Http { status, .. } => Some(*status),
            _ => None,
        }
    }

    /// The wait the provider asked for, at most [`MAX_RETRY_AFTER`].
    pub fn retry_after(&self) -> Option<Duration> {
        match self {
            ProviderError::Http {
                retry_after: Some(wait),
                ..
            } => Some((*wait).min(MAX_RETRY_AFTER)),
            _ => None,
        }
    }

    /// What the provider counted for a call it answered, and so billed, without an answer.
    pub fn usage(&self) -> Option<Usage> {
        match self {
            ProviderError::Empty { usage, .. } => Some(*usage),
            _ => None,
        }
    }

    /// A short name for the report.
    pub fn kind(&self) -> &'static str {
        match self {
            ProviderError::Http { .. } => "http",
            ProviderError::Timeout => "timeout",
            ProviderError::Transport(_) => "transport",
            ProviderError::BadResponse(_) => "bad_response",
            ProviderError::Empty { cut: true, .. } => "output_limit",
            ProviderError::Empty { .. } => "empty",
            ProviderError::Other(_) => "refused",
        }
    }
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProviderError::Http { status, .. } if (300..=399).contains(status) => write!(
                f,
                "the provider answered HTTP {status}, a redirect, which is not followed: check the base URL"
            ),
            ProviderError::Http { status, .. } => write!(f, "the provider answered HTTP {status}"),
            ProviderError::Timeout => f.write_str("the provider did not answer in time"),
            ProviderError::Transport(how) => write!(f, "the provider could not be reached ({how})"),
            ProviderError::BadResponse(why) => {
                write!(f, "the provider's answer could not be read ({why})")
            }
            ProviderError::Empty { cut: true, .. } => f.write_str(
                "the model spent its output limit before writing an answer: raise --max-tokens (and the profile's --max-output)",
            ),
            ProviderError::Empty { .. } => f.write_str("the provider returned no text"),
            ProviderError::Other(why) => write!(f, "the provider could not be called: {why}"),
        }
    }
}

/// The tokens the provider counted for one call, as it reported them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Usage {
    /// Every input token, cached ones included.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completion_tokens: Option<u64>,
    /// Input tokens read from the provider's cache.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cached_tokens: Option<u64>,
    /// Input tokens written into the provider's cache.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_creation_tokens: Option<u64>,
    /// Output tokens spent on reasoning the answer does not show.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_tokens: Option<u64>,
}

/// One answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub text: String,
    /// The provider echoed the configured credential or image data. Its text was withheld.
    pub withheld: bool,
    /// The provider stopped at the output limit.
    pub truncated: bool,
    /// The model the provider says answered, when it differs from the requested one.
    pub provider_model: Option<String>,
    /// The model the provider says answered, whenever it reports one.
    pub reported_model: Option<String>,
    /// The provider a gateway says served the answer, when it names one (OpenRouter).
    pub reported_provider: Option<String>,
    pub usage: Usage,
}

/// One model advertised by a remote endpoint (`GET <base_url>models`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoteModel {
    pub id: String,
    pub provider: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub context_window: Option<u64>,
    pub max_output_tokens: Option<u64>,
}

/// Models returned by an endpoint, with whether pagination was capped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoteModelsPage {
    pub models: Vec<RemoteModel>,
    /// True when the server reported more pages past our pagination ceiling.
    pub truncated: bool,
}

/// A model reached through one endpoint profile. It holds the key in memory only; `Debug` is not
/// implemented, so it cannot be printed.
pub struct Model {
    client: Client,
    target: ServiceTarget,
    model: String,
    key: Option<String>,
    /// The output limit's name in an `openai-chat` request, when the profile names one.
    output_field: Option<OutputField>,
    schema_mode: SchemaMode,
    /// The profile's fields for every request body, already checked.
    extra_body: Option<profile::ExtraBody>,
    system_mode: super::plan::SystemMode,
}

// One table for profile serialization, CLI discovery and explicit SDK dispatch. The first
// two names predate provider-specific protocols. Also accept the SDK's lowercase spellings.
macro_rules! protocols {
    ($($variant:ident => $adapter:ident, $name:literal $(| $alias:literal)*;)+) => {
        /// An explicitly selected endpoint adapter. The model name never selects a provider.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        pub enum Protocol {
            $(#[serde(rename = $name $(, alias = $alias)*)] $variant,)+
        }

        impl Protocol {
            pub const ALL: [Self; [$($name),+].len()] = [$(Self::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $name,)+ }
            }

            pub fn parse(text: &str) -> Option<Self> {
                match text {
                    $($name $(| $alias)* => Some(Self::$variant),)+
                    _ => None,
                }
            }

            fn adapter(self) -> AdapterKind {
                match self { $(Self::$variant => AdapterKind::$adapter,)+ }
            }
        }
    };
}

protocols! {
    OpenaiChat => OpenAI, "openai-chat" | "openai";
    OpenaiResponses => OpenAIResp, "openai-responses" | "openai_resp";
    Gemini => Gemini, "gemini";
    GeminiIx => GeminiIx, "gemini-ix" | "gemini_ix" | "gemini-interactions";
    Anthropic => Anthropic, "anthropic";
    Fireworks => Fireworks, "fireworks";
    Together => Together, "together";
    Groq => Groq, "groq";
    Aihubmix => Aihubmix, "aihubmix";
    Kimi => Kimi, "kimi";
    Mimo => Mimo, "mimo";
    Moonshot => Moonshot, "moonshot";
    Nebius => Nebius, "nebius";
    Xai => Xai, "xai";
    DeepSeek => DeepSeek, "deepseek";
    Mistral => Mistral, "mistral";
    Zai => Zai, "zai";
    BigModel => BigModel, "bigmodel";
    Aliyun => Aliyun, "aliyun";
    QwenCloud => QwenCloud, "qwen-cloud" | "qwen_cloud";
    Baidu => Baidu, "baidu";
    Cohere => Cohere, "cohere";
    Ollama => Ollama, "ollama";
    OllamaCloud => OllamaCloud, "ollama-cloud" | "ollama_cloud";
    Omlx => Omlx, "omlx";
    Vertex => Vertex, "vertex";
    GithubCopilot => GithubCopilot, "github-copilot" | "github_copilot";
    OpenCodeGo => OpenCodeGo, "opencode-go" | "opencode_go";
    BedrockApi => BedrockApi, "bedrock-api" | "bedrock_api";
    OpenRouter => OpenRouter, "openrouter" | "open_router" | "open-router";
    AtlasCloud => AtlasCloud, "atlascloud";
    Requesty => Requesty, "requesty";
    ApiRoute => ApiRoute, "api-route" | "api_route";
    Heabsy => Heabsy, "heabsy";
    Runcrate => Runcrate, "runcrate";
    CloudGpu => CloudGpu, "cloudgpu";
    Cheapaimodel => Cheapaimodel, "cheapaimodel";
    StandardCompute => StandardCompute, "standardcompute";
    UberLlm => UberLlm, "uberllm";
    Llmtr => Llmtr, "llmtr";
    Morse => Morse, "morse";
    MiniMax => MiniMax, "minimax";
}

impl Protocol {
    /// Match the selected SDK builder's suffix parsing when no effort is supplied.
    /// Native Ollama, Cohere, Converse and OpenCode Go Messages send literal IDs.
    pub(super) fn rewrites_suffix(self, model: &str) -> bool {
        match self {
            Self::Ollama | Self::OllamaCloud | Self::Cohere | Self::BedrockApi => false,
            Self::OpenCodeGo if model.to_ascii_lowercase().starts_with("minimax-") => false,
            Self::Gemini | Self::Vertex if !model.starts_with("claude") => model
                .rsplit_once('-')
                .is_some_and(|(_, suffix)| valid_effort(suffix)),
            _ => ReasoningEffort::from_model_name(model).1 != model,
        }
    }

    /// These adapters replace the supplied endpoint in genai 0.7.7. Refuse mismatches
    /// before a request can send credentials or prompts to an unexpected host.
    pub(crate) fn fixed_base_url(self) -> Option<&'static str> {
        match self {
            Self::Baidu => Some("https://qianfan.baidubce.com/v2/"),
            Self::Zai => Some("https://api.z.ai/api/paas/v4/"),
            _ => None,
        }
    }
}

fn count(value: Option<i32>) -> Option<u64> {
    value.and_then(|n| u64::try_from(n).ok())
}

pub(super) fn build_http_client(
    base_url: &str,
    timeout: Duration,
) -> Result<reqwest::Client, ProviderError> {
    // A redirect is not followed, so a key is never sent to a host the profile does not name.
    // The proxy variables are honoured for another computer; a server on this one is reached
    // directly: a proxy cannot reach it, and a key would cross the proxy in clear over `http`.
    let mut http = reqwest::Client::builder()
        .user_agent(concat!("mukade/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(CONNECT_TIMEOUT.min(timeout))
        .redirect(reqwest::redirect::Policy::none());
    if timeout != Duration::MAX {
        http = http.timeout(timeout);
    }
    if profile::is_local(base_url) {
        http = http.no_proxy();
    }
    http.build()
        .map_err(|_| ProviderError::Other("no HTTP client could be made"))
}

impl Model {
    /// The model of a checked profile, with its key (`None`: the endpoint takes none) and the
    /// longest a call may take.
    pub fn new(
        endpoint: &Endpoint,
        key: Option<String>,
        timeout: Duration,
    ) -> Result<Self, ProviderError> {
        endpoint.check_request_fields().map_err(|_| {
            ProviderError::Other("extra_body conflicts with fields set by this protocol")
        })?;
        Self::for_target(
            endpoint.protocol,
            &endpoint.base_url,
            &endpoint.model,
            key,
            endpoint.output_field,
            timeout,
        )
        .map(|model| {
            model
                .with_extra_body(endpoint.extra_body.clone())
                .with_system_mode(endpoint.system_mode)
        })
    }

    /// One model reached at a checked `base_url` with `protocol`, `model`, optional `key`,
    /// optional `output_field` (`openai-chat` only) and `timeout` (`Duration::MAX`: no deadline).
    pub fn for_target(
        protocol: Protocol,
        base_url: &str,
        model: &str,
        key: Option<String>,
        output_field: Option<OutputField>,
        timeout: Duration,
    ) -> Result<Self, ProviderError> {
        if protocol.fixed_base_url().is_some_and(|url| url != base_url) {
            return Err(ProviderError::Other("the adapter cannot use this base URL"));
        }
        let http = build_http_client(base_url, timeout)?;
        let client = Client::builder()
            .with_reqwest(http)
            .build()
            .map_err(|_| ProviderError::Other("the provider library could not be set up"))?;
        // The target is given whole on every call: nothing is inferred from the model's name and
        // no default key variable is read.
        let target = ServiceTarget {
            endpoint: BaseUrl::from_owned(base_url.to_string()),
            auth: match &key {
                Some(key) => AuthData::from_single(key.clone()),
                None if matches!(protocol, Protocol::OpenaiChat | Protocol::OpenaiResponses) => {
                    AuthData::from_single(NO_KEY)
                }
                None => AuthData::None,
            },
            model: ModelIden::new(protocol.adapter(), model),
        };
        Ok(Self {
            client,
            target,
            model: model.to_string(),
            key,
            output_field: output_field.filter(|_| protocol == Protocol::OpenaiChat),
            schema_mode: SchemaMode::Strict,
            extra_body: None,
            system_mode: super::plan::SystemMode::Native,
        })
    }

    /// Where the system prompt travels (`None`: in the system role).
    pub(crate) fn with_system_mode(mut self, mode: Option<super::plan::SystemMode>) -> Self {
        self.system_mode = mode.unwrap_or_default();
        self
    }

    /// The fields a checked profile adds to every request body.
    pub(crate) fn with_extra_body(mut self, body: Option<profile::ExtraBody>) -> Self {
        self.extra_body = body.filter(|body| !body.is_empty());
        self
    }

    pub(crate) fn with_schema_mode(mut self, mode: Option<SchemaMode>) -> Self {
        self.schema_mode = mode.unwrap_or(SchemaMode::Strict);
        self
    }

    /// The model's id, as the profile names it.
    pub fn name(&self) -> &str {
        &self.model
    }

    pub(super) fn contains_key(&self, text: &str) -> bool {
        self.key
            .as_deref()
            .is_some_and(|key| !key.is_empty() && text.contains(key))
    }

    /// One answer to `context`, with at most `max_tokens` of output. The context is already
    /// masked ([`super::context`]).
    pub async fn ask(&self, context: &Context, max_tokens: u32) -> Result<Reply, ProviderError> {
        self.ask_with(context, Some(max_tokens), None).await
    }

    /// One answer to `context`, with optional output token limit and reasoning effort keyword.
    pub async fn ask_with(
        &self,
        context: &Context,
        max_tokens: Option<u32>,
        effort: Option<&str>,
    ) -> Result<Reply, ProviderError> {
        self.ask_with_schema(context, max_tokens, effort, None)
            .await
    }

    /// One answer to `context`, with optional output token limit, reasoning effort, and strict
    /// JSON Schema structured output constraint.
    pub async fn ask_with_schema(
        &self,
        context: &Context,
        max_tokens: Option<u32>,
        effort: Option<&str>,
        schema: Option<&ResponseSchema>,
    ) -> Result<Reply, ProviderError> {
        let mut conversation = self.start_conversation(context, &[], max_tokens, effort, schema)?;
        match self.step(&mut conversation).await? {
            TurnOutcome::Final(reply) => Ok(reply),
            TurnOutcome::ToolCalls { .. } => {
                Err(ProviderError::BadResponse("unexpected tool call"))
            }
        }
    }

    /// All checks that can be made without starting or contacting an MCP server.
    /// Also used by direct callers of start_conversation.
    pub(crate) fn validate_options(
        &self,
        tools: bool,
        max_tokens: Option<u32>,
        effort: Option<&str>,
        schema: bool,
    ) -> Result<(), &'static str> {
        let model = &self.target.model;
        let adapter = model.adapter_kind;
        let go_messages = adapter == AdapterKind::OpenCodeGo && uses_messages(model);
        if tools && adapter == AdapterKind::Cohere {
            return Err("the Cohere v1 adapter does not send tools");
        }
        if schema
            && self.schema_mode == SchemaMode::Strict
            && (matches!(adapter, AdapterKind::Cohere | AdapterKind::BedrockApi) || go_messages)
        {
            return Err("this adapter does not send JSON schemas for this model");
        }
        let Some(effort) = effort else { return Ok(()) };
        let effort = ReasoningEffort::from_keyword(effort).ok_or("unsupported reasoning effort")?;
        if adapter == AdapterKind::Cohere || go_messages {
            return Err("this adapter does not send reasoning effort for this model");
        }
        if matches!(
            adapter,
            AdapterKind::Gemini | AdapterKind::GeminiIx | AdapterKind::Vertex
        ) && self.model.starts_with("gemini-4-hydrogen")
            && matches!(effort, ReasoningEffort::Zero | ReasoningEffort::Minimal)
        {
            return Err("Gemini 4 Hydrogen needs at least low reasoning effort");
        }
        if adapter == AdapterKind::BedrockApi {
            let (publisher, name) = bedrock_model(&self.model);
            match publisher {
                "openai" => return Ok(()),
                "amazon" => {
                    if max_tokens.is_some()
                        && matches!(
                            effort,
                            ReasoningEffort::High | ReasoningEffort::XHigh | ReasoningEffort::Max
                        )
                    {
                        return Err("Bedrock Nova cannot combine high effort with an output limit");
                    }
                    if !name.starts_with("nova-2") && !matches!(effort, ReasoningEffort::Zero) {
                        return Err(
                            "only Nova 2 models support this Bedrock reasoning configuration",
                        );
                    }
                    return Ok(());
                }
                "anthropic" => return validate_thinking(name, &effort, max_tokens, true),
                _ => {
                    return Err(
                        "the Bedrock adapter does not send reasoning effort for this publisher",
                    );
                }
            }
        }
        if uses_messages(model) {
            return validate_thinking(&self.model, &effort, max_tokens, false);
        }
        Ok(())
    }

    /// Prepare a conversation with optional tools and strict JSON Schema constraint.
    pub fn start_conversation(
        &self,
        context: &Context,
        tools: &[ToolDef],
        max_tokens: Option<u32>,
        effort: Option<&str>,
        schema: Option<&ResponseSchema>,
    ) -> Result<Conversation, ProviderError> {
        let model = &self.target.model;
        let adapter = model.adapter_kind;
        self.validate_options(!tools.is_empty(), max_tokens, effort, schema.is_some())
            .map_err(ProviderError::Other)?;
        if tools.iter().any(|tool| reserved_tool(model, &tool.name)) {
            return Err(ProviderError::Other(
                "an MCP tool name is reserved for a provider-hosted tool",
            ));
        }
        let messages: Vec<ChatMessage> = context
            .turns
            .iter()
            .map(|turn| match turn.role {
                TurnRole::User => ChatMessage::user(turn.text.as_str()),
                TurnRole::Assistant => ChatMessage::assistant(turn.text.as_str()),
            })
            .collect();
        // Interactions defaults to server-side storage. Tool rounds replay our in-memory
        // messages, so neither it nor Responses needs a stored conversation.
        let mut request = ChatRequest::new(messages).with_store(false);
        let mut system = context.system.clone();
        if !tools.is_empty() {
            let genai_tools: Vec<GenaiTool> = tools
                .iter()
                .map(|def| {
                    let mut tool = GenaiTool::new(GenaiToolName::Custom(def.name.clone()))
                        .with_schema(def.schema.clone());
                    if let Some(description) = &def.description {
                        tool = tool.with_description(description.clone());
                    }
                    tool
                })
                .collect();
            request = request.with_tools(genai_tools);
        }
        // The output limit under the name the profile gives it, or the one the library chooses.
        let mut options = ChatOptions::default();
        if adapter == AdapterKind::OpenCodeGo {
            // Both OpenCode Go APIs require one session across all tool turns (#421).
            options = options.with_extra_headers((
                "x-opencode-session",
                format!("ses_{}", uuid::Uuid::new_v4()),
            ));
        }
        // Interactions reads its turns from the raw body; an OpenAI-compatible gateway names there
        // the provider that answered (OpenRouter's `provider`).
        if matches!(adapter, AdapterKind::GeminiIx | AdapterKind::OpenAI) {
            options = options.with_capture_raw_body(true);
        }
        // `with_extra_body` replaces: the profile's fields and the output limit go in one object.
        let mut body = self.extra_body.clone().unwrap_or_default();
        if let Some(limit) = max_tokens {
            match self.output_field {
                Some(field) => {
                    body.insert(field.as_str().into(), limit.into());
                }
                None => options = options.with_max_tokens(limit),
            }
        }
        if !body.is_empty() {
            options = options.with_extra_body(serde_json::Value::Object(body));
        }
        if let Some(effort) = effort {
            let parsed = ReasoningEffort::from_keyword(effort)
                .ok_or(ProviderError::Other("unsupported reasoning effort"))?;
            let preserve_reasoning = !tools.is_empty() && !matches!(parsed, ReasoningEffort::Zero);
            options = options.with_reasoning_effort(parsed);
            if preserve_reasoning {
                options = options.with_capture_reasoning_content(true);
            }
        }
        if let Some(schema) = schema {
            if !valid_schema_name(&schema.name) {
                return Err(ProviderError::Other("invalid schema name"));
            }
            match self.schema_mode {
                SchemaMode::Strict => {
                    options = options.with_response_format(ChatResponseFormat::JsonSpec(
                        JsonSpec::new(schema.name.clone(), schema.schema.clone()),
                    ));
                }
                SchemaMode::Tool => {
                    if !tools.is_empty() {
                        return Err(ProviderError::Other(
                            "forced schema tool conflicts with MCP",
                        ));
                    }
                    let tool = GenaiTool::new(GenaiToolName::Custom(SCHEMA_TOOL.into()))
                        .with_schema(schema.schema.clone());
                    request = request.with_tools(vec![tool]);
                    options = options.with_tool_choice(genai::chat::ToolChoice::tool(SCHEMA_TOOL));
                }
                SchemaMode::Json | SchemaMode::Prompt => {
                    if self.schema_mode == SchemaMode::Json {
                        options = options.with_response_format(ChatResponseFormat::JsonMode);
                    }
                    system = format!(
                        "{}\nReturn only JSON matching this schema.\n{}",
                        context.system, schema.schema
                    );
                }
                SchemaMode::Auto => return Err(ProviderError::Other("unresolved schema mode")),
            }
        }
        if !system.is_empty() {
            request = match self.system_mode {
                super::plan::SystemMode::Native => request.with_system(system),
                super::plan::SystemMode::Prepended => prepended_system(request, &system),
            };
        }
        let history = match adapter {
            AdapterKind::Ollama | AdapterKind::OllamaCloud => ToolHistory::SeparateResults,
            AdapterKind::GeminiIx if !tools.is_empty() => {
                ToolHistory::Interactions(interactions::History::new(&request))
            }
            _ => ToolHistory::Standard,
        };
        Ok(Conversation {
            history,
            request,
            options,
            vision: None,
            budget: None,
        })
    }

    /// Execute one provider turn of `conversation`. When the model emits tool calls, the
    /// assistant turn (with any provider reasoning/signature blocks intact) is appended to
    /// `conversation` and [`TurnOutcome::ToolCalls`] is returned.
    pub async fn step(
        &self,
        conversation: &mut Conversation,
    ) -> Result<TurnOutcome, ProviderError> {
        // Override only the Interactions input on continuation. genai still handles
        // authentication, the system instruction, tools, schema, budget and response.
        let continuation;
        let (request, options) = match &conversation.history {
            ToolHistory::Interactions(history) if history.has_calls() => {
                let more = history.continuation(conversation.vision.as_mut());
                let body = merged_body(conversation.options.extra_body.as_ref(), more);
                continuation = conversation.options.clone().with_extra_body(body);
                (conversation.request.clone(), &continuation)
            }
            _ => (
                conversation.next_request(&self.target.model),
                &conversation.options,
            ),
        };
        let mut response = self
            .client
            .exec_chat(self.target.clone(), request, Some(options))
            // The SDK traces raw response bodies on both success and refusal.
            .with_subscriber(tracing::Dispatch::none())
            .await
            .map_err(map_error)?;
        let truncated = response
            .stop_reason
            .as_ref()
            .is_some_and(|reason| reason.is_max_tokens());
        // A name, as the provider reports it: only the characters of a model id, and short.
        let raw_model = response.provider_model_iden.model_name.to_string();
        let image_echo =
            |s: &str| conversation.vision.is_some() && super::vision::contains_image(s);
        let reported_model = (!self.contains_key(&raw_model) && !image_echo(&raw_model))
            .then(|| {
                raw_model
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || "._:/@+-".contains(*c))
                    .take(MAX_PROVIDER_MODEL)
                    .collect::<String>()
            })
            .filter(|name| !name.is_empty() && !self.contains_key(name));
        let provider_model = reported_model.clone().filter(|name| *name != self.model);
        let reported_provider = self.reported_provider(response.captured_raw_body.as_ref());
        let usage = Usage {
            prompt_tokens: count(response.usage.prompt_tokens),
            completion_tokens: count(response.usage.completion_tokens),
            cached_tokens: count(
                response
                    .usage
                    .prompt_tokens_details
                    .as_ref()
                    .and_then(|details| details.cached_tokens),
            ),
            cache_creation_tokens: count(
                response
                    .usage
                    .prompt_tokens_details
                    .as_ref()
                    .and_then(|details| details.cache_creation_tokens),
            ),
            reasoning_tokens: count(
                response
                    .usage
                    .completion_tokens_details
                    .as_ref()
                    .and_then(|details| details.reasoning_tokens),
            ),
        };
        let calls: Vec<ToolCall> = response
            .tool_calls()
            .into_iter()
            .map(|call| ToolCall {
                call_id: call.call_id.clone(),
                name: call.fn_name.clone(),
                arguments: call.fn_arguments.clone(),
            })
            .collect();
        if truncated && !calls.is_empty() {
            return Err(ProviderError::Empty { cut: true, usage });
        }
        if !accepted_turn(&self.target.model, &response, truncated, !calls.is_empty()) {
            return Err(ProviderError::BadResponse(
                "the provider refused or did not finish the turn",
            ));
        }
        // The synthetic output tool never enters MCP. Its arguments go through
        // the same key checks and local schema validation as a textual answer.
        if self.schema_mode == SchemaMode::Tool {
            let [call] = calls.as_slice() else {
                return Err(ProviderError::BadResponse(
                    "expected exactly one structured response",
                ));
            };
            if call.name != SCHEMA_TOOL || !call.arguments.is_object() {
                return Err(ProviderError::BadResponse("unexpected structured response"));
            }
            let mut text = call.arguments.to_string();
            let withheld = self.contains_key(&text);
            if withheld {
                text.clear();
            }
            return Ok(TurnOutcome::Final(Reply {
                text,
                withheld,
                truncated,
                provider_model,
                reported_model,
                reported_provider,
                usage,
            }));
        }
        if !calls.is_empty() {
            // Check the actual continuation before handing any calls to MCP.
            let body = response.captured_raw_body.take();
            let assistant = response.into_assistant_message_for_tool_use().ok_or(
                ProviderError::BadResponse("missing assistant tool call message"),
            )?;
            let unsafe_history =
                conversation.vision.is_some() && assistant.content.iter().any(replays_image);
            if unsafe_history
                || calls.iter().any(|call| {
                    self.contains_key(&call.call_id)
                        || self.contains_key(&call.name)
                        || serde_json::to_string(&call.arguments)
                            .is_ok_and(|raw| self.contains_key(&raw))
                })
            {
                return Ok(TurnOutcome::Final(Reply {
                    text: String::new(),
                    withheld: true,
                    truncated,
                    provider_model,
                    reported_model,
                    reported_provider,
                    usage,
                }));
            }
            if let ToolHistory::Interactions(history) = &mut conversation.history {
                history.push_turn(body, self, conversation.vision.is_some())?;
            } else {
                conversation.request.messages.push(assistant);
            }
            return Ok(TurnOutcome::ToolCalls {
                calls,
                reported_model,
                usage,
            });
        }
        // Every text part: an Anthropic answer may come in several blocks.
        let raw = response.into_texts().join("\n\n");
        let withheld = self.contains_key(&raw) || image_echo(&raw);
        let text = if withheld {
            String::new()
        } else {
            without_thinking(&raw)
        };
        if !withheld && !text.chars().any(|c| !c.is_whitespace() && !c.is_control()) {
            return Err(ProviderError::Empty {
                cut: truncated,
                usage,
            });
        }
        Ok(TurnOutcome::Final(Reply {
            text,
            withheld,
            truncated,
            provider_model,
            reported_model,
            reported_provider,
            usage,
        }))
    }

    /// The provider a gateway says served the answer (OpenRouter's top-level `provider`), as a
    /// short name; never anything holding the key.
    fn reported_provider(&self, body: Option<&serde_json::Value>) -> Option<String> {
        let raw = body?.get("provider")?.as_str()?;
        let name: String = raw
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || " ._:/@+-".contains(*c))
            .take(MAX_PROVIDER_MODEL)
            .collect();
        let name = name.trim();
        (!name.is_empty() && !self.contains_key(raw) && !self.contains_key(name))
            .then(|| name.to_string())
    }
}

/// `request` with `system` ahead of the text of its first user turn (a turn of its own when it has
/// none), for a model that refuses or ignores the system role.
fn prepended_system(mut request: ChatRequest, system: &str) -> ChatRequest {
    let first_user = request
        .messages
        .iter()
        .position(|message| message.role == ChatRole::User);
    match first_user.and_then(|at| {
        let text = request.messages[at].content.joined_texts()?;
        Some((at, text))
    }) {
        Some((at, text)) => {
            request.messages[at] = ChatMessage::user(crate::ask::prepend_system(system, &text));
        }
        None => request.messages.insert(0, ChatMessage::user(system)),
    }
    request
}

/// `more`'s fields over `base`'s, both request-body objects (`more` whole when either is not one).
fn merged_body(base: Option<&serde_json::Value>, more: serde_json::Value) -> serde_json::Value {
    match (base, more) {
        (Some(serde_json::Value::Object(base)), serde_json::Value::Object(more)) => {
            let mut body = base.clone();
            body.extend(more);
            serde_json::Value::Object(body)
        }
        (_, more) => more,
    }
}

// A 200 response may still be a refusal, a failed job or an unfinished turn.
// Some APIs, e.g. native Ollama, omit the stop reason on valid tool turns.
fn accepted_turn(
    model: &ModelIden,
    response: &genai::chat::ChatResponse,
    truncated: bool,
    calls: bool,
) -> bool {
    use genai::chat::StopReason;
    let reason = response.stop_reason.as_ref().map(StopReason::raw);
    match model.adapter_kind {
        AdapterKind::GeminiIx => interactions::accepted(
            response.captured_raw_body.as_ref(),
            reason,
            truncated,
            calls,
        ),
        // generateContent legitimately ends a function call with STOP.
        AdapterKind::Gemini | AdapterKind::Vertex if !uses_messages(model) => {
            truncated || reason == Some("STOP")
        }
        AdapterKind::OpenAIResp => truncated || reason == Some("completed"),
        AdapterKind::BedrockApi if calls => reason == Some("tool_use"),
        _ => {
            !matches!(response.stop_reason, Some(StopReason::ContentFilter(_)))
                && !matches!(
                    reason,
                    Some(
                        "failed"
                            | "cancelled"
                            | "in_progress"
                            | "queued"
                            | "error"
                            | "ERROR"
                            | "guardrail_intervened"
                            | "content_filtered"
                    )
                )
        }
    }
}

/// Check the exact parts the SDK would replay, without serializing the history.
fn replays_image(part: &ContentPart) -> bool {
    use super::vision::{contains_image, json_contains_image};
    match part {
        ContentPart::Text(s)
        | ContentPart::ReasoningContent(s)
        | ContentPart::ThoughtSignature(s) => contains_image(s),
        ContentPart::Custom(part) => json_contains_image(part.data()),
        ContentPart::ToolCall(call) => {
            contains_image(&call.call_id)
                || contains_image(&call.fn_name)
                || json_contains_image(&call.fn_arguments)
                || call
                    .thought_signatures
                    .iter()
                    .flatten()
                    .any(|s| contains_image(s))
        }
        // Neither is a valid assistant tool-use continuation here.
        ContentPart::Binary(_) | ContentPart::ToolResponse(_) => true,
    }
}

pub(crate) use mukade_model_registry::is_safe_display_char;

/// Keep discovery on the configured host, including any OpenAI deployment query.
pub(crate) fn models_url(
    protocol: Protocol,
    base_url: &str,
) -> Result<reqwest::Url, ProviderError> {
    let mut url = reqwest::Url::parse(base_url)
        .map_err(|_| ProviderError::Other("the endpoint's address could not be used"))?;
    let suffix = match protocol {
        Protocol::Vertex | Protocol::BedrockApi => {
            return Err(ProviderError::Other(
                "this inference endpoint has no model list, use the provider's catalog and --model",
            ));
        }
        Protocol::Ollama | Protocol::OllamaCloud => "api/tags",
        Protocol::GithubCopilot if url.path().trim_end_matches('/') == "/inference" => {
            url.set_path("/catalog/models");
            return Ok(url);
        }
        _ => "models",
    };
    url.set_path(&format!("{}/{suffix}", url.path().trim_end_matches('/')));
    Ok(url)
}

/// Read an HTTP response body up to `max_bytes`, failing without buffering past the ceiling.
pub(super) async fn read_bounded_body(
    mut response: reqwest::Response,
    max_bytes: usize,
) -> Result<Vec<u8>, ProviderError> {
    if response
        .content_length()
        .is_some_and(|len| len > max_bytes as u64)
    {
        return Err(ProviderError::BadResponse("response too large"));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| map_reqwest_error(&error))?
    {
        if bytes.len().saturating_add(chunk.len()) > max_bytes {
            return Err(ProviderError::BadResponse("response too large"));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// Query the endpoint itself for models, without SDK defaults or curated model lists.
/// No redirect is followed, loopback skips proxies, error response bodies are never read,
/// response size is bounded, control/bidi characters are sanitized, and any text containing
/// the configured key is dropped.
pub async fn list_models(
    protocol: Protocol,
    base_url: &str,
    key: Option<&str>,
    timeout: Duration,
) -> Result<RemoteModelsPage, ProviderError> {
    let listing = list_pages(protocol, base_url, key, timeout);
    if timeout == Duration::MAX {
        return listing.await;
    }
    tokio::time::timeout(timeout, listing)
        .await
        .map_err(|_| ProviderError::Timeout)?
}

// A single deadline covers all pages, including reading each response body.
async fn list_pages(
    protocol: Protocol,
    base_url: &str,
    key: Option<&str>,
    timeout: Duration,
) -> Result<RemoteModelsPage, ProviderError> {
    let http = build_http_client(base_url, timeout)?;
    let base = models_url(protocol, base_url)?;
    let google = matches!(protocol, Protocol::Gemini | Protocol::GeminiIx);
    let messages = matches!(protocol, Protocol::Anthropic | Protocol::MiniMax);
    let named = google
        || matches!(
            protocol,
            Protocol::Ollama | Protocol::OllamaCloud | Protocol::Cohere
        );
    let contains_key = |text: &str| key.is_some_and(|k| !k.is_empty() && text.contains(k));
    let clean_id = |value: Option<&Value>| -> Option<String> {
        let raw = value.and_then(Value::as_str)?;
        let raw = if google {
            raw.strip_prefix("models/").unwrap_or(raw)
        } else {
            raw
        };
        if !mukade_model_registry::valid_id(raw)
            || profile::check_target_model(protocol, raw).is_err()
            || contains_key(raw)
        {
            return None;
        }
        Some(raw.to_string())
    };
    let clean_text = |value: Option<&Value>| -> Option<String> {
        let raw = value.and_then(Value::as_str)?;
        if contains_key(raw) {
            return None;
        }
        mukade_model_registry::clean_text(raw).filter(|text| !contains_key(text))
    };

    let mut models = Vec::new();
    let mut after_id: Option<String> = None;
    let mut seen_cursors = std::collections::HashSet::new();
    let mut truncated = false;

    for page in 0..MAX_MODEL_PAGES {
        let mut url = base.clone();
        if messages {
            url.query_pairs_mut().append_pair("limit", "1000");
        }
        if let Some(cursor) = &after_id {
            let param = if google {
                "pageToken"
            } else if protocol == Protocol::Cohere {
                "page_token"
            } else {
                "after_id"
            };
            url.query_pairs_mut().append_pair(param, cursor);
        }
        let mut request = http.get(url);
        if messages {
            request = request.header("anthropic-version", ANTHROPIC_VERSION);
        }
        if protocol == Protocol::GithubCopilot {
            request = request.header("accept", "application/vnd.github+json");
        }
        if let Some(key) = key {
            request = match protocol {
                Protocol::Anthropic | Protocol::MiniMax => request.header("x-api-key", key),
                Protocol::Gemini | Protocol::GeminiIx => request.header("x-goog-api-key", key),
                Protocol::Ollama => request,
                _ => request.bearer_auth(key),
            };
        }
        let response = request
            .send()
            .await
            .map_err(|error| map_reqwest_error(&error))?;
        let status = response.status();
        if !status.is_success() {
            let retry_after = retry_after_header(response.headers());
            return Err(ProviderError::Http {
                status: status.as_u16(),
                retry_after,
            });
        }
        let bytes = read_bounded_body(response, MAX_MODELS_BODY).await?;
        let body: Value = serde_json::from_slice(&bytes)
            .map_err(|_| ProviderError::BadResponse("invalid JSON"))?;
        let items = if protocol == Protocol::GithubCopilot && body.is_array() {
            body.as_array()
        } else {
            body.get(if named { "models" } else { "data" })
                .and_then(Value::as_array)
        }
        .ok_or(ProviderError::BadResponse("unexpected shape"))?;
        for item in items {
            if models.len() >= MAX_MODELS_COUNT {
                truncated = true;
                break;
            }
            let Some(id) = clean_id(item.get(if named { "name" } else { "id" })) else {
                continue;
            };
            let provider = clean_text(item.get("owned_by").or_else(|| item.get("publisher")));
            let name = clean_text(
                item.get("display_name")
                    .or_else(|| item.get("displayName"))
                    .or_else(|| item.get("name")),
            );
            let description = clean_text(item.get("description"));
            let context_window = item
                .get("context_length")
                .or_else(|| item.get("context_window"))
                .or_else(|| item.get("max_model_len"))
                .or_else(|| item.get("contextLength"))
                .and_then(Value::as_u64);
            let max_output_tokens = item
                .get("max_output_tokens")
                .or_else(|| item.get("outputTokenLimit"))
                .or_else(|| item.pointer("/top_provider/max_completion_tokens"))
                .and_then(Value::as_u64);
            models.push(RemoteModel {
                id,
                provider,
                name,
                description,
                context_window,
                max_output_tokens,
            });
        }
        if truncated {
            break;
        }
        let next_cursor = if messages && body.get("has_more").and_then(Value::as_bool) == Some(true)
        {
            // A missing cursor despite has_more is a truncated response.
            body.get("last_id")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
        } else if google || protocol == Protocol::Cohere {
            let field = if google {
                "nextPageToken"
            } else {
                "next_page_token"
            };
            let Some(token) = body
                .get(field)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            else {
                break;
            };
            Some(token)
        } else {
            break;
        };
        match next_cursor {
            Some(cursor)
                if page + 1 < MAX_MODEL_PAGES && seen_cursors.insert(cursor.to_string()) =>
            {
                after_id = Some(cursor.to_string());
            }
            _ => {
                truncated = true;
                break;
            }
        }
    }
    Ok(RemoteModelsPage { models, truncated })
}

/// The answer without the reasoning a model may write before it, the same for every protocol: a
/// text that starts with `<think>` loses everything up to the first `</think>`, and is nothing
/// when that never comes (the limit cut the reasoning). The tags elsewhere stay as they are.
fn without_thinking(text: &str) -> String {
    let Some(thinking) = text.trim_start().strip_prefix("<think>") else {
        return text.to_string();
    };
    match thinking.split_once("</think>") {
        Some((_, answer)) => answer.trim_start().to_string(),
        None => String::new(),
    }
}

/// `Retry-After` in whole seconds; the HTTP-date form is not read.
fn retry_after_header(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    headers
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
}

fn retry_after(error: &genai::Error) -> Option<Duration> {
    retry_after_header(error.headers()?)
}

fn map_reqwest_error(error: &reqwest::Error) -> ProviderError {
    if error.is_timeout() {
        ProviderError::Timeout
    } else if error.is_builder() {
        ProviderError::Other("the request could not be built; check the key")
    } else if error.is_connect() {
        ProviderError::Transport("connection failed")
    } else {
        ProviderError::Transport("request failed")
    }
}

/// The library's error as a reason of mukade's own. Nothing of the error's text is kept.
fn map_error(error: genai::Error) -> ProviderError {
    use genai::Error as G;
    use genai::webc::Error as W;
    if let Some(status) = error.status() {
        return ProviderError::Http {
            status: status.as_u16(),
            retry_after: retry_after(&error),
        };
    }
    match &error {
        G::WebModelCall { webc_error, .. } | G::WebAdapterCall { webc_error, .. } => {
            match webc_error {
                W::Reqwest(e) => map_reqwest_error(e),
                W::ResponseFailedNotJson { .. } => ProviderError::BadResponse("not JSON"),
                W::ResponseFailedInvalidJson { .. } => ProviderError::BadResponse("invalid JSON"),
                _ => ProviderError::BadResponse("unexpected shape"),
            }
        }
        G::ChatResponseGeneration { .. } | G::NoChatResponse { .. } => {
            ProviderError::BadResponse("unexpected shape")
        }
        G::Resolver { .. } => {
            ProviderError::Other("the endpoint's key or address could not be used")
        }
        _ => ProviderError::Other("the provider library refused the call"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_tried_again_and_what_ends_the_member() {
        let http = |status| ProviderError::Http {
            status,
            retry_after: None,
        };
        for status in [408, 409, 429, 500, 502, 503, 529] {
            assert!(http(status).retryable(), "{status}");
            assert!(!http(status).refusal(), "{status}");
        }
        for status in [301, 307, 400, 401, 403, 404, 422] {
            assert!(!http(status).retryable(), "{status}");
            assert!(http(status).refusal(), "{status}");
        }
        assert!(ProviderError::Timeout.retryable());
        assert!(ProviderError::Transport("connection failed").retryable());
        let empty = ProviderError::Empty {
            cut: false,
            usage: Usage::default(),
        };
        assert!(!empty.retryable() && !empty.refusal());
        assert!(!ProviderError::BadResponse("not JSON").refusal());
        assert!(ProviderError::Other("x").refusal());
    }

    #[test]
    fn the_wait_asked_for_has_a_ceiling() {
        let error = ProviderError::Http {
            status: 429,
            retry_after: Some(Duration::from_secs(600)),
        };
        assert_eq!(error.retry_after(), Some(MAX_RETRY_AFTER));
        assert_eq!(error.to_string(), "the provider answered HTTP 429");
    }

    /// Reasoning written before the answer is left out alike for every protocol, and only there.
    #[test]
    fn reasoning_before_the_answer_is_left_out() {
        assert_eq!(
            without_thinking("<think>a</think>\nThe answer."),
            "The answer."
        );
        assert_eq!(without_thinking("  <think>a\nb</think>  B"), "B");
        assert_eq!(without_thinking("<think>cut by the limit"), "");
        let talk = "Write <think>x</think> in the prompt.";
        assert_eq!(without_thinking(talk), talk);
    }

    /// An answer with no text that stopped at the limit says what to raise, and keeps the usage.
    #[test]
    fn a_limit_spent_on_reasoning_says_so() {
        let usage = Usage {
            completion_tokens: Some(1024),
            reasoning_tokens: Some(1024),
            ..Usage::default()
        };
        let error = ProviderError::Empty { cut: true, usage };
        assert_eq!(error.kind(), "output_limit");
        assert!(error.to_string().contains("--max-tokens"));
        assert_eq!(error.usage(), Some(usage));
        assert_eq!(ProviderError::Timeout.usage(), None);
    }

    #[test]
    fn usage_reports_only_what_was_counted() {
        let usage = Usage {
            prompt_tokens: Some(120),
            completion_tokens: Some(30),
            ..Usage::default()
        };
        assert_eq!(
            serde_json::to_value(usage).unwrap(),
            serde_json::json!({"prompt_tokens": 120, "completion_tokens": 30})
        );
    }

    #[test]
    fn models_url_joins_path_and_keeps_query() {
        assert_eq!(
            models_url(Protocol::OpenaiChat, "https://api.openai.com/v1/")
                .unwrap()
                .as_str(),
            "https://api.openai.com/v1/models"
        );
        assert_eq!(
            models_url(Protocol::OpenaiChat, "https://api.openai.com/v1")
                .unwrap()
                .as_str(),
            "https://api.openai.com/v1/models"
        );
        assert_eq!(
            models_url(Protocol::OpenaiChat, "https://api.deepseek.com/")
                .unwrap()
                .as_str(),
            "https://api.deepseek.com/models"
        );
        assert_eq!(
            models_url(
                Protocol::OpenaiChat,
                "https://x.example.com/openai/v1/?api-version=2024-10-21"
            )
            .unwrap()
            .as_str(),
            "https://x.example.com/openai/v1/models?api-version=2024-10-21"
        );
    }

    #[test]
    fn every_builtin_adapter_has_one_protocol() {
        let kinds = AdapterKind::all();
        assert_eq!(Protocol::ALL.len(), kinds.len());
        for kind in kinds {
            let name = kind.as_lower_str();
            let protocol = Protocol::parse(name).unwrap();
            assert_eq!(protocol.adapter(), *kind, "{name}");
            assert_eq!(
                serde_json::from_value::<Protocol>(serde_json::json!(name)).unwrap(),
                protocol
            );
        }
        assert!(Protocol::parse("genai_1").is_none());
    }

    #[test]
    fn effort_keywords_match_the_provider_library() {
        for effort in EFFORTS {
            assert!(valid_effort(effort), "{effort}");
        }
        assert!(!valid_effort("turbo"));
        assert!(!valid_effort(""));
    }

    #[test]
    fn schema_names_match_provider_rules() {
        assert!(valid_schema_name(DEFAULT_SCHEMA_NAME));
        assert!(valid_schema_name("BlackBox_Output-v2"));
        assert!(valid_schema_name(&"a".repeat(64)));
        for bad in ["", "has space", "a.b", "a/b", &"a".repeat(65)] {
            assert!(!valid_schema_name(bad), "{bad:?}");
        }
    }
}
