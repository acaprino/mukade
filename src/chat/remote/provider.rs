//! The one module that names the provider library (`genai`, ADR-0007 INV-006): one non-streaming
//! call per answer, with the profile's protocol, base URL, model and key, and nothing else.
//!
//! No genai type leaves this module, and none of genai's error texts does either: its `Display`
//! prints the provider's response body, and for an answer it cannot read the whole request (the
//! room's text). Every failure is mapped here to a short reason of mukade's own (INV-008).

use super::context::{Context, TurnRole};
use super::profile::{self, Endpoint, OutputField, Protocol};
use genai::adapter::AdapterKind;
use genai::chat::{ChatMessage, ChatOptions, ChatRequest};
use genai::resolver::{AuthData, Endpoint as BaseUrl};
use genai::{Client, ModelIden, ServiceTarget};
use serde::Serialize;
use std::fmt;
use std::time::Duration;

/// How long a connection to the provider may take to open.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// The bearer a keyless OpenAI-compatible server is sent: the library refuses to call without one.
const NO_KEY: &str = "no-key";
/// The longest `Retry-After` the member honours.
pub const MAX_RETRY_AFTER: Duration = Duration::from_secs(30);
/// The longest model name a provider's answer may report.
const MAX_PROVIDER_MODEL: usize = 128;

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
    /// Output tokens spent on reasoning the answer does not show.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_tokens: Option<u64>,
}

/// One answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub text: String,
    /// The provider echoed the configured credential. Its text was withheld.
    pub withheld: bool,
    /// The provider stopped at the output limit.
    pub truncated: bool,
    /// The model the provider says answered, when it says one.
    pub provider_model: Option<String>,
    pub usage: Usage,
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
}

fn adapter(protocol: Protocol) -> AdapterKind {
    match protocol {
        Protocol::OpenaiChat => AdapterKind::OpenAI,
        Protocol::OpenaiResponses => AdapterKind::OpenAIResp,
        Protocol::Anthropic => AdapterKind::Anthropic,
    }
}

fn count(value: Option<i32>) -> Option<u64> {
    value.and_then(|n| u64::try_from(n).ok())
}

impl Model {
    /// The model of a checked profile, with its key (`None`: the endpoint takes none) and the
    /// longest a call may take.
    pub fn new(
        endpoint: &Endpoint,
        key: Option<String>,
        timeout: Duration,
    ) -> Result<Self, ProviderError> {
        // A redirect is not followed, so a key is never sent to a host the profile does not name.
        // The proxy variables are honoured for another computer; a server on this one is reached
        // directly: a proxy cannot reach it, and a key would cross the proxy in clear over `http`.
        let mut http = reqwest::Client::builder()
            .user_agent(concat!("mukade/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(timeout)
            .redirect(reqwest::redirect::Policy::none());
        if profile::is_local(&endpoint.base_url) {
            http = http.no_proxy();
        }
        let http = http
            .build()
            .map_err(|_| ProviderError::Other("no HTTP client could be made"))?;
        let client = Client::builder()
            .with_reqwest(http)
            .build()
            .map_err(|_| ProviderError::Other("the provider library could not be set up"))?;
        // The target is given whole on every call: nothing is inferred from the model's name and
        // no default key variable is read.
        let target = ServiceTarget {
            endpoint: BaseUrl::from_owned(endpoint.base_url.clone()),
            auth: AuthData::from_single(key.clone().unwrap_or_else(|| NO_KEY.to_string())),
            model: ModelIden::new(adapter(endpoint.protocol), endpoint.model.as_str()),
        };
        Ok(Self {
            client,
            target,
            model: endpoint.model.clone(),
            key,
            output_field: endpoint
                .output_field
                .filter(|_| endpoint.protocol == Protocol::OpenaiChat),
        })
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
        let messages: Vec<ChatMessage> = context
            .turns
            .iter()
            .map(|turn| match turn.role {
                TurnRole::User => ChatMessage::user(turn.text.as_str()),
                TurnRole::Assistant => ChatMessage::assistant(turn.text.as_str()),
            })
            .collect();
        let request = ChatRequest::new(messages).with_system(context.system.as_str());
        // The output limit under the name the profile gives it, or the one the library chooses.
        let options = match self.output_field {
            Some(field) => ChatOptions::default()
                .with_extra_body(serde_json::json!({ field.as_str(): max_tokens })),
            None => ChatOptions::default().with_max_tokens(max_tokens),
        };
        let response = self
            .client
            .exec_chat(self.target.clone(), request, Some(&options))
            .await
            .map_err(map_error)?;
        let truncated = response
            .stop_reason
            .as_ref()
            .is_some_and(|reason| reason.is_max_tokens());
        // A name, as the provider reports it: only the characters of a model id, and short.
        let raw_model = response.provider_model_iden.model_name.to_string();
        let provider_model = (!self.contains_key(&raw_model))
            .then(|| {
                raw_model
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || "._:/@+-".contains(*c))
                    .take(MAX_PROVIDER_MODEL)
                    .collect::<String>()
            })
            .filter(|name| !name.is_empty() && *name != self.model && !self.contains_key(name));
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
            reasoning_tokens: count(
                response
                    .usage
                    .completion_tokens_details
                    .as_ref()
                    .and_then(|details| details.reasoning_tokens),
            ),
        };
        // Every text part: an Anthropic answer may come in several blocks.
        let raw = response.into_texts().join("\n\n");
        let withheld = self.contains_key(&raw);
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
        Ok(Reply {
            text,
            withheld,
            truncated,
            provider_model,
            usage,
        })
    }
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
fn retry_after(error: &genai::Error) -> Option<Duration> {
    error
        .headers()?
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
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
                W::Reqwest(e) if e.is_timeout() => ProviderError::Timeout,
                // A request that cannot be built (a key a header cannot carry) fails every time.
                W::Reqwest(e) if e.is_builder() => {
                    ProviderError::Other("the request could not be built; check the key")
                }
                W::Reqwest(e) if e.is_connect() => ProviderError::Transport("connection failed"),
                W::Reqwest(_) => ProviderError::Transport("request failed"),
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
}
