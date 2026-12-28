//! Endpoint profiles: `<data dir>/endpoints.json`, private to the user and written atomically.
//!
//! A profile names how to reach one model: its protocol, its base URL, the model's id, the *name*
//! of the environment variable that holds the key (never the key), the model's context window and
//! the output limit of one answer. The window and the limit are what the user declares: mukade
//! never guesses a window and keeps no price.
//!
//! A profile may instead live in `<data dir>/endpoints.vault` with its key, sealed with a
//! passphrase ([`super::vault`]): [`Endpoints::load`] reads both files when the passphrase is set.

use crate::bus::{ChatError, secrets};
use crate::chat::security;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

/// The profiles' file, in the data folder beside `sandboxes.json`.
pub const FILE: &str = "endpoints.json";
/// The output limit of a profile added without `--max-output`, when the window allows it.
pub const DEFAULT_MAX_OUTPUT: u32 = 1024;
/// The smallest context window a profile may declare.
pub const MIN_CONTEXT_WINDOW: u32 = 1024;
/// The largest context window a profile may declare.
pub const MAX_CONTEXT_WINDOW: u32 = 100_000_000;
/// The longest model id a profile may name.
const MAX_MODEL: usize = 256;

// Keep the public profile API while the adapter mapping lives beside the SDK.
pub use super::provider::Protocol;

/// The name an `openai-chat` request gives its output limit. The provider library picks one from
/// the model's name (`max_completion_tokens` for names starting with `gpt-5`, `gpt-6`, `o1`, `o3`
/// or `o4`, `max_tokens` otherwise); a gateway's or Azure's alias of a reasoning model needs it
/// named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputField {
    MaxTokens,
    MaxCompletionTokens,
}

impl OutputField {
    pub const ALL: [OutputField; 2] = [OutputField::MaxTokens, OutputField::MaxCompletionTokens];

    pub fn as_str(self) -> &'static str {
        match self {
            OutputField::MaxTokens => "max_tokens",
            OutputField::MaxCompletionTokens => "max_completion_tokens",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.as_str() == text)
    }
}

/// A key or a passphrase held in memory: never printed, never serialized with a profile, and
/// wiped when dropped.
#[derive(Clone)]
pub struct Secret(zeroize::Zeroizing<String>);

impl Secret {
    /// The text without a byte order mark and the spaces and line breaks around it; `None` when
    /// that is empty. The text given is wiped.
    pub fn new(text: String) -> Option<Self> {
        let text = zeroize::Zeroizing::new(text);
        // A file a Windows editor saved may start with a byte order mark.
        let trimmed = text.trim_start_matches('\u{FEFF}').trim();
        (!trimmed.is_empty()).then(|| Secret(zeroize::Zeroizing::new(trimmed.to_string())))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl PartialEq for Secret {
    fn eq(&self, other: &Self) -> bool {
        self.expose() == other.expose()
    }
}

impl Eq for Secret {}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(…)")
    }
}

/// One endpoint profile, as `endpoints.json` holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    pub protocol: Protocol,
    /// The URL the protocol's path is joined to, ending with `/` (e.g. `https://api.openai.com/v1/`).
    pub base_url: String,
    /// The model's id, as the provider names it.
    pub model: String,
    /// The name of the environment variable that holds the key. `None`: a server that takes no key
    /// (e.g. a local OpenAI-compatible server or Ollama).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_env: Option<String>,
    /// The key itself, for a profile read from the vault only: `endpoints.json` never holds one.
    #[serde(skip)]
    pub key: Option<Secret>,
    /// The model's context window in tokens, as the user declares it.
    pub context_window: u32,
    /// The most output tokens one answer may take; at most half the window.
    pub max_output: u32,
    /// How an `openai-chat` request names its output limit; `None`: as the library chooses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_field: Option<OutputField>,
    /// Explicit local catalog link. Never inferred from the destination or name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registry: Option<super::registry::Reference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_mode: Option<super::plan::SchemaMode>,
    /// Where the system prompt travels; `None`: in the system role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_mode: Option<super::plan::SystemMode>,
    /// Fields merged into the top level of every request body, for what a provider takes beyond
    /// the protocol (e.g. OpenRouter's `provider` routing). Never a field mukade sets itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra_body: Option<ExtraBody>,
}

/// The fields a profile adds to each request body.
pub type ExtraBody = serde_json::Map<String, serde_json::Value>;

/// The longest `extra_body` a profile may hold, as JSON.
const MAX_EXTRA_BODY: usize = 16 * 1024;

/// Request fields mukade sets from the conversation and the profile, under every protocol's name
/// for them: an `extra_body` that held one would silently replace it.
pub const RESERVED_BODY_FIELDS: [&str; 17] = [
    "model",
    "messages",
    "input",
    "system",
    "contents",
    "system_instruction",
    "tools",
    "tool_choice",
    "response_format",
    "text",
    "max_tokens",
    "max_completion_tokens",
    "max_output_tokens",
    "generation_config",
    "reasoning_effort",
    "stream",
    "store",
];

/// Check the fields a profile adds to each request: no reserved field, no credential, bounded.
pub fn check_extra_body(body: &ExtraBody) -> Result<(), ChatError> {
    if let Some(field) = body
        .keys()
        .find(|key| RESERVED_BODY_FIELDS.contains(&key.as_str()))
    {
        return Err(invalid(format!(
            "extra_body may not set {field}: mukade sets it from the conversation and the profile"
        )));
    }
    let text = serde_json::to_string(body).unwrap_or_default();
    if text.len() > MAX_EXTRA_BODY {
        return Err(invalid(format!(
            "extra_body is at most {MAX_EXTRA_BODY} bytes of JSON"
        )));
    }
    if shaped_credential(&text) || !secrets::find(&text).is_empty() {
        return Err(invalid(
            "extra_body holds what looks like a credential; put credentials in environment variables",
        ));
    }
    Ok(())
}

/// Parse `--extra-body`: one JSON object, checked.
pub fn parse_extra_body(text: &str) -> Result<ExtraBody, ChatError> {
    let body: ExtraBody = serde_json::from_str(text)
        .map_err(|_| invalid("--extra-body takes one JSON object, such as '{\"provider\": {}}'"))?;
    check_extra_body(&body)?;
    Ok(body)
}

fn invalid(message: impl Into<String>) -> ChatError {
    ChatError::new("invalid_endpoint", message)
}

/// A profile's name, also the remote member's default name in a room: the member-name pattern of
/// the chat service (`^[a-z0-9][a-z0-9_-]{0,31}$`), and never `all`.
pub fn valid_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 32
        && name != "all"
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
}

/// An environment variable's name as the shells of every platform write it.
pub fn valid_key_env(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 128
        && (bytes[0].is_ascii_alphabetic() || bytes[0] == b'_')
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

/// Whether `host` is this computer: a key may travel to it over plain `http`.
fn local_host(url: &reqwest::Url) -> bool {
    url.host_str().is_some_and(|host| {
        let host = host.trim_start_matches('[').trim_end_matches(']');
        host.eq_ignore_ascii_case("localhost")
            || host
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    })
}

/// Whether a checked base URL names this computer. A request to it never goes through a proxy: a
/// proxy cannot reach this computer's loopback, and a key would cross it in clear over `http`.
pub fn is_local(base_url: &str) -> bool {
    reqwest::Url::parse(base_url).is_ok_and(|url| local_host(&url))
}

/// Query parameters that carry a credential, `-` read as `_`: the key goes in its environment
/// variable instead.
const CREDENTIAL_PARAMETERS: [&str; 16] = [
    "key",
    "api_key",
    "apikey",
    "x_api_key",
    "access_key",
    "access_token",
    "token",
    "secret",
    "client_secret",
    "subscription_key",
    "code",
    "password",
    "passwd",
    "auth",
    "sig",
    "signature",
];

/// Whether `text` holds a credential by its shape: a provider's key prefix at the start of a word,
/// a bearer token, a JWT, a private key, an assignment, a user and password. A long mix of letters
/// and digits is not one here: account ids, gateway ids and deployment names look like that.
pub(crate) fn shaped_credential(text: &str) -> bool {
    secrets::find_shaped(text)
        .iter()
        .any(|finding| match finding.kind {
            // A prefix inside a word ("tasks-runner") is no key.
            secrets::SecretKind::ProviderKey => text
                .lines()
                .nth(finding.line - 1)
                .and_then(|line| line[..finding.start].chars().next_back())
                .is_none_or(|before| !before.is_ascii_alphanumeric()),
            _ => true,
        })
}

/// Whether a `--key-env` value is a key rather than a variable's name: a shape of key, longer
/// than any name, or lowercase letters mixed with digits over 24 characters, which no shell
/// variable is named and most keys are.
fn looks_like_a_key(name: &str) -> bool {
    let bytes = name.as_bytes();
    shaped_credential(name)
        || bytes.len() > 64
        || (bytes.len() >= 24
            && bytes.iter().any(u8::is_ascii_lowercase)
            && bytes.iter().any(u8::is_ascii_digit))
}

/// Check an HTTP(S) URL for credentials, fragment, scheme, host and plain-HTTP rules.
pub(super) fn parse_http_url(
    text: &str,
    keyed: bool,
    what: &str,
) -> Result<reqwest::Url, ChatError> {
    let holds_credential = || {
        invalid(format!(
            "{what} holds what looks like a credential; put credentials in environment variables"
        ))
    };
    if shaped_credential(text) {
        return Err(holds_credential());
    }
    let url = reqwest::Url::parse(text.trim())
        .map_err(|_| invalid(format!("{} is not a URL", secrets::mask(text))))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(invalid(format!(
            "{what} must start with https:// or http://"
        )));
    }
    if url.host().is_none() {
        return Err(invalid(format!("{what} names no host")));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(invalid(format!(
            "{what} holds a user or a password; put credentials in environment variables"
        )));
    }
    if url.fragment().is_some() {
        return Err(invalid(format!("{what} may not have a #fragment")));
    }
    // A query value is checked whole, a long mix of letters and digits included: a URL's
    // query holds a version or a deployment, never anything like a token.
    if url.query_pairs().any(|(name, value)| {
        let name = name.to_ascii_lowercase().replace('-', "_");
        CREDENTIAL_PARAMETERS.contains(&name.as_str()) || !secrets::find(&value).is_empty()
    }) {
        return Err(holds_credential());
    }
    if url.scheme() == "http" && keyed && !local_host(&url) {
        return Err(invalid(
            "a key would travel unencrypted to another computer: use https, or a server on this computer",
        ));
    }
    Ok(url)
}

/// The base URL checked and made to end with `/`, before its query: the protocol's path is joined
/// to it, and without the slash `…/v1` would lose `v1` or become `…/v1messages`. A URL that holds a
/// credential is refused without being repeated.
fn base_url(text: &str, keyed: bool) -> Result<String, ChatError> {
    let mut url = parse_http_url(text, keyed, "the base URL")?;
    if !url.path().ends_with('/') {
        let path = format!("{}/", url.path());
        url.set_path(&path);
    }
    Ok(url.to_string())
}

/// Check an HTTP(S) endpoint URL (such as an MCP server URL) without appending a trailing `/`.
pub fn check_http_url(text: &str, keyed: bool) -> Result<String, ChatError> {
    Ok(parse_http_url(text, keyed, "the MCP URL")?.to_string())
}

/// Check that `name` is an environment variable name and not a pasted key/secret value.
/// Never echoes `name` in errors.
pub fn check_env_var_name(what: &str, name: &str) -> Result<(), ChatError> {
    if looks_like_a_key(name) {
        return Err(invalid(format!(
            "the {what} value looks like a key: {what} takes the name of an environment variable, such as OPENAI_API_KEY"
        )));
    }
    if !valid_key_env(name) {
        return Err(invalid(format!(
            "the {what} value is not the name of an environment variable (letters, digits and _, not starting with a digit)"
        )));
    }
    Ok(())
}

/// Check the environment variable name holding a key (never the key itself).
pub fn check_key_env(protocol: Protocol, key_env: Option<&str>) -> Result<(), ChatError> {
    check_key_source(protocol, key_env, false)
}

/// Check where a profile's key comes from: the variable `key_env` names, or the vault (`sealed`).
fn check_key_source(
    protocol: Protocol,
    key_env: Option<&str>,
    sealed: bool,
) -> Result<(), ChatError> {
    if sealed && key_env.is_some() {
        return Err(invalid(
            "a profile takes its key from --key-env or from the vault, not both",
        ));
    }
    // The value is never repeated: it may be the key itself, typed or expanded by the shell.
    if let Some(env) = key_env {
        check_env_var_name("--key-env", env)?;
    }
    let key_env = key_env.or(sealed.then_some("vault"));
    match protocol {
        Protocol::OpenaiChat | Protocol::OpenaiResponses | Protocol::Omlx => {}
        Protocol::Ollama if key_env.is_some() => {
            return Err(invalid(
                "ollama sends no key, use ollama-cloud for bearer authentication",
            ));
        }
        Protocol::Ollama => {}
        _ if key_env.is_none() => {
            return Err(invalid(format!(
                "an endpoint using {} needs --key-env, or its key in the vault (--vault --key-stdin)",
                protocol.as_str()
            )));
        }
        _ => {}
    }
    Ok(())
}

/// Check and normalize a base URL for `protocol` (trailing `/` before `?query`, credential and
/// transport rules and any restrictions imposed by the adapter).
pub fn check_base_url(protocol: Protocol, text: &str, keyed: bool) -> Result<String, ChatError> {
    let url = base_url(text, keyed)?;
    // Several adapters concatenate a path as text. Only allow queries where we already
    // support versioned OpenAI deployments and the adapter preserves the query.
    if url.contains('?') && !matches!(protocol, Protocol::OpenaiChat | Protocol::OpenaiResponses) {
        return Err(invalid(format!(
            "the {} base URL may not have a ?query",
            protocol.as_str()
        )));
    }
    if let Some(required) = protocol.fixed_base_url()
        && url != required
    {
        return Err(invalid(format!(
            "{} always sends requests to {required}, use that base URL",
            protocol.as_str()
        )));
    }
    Ok(url)
}

/// Check a bare model ID using the default OpenAI Chat adapter rules.
pub fn check_model(model: &str) -> Result<String, ChatError> {
    check_name(Protocol::OpenaiChat, model)
}

fn check_name(protocol: Protocol, model: &str) -> Result<String, ChatError> {
    let model = model.trim();
    if model.is_empty()
        || model.len() > MAX_MODEL
        || model.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(invalid(
            "the model is the provider's id for it: no spaces, at most 256 characters",
        ));
    }
    if model.contains("::") || protocol.rewrites_suffix(model) {
        return Err(invalid(format!(
            "model {} cannot be used as it is named: the adapter interprets a namespace or a reasoning suffix",
            secrets::mask(model)
        )));
    }
    Ok(model.to_string())
}

/// Extra rules for the adapters that interpolate the id into a URL or select a publisher.
pub(crate) fn check_target_model(protocol: Protocol, model: &str) -> Result<String, ChatError> {
    let model = check_name(protocol, model)?;
    if matches!(
        protocol,
        Protocol::Gemini | Protocol::GeminiIx | Protocol::Vertex
    ) && (model.contains(['/', '?', '#', '%', '\\', ':'])
        || matches!(model.as_str(), "." | ".."))
    {
        return Err(invalid(
            "use the bare model id without a path, query or fragment",
        ));
    }
    if protocol == Protocol::Vertex && !model.starts_with("gemini") && !model.starts_with("claude")
    {
        return Err(invalid("vertex needs a gemini or claude model id"));
    }
    Ok(model)
}

/// Check `--output-field` against `protocol`.
pub fn check_output_field(protocol: Protocol, field: Option<OutputField>) -> Result<(), ChatError> {
    if field.is_some() && protocol != Protocol::OpenaiChat {
        return Err(invalid("--output-field is only available for openai-chat"));
    }
    Ok(())
}

/// Read the API key from the environment variable `key_env` (`Ok(None)` when keyless).
pub fn read_key(
    key_env: Option<&str>,
    get: impl Fn(&str) -> Option<String>,
) -> Result<Option<String>, ChatError> {
    let Some(env) = key_env else {
        return Ok(None);
    };
    match get(env)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        Some(value) if value.chars().any(char::is_control) => Err(ChatError::new(
            "key_unusable",
            format!(
                "environment variable {env} holds a control character inside the key; set it to the key alone"
            ),
        )),
        Some(value) => Ok(Some(value)),
        None => Err(ChatError::new(
            "key_missing",
            format!(
                "environment variable {env} is not set; set it in the terminal that calls this endpoint"
            ),
        )),
    }
}

impl Endpoint {
    /// Some adapters merge extra_body last and replace whole objects. Check these
    /// aliases on add and use, so an older conflicting entry can still be listed,
    /// replaced or removed without locking the user out of unrelated profiles.
    pub(crate) fn check_request_fields(&self) -> Result<(), ChatError> {
        use Protocol::*;
        let Some(body) = &self.extra_body else {
            return Ok(());
        };
        // Include both routes for adapters that select a wire format by model.
        // A caller can override the saved model for an individual request.
        let reserved: &[&str] = match self.protocol {
            OpenaiResponses => &["instructions", "reasoning", "previous_response_id"],
            Gemini => &["generationConfig", "systemInstruction", "toolConfig"],
            GeminiIx => &["previous_interaction_id"],
            Anthropic | MiniMax | OpenCodeGo => &["output_config", "thinking"],
            Vertex => &[
                "generationConfig",
                "systemInstruction",
                "toolConfig",
                "output_config",
                "thinking",
            ],
            _ => &[],
        };
        if let Some(field) = reserved.iter().find(|field| body.contains_key(**field)) {
            return Err(invalid(format!(
                "extra_body may not set {field} for this protocol; remove it from the profile with endpoints add --replace"
            )));
        }
        Ok(())
    }

    /// The profile checked, with its base URL ending in `/`.
    pub fn checked(mut self) -> Result<Self, ChatError> {
        check_key_source(self.protocol, self.key_env.as_deref(), self.key.is_some())?;
        // A key travels in a header: printable ASCII only. It is never repeated.
        if self
            .key
            .as_ref()
            .is_some_and(|k| !k.expose().bytes().all(|b| b.is_ascii_graphic()))
        {
            return Err(invalid(
                "the key holds a space or a character that is not printable ASCII; give the key alone",
            ));
        }
        let keyed = self.key_env.is_some() || self.key.is_some();
        self.base_url = check_base_url(self.protocol, &self.base_url, keyed)?;
        self.model = check_target_model(self.protocol, &self.model)?;
        if !(MIN_CONTEXT_WINDOW..=MAX_CONTEXT_WINDOW).contains(&self.context_window) {
            return Err(invalid(format!(
                "the context window is the model's, in tokens: from {MIN_CONTEXT_WINDOW} to {MAX_CONTEXT_WINDOW}"
            )));
        }
        if self.max_output == 0 || self.max_output > self.context_window / 2 {
            return Err(invalid(format!(
                "the output limit is from 1 to half the context window ({})",
                self.context_window / 2
            )));
        }
        if let Some(id) = &self.registry
            && (id.model != self.model
                || super::registry::Reference::new(&id.provider, &id.model).is_none())
        {
            return Err(invalid(
                "the registry reference must name the profile model",
            ));
        }
        check_output_field(self.protocol, self.output_field)?;
        if let Some(body) = &self.extra_body {
            check_extra_body(body)?;
        }
        Ok(self)
    }

    /// The key, read now from the variable the profile names, without the spaces and line breaks
    /// around it. `Ok(None)`: the endpoint takes none.
    pub fn key(&self, get: impl Fn(&str) -> Option<String>) -> Result<Option<String>, ChatError> {
        match &self.key {
            Some(key) => Ok(Some(key.expose().to_string())),
            None => read_key(self.key_env.as_deref(), get),
        }
    }
}

/// A profile read from a file, checked with its name.
pub(super) fn checked_named(name: &str, endpoint: Endpoint) -> Result<Endpoint, ChatError> {
    if !valid_name(name) {
        return Err(invalid(format!(
            "{name} is not a profile name (a-z, 0-9, - and _, at most 32)"
        )));
    }
    endpoint
        .checked()
        .map_err(|error| invalid(format!("{name}: {}", error.message)))
}

/// What [`Endpoints::load`] found of the vault.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Vault {
    /// No `endpoints.vault`.
    #[default]
    Absent,
    /// There is one, and no passphrase to open it.
    Sealed,
    /// Opened: the names of the profiles that came from it.
    Open(std::collections::BTreeSet<String>),
}

/// Every profile, by name.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoints {
    #[serde(default)]
    pub endpoints: BTreeMap<String, Endpoint>,
    /// Never written: what [`Endpoints::load`] found of the vault.
    #[serde(skip)]
    pub vault: Vault,
}

fn unreadable(path: &Path, why: impl std::fmt::Display) -> ChatError {
    ChatError::new(
        "endpoints_unreadable",
        format!("{} cannot be used: {why}", path.display()),
    )
}

impl Endpoints {
    pub fn path(data_dir: &Path) -> PathBuf {
        data_dir.join(FILE)
    }

    /// Serialize a profile edit from the first read through the atomic replacement.
    pub(crate) fn lock_changes(data_dir: &Path) -> Result<std::fs::File, ChatError> {
        let failed = |error| {
            ChatError::new(
                "storage_failure",
                format!("could not lock endpoint profiles: {error}"),
            )
        };
        security::create_private_directory(data_dir).map_err(failed)?;
        let lock = security::open_lock(&data_dir.join("endpoints.lock"), true).map_err(failed)?;
        lock.lock().map_err(failed)?;
        Ok(lock)
    }

    /// The profiles in `data_dir`; none when the file is not there. A file that another account
    /// could write, or that does not parse, or that holds a profile that does not check, is refused
    /// whole: its base URLs decide where a key is sent.
    pub fn load(data_dir: &Path) -> Result<Self, ChatError> {
        Self::load_with(data_dir, super::vault::passphrase().as_ref())
    }

    /// [`Endpoints::load`] with the vault's passphrase given.
    pub fn load_with(data_dir: &Path, passphrase: Option<&Secret>) -> Result<Self, ChatError> {
        let mut profiles = Self::read(data_dir, true)?;
        profiles.vault = match passphrase {
            None if super::vault::exists(data_dir) => Vault::Sealed,
            None => Vault::Absent,
            Some(passphrase) => match super::vault::open(data_dir, Some(passphrase))? {
                None => Vault::Absent,
                Some(sealed) => {
                    let names = sealed.endpoints.keys().cloned().collect();
                    for (name, endpoint) in sealed.endpoints {
                        if profiles.endpoints.contains_key(&name) {
                            return Err(unreadable(
                                &Self::path(data_dir),
                                format!(
                                    "{name} is also in {}; remove one of the two",
                                    super::vault::FILE
                                ),
                            ));
                        }
                        profiles.endpoints.insert(name, endpoint);
                    }
                    Vault::Open(names)
                }
            },
        };
        Ok(profiles)
    }

    /// The profiles to change one of: a profile that no longer checks (edited by hand, or written
    /// by a mukade with other rules) is kept as it is, so that it can be replaced or removed. What
    /// is written back is never used before [`Endpoints::load`] checks it again.
    pub fn load_to_change(data_dir: &Path) -> Result<Self, ChatError> {
        Self::read(data_dir, false)
    }

    fn read(data_dir: &Path, strict: bool) -> Result<Self, ChatError> {
        let path = Self::path(data_dir);
        match std::fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(unreadable(&path, error)),
            Ok(_) => {}
        }
        // A file edited by hand may have lost its private permissions: they are set again when it
        // is the user's own and has one link, as the service does for its own files.
        security::protect_file(&path).map_err(|error| unreadable(&path, error))?;
        let bytes = security::read_private(&path).map_err(|error| unreadable(&path, error))?;
        // A file saved by a Windows editor may start with a byte order mark.
        let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
        let parsed: Endpoints = serde_json::from_slice(text)
            .map_err(|error| unreadable(&path, format!("it is not a profile file ({error})")))?;
        if !strict {
            return Ok(parsed);
        }
        let mut checked = Endpoints::default();
        for (name, endpoint) in parsed.endpoints {
            let endpoint =
                checked_named(&name, endpoint).map_err(|error| unreadable(&path, error.message))?;
            checked.endpoints.insert(name, endpoint);
        }
        Ok(checked)
    }

    /// Write every profile to `data_dir`, private, replacing the file atomically.
    pub fn save(&self, data_dir: &Path) -> Result<(), ChatError> {
        let path = Self::path(data_dir);
        // A key, or a profile from the vault, never reaches the file in clear.
        if self.vault != Vault::Absent || self.endpoints.values().any(|e| e.key.is_some()) {
            return Err(ChatError::new(
                "storage_failure",
                format!("{} is written from its own profiles only", path.display()),
            ));
        }
        let failed = |error: io::Error| {
            ChatError::new(
                "storage_failure",
                format!("{} could not be written: {error}", path.display()),
            )
        };
        security::create_private_directory(data_dir).map_err(failed)?;
        let mut bytes =
            serde_json::to_vec_pretty(self).map_err(|error| failed(io::Error::other(error)))?;
        bytes.push(b'\n');
        security::atomic_write(&path, &bytes).map_err(failed)
    }

    pub fn get(&self, name: &str) -> Result<&Endpoint, ChatError> {
        self.endpoints.get(name).ok_or_else(|| {
            let sealed = if self.vault == Vault::Sealed {
                format!(
                    "; {} is sealed: set {} to look there too",
                    super::vault::FILE,
                    super::vault::PASSPHRASE_ENV
                )
            } else {
                String::new()
            };
            ChatError::new(
                "unknown_endpoint",
                format!(
                    "no endpoint named {name}; add one with mukade chat endpoints add, list them with mukade chat endpoints{sealed}"
                ),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint(base_url: &str, key_env: Option<&str>) -> Endpoint {
        Endpoint {
            protocol: Protocol::OpenaiChat,
            base_url: base_url.into(),
            model: "some-model".into(),
            key_env: key_env.map(str::to_string),
            key: None,
            context_window: 32_000,
            max_output: 1024,
            output_field: None,
            registry: None,
            schema_mode: None,
            extra_body: None,
            system_mode: None,
        }
    }

    /// The name of the output limit is chosen only for openai-chat.
    #[test]
    fn the_output_field_is_for_openai_chat() {
        let mut named = endpoint("https://gw.example.com/v1", Some("KEY"));
        named.output_field = Some(OutputField::MaxCompletionTokens);
        named.clone().checked().unwrap();
        named.protocol = Protocol::Anthropic;
        assert_eq!(named.checked().unwrap_err().code, "invalid_endpoint");
        assert_eq!(
            OutputField::parse("max_completion_tokens"),
            Some(OutputField::MaxCompletionTokens)
        );
        assert_eq!(OutputField::parse("max-tokens"), None);
    }

    /// A profile that no longer checks can still be removed.
    #[test]
    fn a_profile_that_no_longer_checks_can_be_taken_out() {
        let dir = std::env::temp_dir().join(format!("mukade-endpoints-{}", uuid::Uuid::new_v4()));
        let mut profiles = Endpoints::default();
        profiles.endpoints.insert(
            "good".into(),
            endpoint("https://api.example.com/v1", Some("KEY")),
        );
        let mut bad = endpoint("https://api.example.com/v1", Some("KEY"));
        bad.model = "o3-mini-high".into();
        profiles.endpoints.insert("bad".into(), bad);
        profiles.save(&dir).unwrap();
        assert_eq!(
            Endpoints::load(&dir).unwrap_err().code,
            "endpoints_unreadable"
        );
        let mut profiles = Endpoints::load_to_change(&dir).unwrap();
        profiles.endpoints.remove("bad");
        profiles.save(&dir).unwrap();
        assert_eq!(Endpoints::load(&dir).unwrap().endpoints.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The protocol's path is joined to the base: it always ends with a slash, before its query.
    #[test]
    fn a_base_url_ends_with_a_slash_before_its_query() {
        let checked = |url| endpoint(url, Some("KEY")).checked().unwrap().base_url;
        assert_eq!(
            checked("https://api.example.com/v1"),
            "https://api.example.com/v1/"
        );
        assert_eq!(
            checked("https://api.example.com/v1/"),
            "https://api.example.com/v1/"
        );
        assert_eq!(
            checked("https://x.example.com/openai/deployments/d?api-version=2024-10-21"),
            "https://x.example.com/openai/deployments/d/?api-version=2024-10-21"
        );
        assert_eq!(
            checked("http://127.0.0.1:8000/v1"),
            "http://127.0.0.1:8000/v1/"
        );
        assert_eq!(
            checked("http://localhost:11434/v1"),
            "http://localhost:11434/v1/"
        );
    }

    /// A key never travels in clear to another computer, and never sits in the URL.
    #[test]
    fn a_url_that_would_expose_a_key_is_refused() {
        for (url, key) in [
            ("http://10.0.0.5:8000/v1", Some("KEY")),
            ("http://api.example.com/v1", Some("KEY")),
            ("https://user:pw@api.example.com/v1", Some("KEY")),
            ("https://user@api.example.com/v1", None),
            ("ftp://api.example.com/v1", Some("KEY")),
            ("https://api.example.com/v1#x", Some("KEY")),
            ("not a url", Some("KEY")),
            ("https://api.example.com/v1?api_key=abc123", Some("KEY")),
            ("https://api.example.com/v1?Api-Key=abc123", None),
            ("https://api.example.com/v1?key=abc123", None),
            (
                "https://api.example.com/v1?x=sk-proj-aB3dE5gH7jK9mN1pQ3sT5vX7zA9cE1gI3kM5",
                None,
            ),
        ] {
            let error = endpoint(url, key).checked().unwrap_err();
            assert_eq!(error.code, "invalid_endpoint", "{url}");
        }
        // Without a key, a server elsewhere on the network may be plain http.
        endpoint("http://10.0.0.5:8000/v1", None).checked().unwrap();
        // A credential in the URL is never repeated in the refusal.
        let error = endpoint(
            "https://h/v1?x=sk-proj-aB3dE5gH7jK9mN1pQ3sT5vX7zA9cE1gI3kM5",
            None,
        )
        .checked()
        .unwrap_err();
        assert!(!error.message.contains("sk-proj"), "{}", error.message);
        assert!(is_local("http://127.0.0.1:8000/v1/") && is_local("http://[::1]:1/"));
        assert!(is_local("https://localhost/v1/") && !is_local("https://api.example.com/v1/"));
    }

    /// Gateway, account and deployment ids in the host or the path are no credential; a key in a
    /// query value is one, whatever its parameter is called.
    #[test]
    fn gateway_and_deployment_urls_are_taken() {
        for url in [
            "https://gateway.ai.cloudflare.com/v1/0123456789abcdef0123456789abcdef/my-gw/openai",
            "https://api.cloudflare.com/client/v4/accounts/0123456789abcdef0123456789abcdef/ai/v1",
            "https://us-central1-aiplatform.googleapis.com/v1/projects/my-project-4821/locations/us-central1/endpoints/openapi",
            "https://contoso.openai.azure.com/openai/deployments/gpt5-prod-westeurope-2026/?api-version=2024-10-21",
            "https://api.example.com/tasks-runner-prod-01/v1",
        ] {
            endpoint(url, Some("KEY")).checked().unwrap();
        }
        for url in [
            "https://api.example.com/v1?q=aB3dE5gH7jK9mN1pQ3sT5vX7zA9cE1gI3kM5",
            "https://api.example.com/v1/sk-proj-aB3dE5gH7jK9mN1pQ3sT5vX7zA9cE1gI3kM5",
            "https://fn.example.com/api/v1?code=abc123",
            "https://api.example.com/v1?subscription-key=abc123",
        ] {
            let error = endpoint(url, Some("KEY")).checked().unwrap_err();
            assert!(!error.message.contains("abc123") && !error.message.contains("aB3dE"));
        }
    }

    /// A key given where its variable's name goes is refused, and never repeated.
    #[test]
    fn a_key_given_as_the_variable_is_refused_unrepeated() {
        for key in [
            "sk-proj-aB3dE5gH7jK9mN1pQ3sT5vX7zA9cE1gI3kM5",
            "gsk_aB3dE5gH7jK9mN1pQ3sT5vX7zA9cE1gI3kM5oQ7sU9wY1",
            "aB3dE5gH7jK9mN1pQ3sT5vX7zA9cE1gI",
            "0f3c9a7d2e1b4c6a8f0e2d4c6b8a0f1e3d5c7b9a1f3e5d7c9b1a3f5e7d9c1b3a",
            "hf_aB3dE5gH7jK9mN1pQ3sT5vX7zA9cE1gI3kM",
        ] {
            let error = endpoint("https://api.example.com/v1", Some(key))
                .checked()
                .unwrap_err();
            assert_eq!(error.code, "invalid_endpoint", "{key}");
            assert!(!error.message.contains(&key[..8]), "{}", error.message);
        }
        for name in [
            "OPENAI_API_KEY",
            "AZURE_OPENAI_API_KEY_WESTEUROPE_2026_PROD",
            "openai_api_key_v2",
            "_KEY",
        ] {
            endpoint("https://api.example.com/v1", Some(name))
                .checked()
                .unwrap();
        }
    }

    /// A model that genai would send under another name is refused rather than silently changed.
    #[test]
    fn a_model_the_library_would_rename_is_refused() {
        for model in ["o3-mini-high", "qwen-max", "x-none", "ns::model", "", "a b"] {
            let mut e = endpoint("https://api.example.com/v1", Some("KEY"));
            e.model = model.into();
            assert!(e.checked().is_err(), "{model}");
        }
        for model in [
            "gpt-5-mini",
            "anthropic/claude-sonnet-4.5",
            "llama3.1:8b",
            "highway",
        ] {
            let mut e = endpoint("https://api.example.com/v1", Some("KEY"));
            e.model = model.into();
            assert_eq!(e.checked().unwrap().model, model);
        }
    }

    #[test]
    fn the_window_and_the_output_limit_are_bounded() {
        let mut e = endpoint("https://api.example.com/v1", Some("KEY"));
        e.context_window = 512;
        assert!(e.clone().checked().is_err());
        e.context_window = 4096;
        e.max_output = 2049;
        assert!(e.clone().checked().is_err());
        e.max_output = 2048;
        e.clone().checked().unwrap();
        e.max_output = 0;
        assert!(e.checked().is_err());
    }

    #[test]
    fn an_anthropic_endpoint_needs_a_key_and_names_are_checked() {
        let mut e = endpoint("https://api.anthropic.com/v1", None);
        e.protocol = Protocol::Anthropic;
        assert!(e.clone().checked().is_err());
        e.key_env = Some("ANTHROPIC_API_KEY".into());
        assert_eq!(
            e.clone().checked().unwrap().base_url,
            "https://api.anthropic.com/v1/"
        );
        e.base_url = "https://gateway.example.com/anthropic?team=a".into();
        assert!(e.checked().is_err(), "the path would follow the query");
        let mut e = endpoint("https://api.example.com/v1", Some("1KEY"));
        assert!(e.clone().checked().is_err());
        e.key_env = Some("OPENAI_API_KEY".into());
        e.checked().unwrap();
        assert!(valid_name("gpt") && valid_name("gpt-5_mini") && valid_name("0x"));
        for bad in ["", "all", "Gpt", "-gpt", "gpt.5", &"a".repeat(33)] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    /// The key is read at the moment it is needed, from the variable the profile names.
    #[test]
    fn the_key_comes_from_the_named_variable() {
        let e = endpoint("https://api.example.com/v1", Some("THE_KEY"))
            .checked()
            .unwrap();
        let none = |_: &str| None;
        assert_eq!(e.key(none).unwrap_err().code, "key_missing");
        let blank = |_: &str| Some("  ".to_string());
        assert_eq!(e.key(blank).unwrap_err().code, "key_missing");
        let set = |name: &str| (name == "THE_KEY").then(|| "sk-value\r\n".to_string());
        assert_eq!(e.key(set).unwrap().as_deref(), Some("sk-value"), "trimmed");
        let broken = |_: &str| Some("sk-a\nsk-b".to_string());
        assert_eq!(e.key(broken).unwrap_err().code, "key_unusable");
        let keyless = endpoint("http://127.0.0.1:8000/v1", None)
            .checked()
            .unwrap();
        assert_eq!(keyless.key(none).unwrap(), None);
    }

    #[test]
    fn native_adapters_validate_credentials_hosts_and_model_paths() {
        for protocol in Protocol::ALL {
            let optional = matches!(
                protocol,
                Protocol::OpenaiChat
                    | Protocol::OpenaiResponses
                    | Protocol::Omlx
                    | Protocol::Ollama
            );
            assert_eq!(check_key_env(protocol, None).is_ok(), optional);
            assert_eq!(
                check_key_env(protocol, Some("TOKEN")).is_ok(),
                protocol != Protocol::Ollama
            );
            if let Some(base) = protocol.fixed_base_url() {
                assert_eq!(
                    check_base_url(protocol, base.trim_end_matches('/'), true).unwrap(),
                    base
                );
                assert!(check_base_url(protocol, "https://other.example/", true).is_err());
            }
        }
        for protocol in [Protocol::Gemini, Protocol::GeminiIx, Protocol::Vertex] {
            for id in [
                "gemini/../other",
                "gemini?key=bad",
                "gemini#fragment",
                "gemini%2Fname",
            ] {
                assert!(check_target_model(protocol, id).is_err());
            }
            assert!(check_base_url(protocol, "https://host.example/v1?query", true).is_err());
        }
        assert!(check_target_model(Protocol::Vertex, "claude-sonnet-5-5@default").is_ok());
        assert!(check_target_model(Protocol::Vertex, "gpt-4o").is_err());
    }

    #[test]
    fn protocols_read_and_write_their_names() {
        for protocol in Protocol::ALL {
            assert_eq!(Protocol::parse(protocol.as_str()), Some(protocol));
            assert_eq!(
                serde_json::from_value::<Protocol>(serde_json::json!(protocol.as_str())).unwrap(),
                protocol
            );
            assert_eq!(
                serde_json::to_value(protocol).unwrap(),
                serde_json::json!(protocol.as_str())
            );
        }
        assert_eq!(Protocol::parse("not-a-protocol"), None);
    }

    /// The file is private, holds the variable's name and no value, and reads back the same.
    #[test]
    fn the_profiles_file_is_private_and_round_trips() {
        let dir = crate::scratch::Scratch::new("endpoints");
        let data = dir.join("mukade-data");
        assert_eq!(Endpoints::load(&data).unwrap(), Endpoints::default());
        let mut all = Endpoints::default();
        all.endpoints.insert(
            "gpt".into(),
            endpoint("https://api.example.com/v1", Some("OPENAI_API_KEY"))
                .checked()
                .unwrap(),
        );
        all.save(&data).unwrap();
        let text = std::fs::read_to_string(Endpoints::path(&data)).unwrap();
        assert!(text.contains("\"key_env\": \"OPENAI_API_KEY\""), "{text}");
        assert!(text.contains("\"protocol\": \"openai-chat\""), "{text}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(Endpoints::path(&data))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o077, 0, "{mode:o}");
        }
        assert_eq!(Endpoints::load(&data).unwrap(), all);
        assert_eq!(all.get("gpt").unwrap().model, "some-model");
        assert_eq!(all.get("other").unwrap_err().code, "unknown_endpoint");
    }

    /// A hand-edited file whose profile does not check is refused whole, with the profile named.
    #[test]
    fn a_file_with_a_bad_profile_is_refused() {
        let dir = crate::scratch::Scratch::new("endpoints-bad");
        let data = dir.to_path_buf();
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(
            Endpoints::path(&data),
            r#"{"endpoints":{"lan":{"protocol":"openai-chat","base_url":"http://10.0.0.5/v1","model":"m","key_env":"K","context_window":8192,"max_output":512}}}"#,
        )
        .unwrap();
        let error = Endpoints::load(&data).unwrap_err();
        assert_eq!(error.code, "endpoints_unreadable");
        assert!(error.message.contains("lan:"), "{}", error.message);
        std::fs::write(Endpoints::path(&data), r#"{"endpoints":{},"extra":1}"#).unwrap();
        assert_eq!(
            Endpoints::load(&data).unwrap_err().code,
            "endpoints_unreadable"
        );
    }
    #[test]
    fn extra_body_cannot_replace_adapter_specific_fields() {
        use Protocol::*;
        let mut e = endpoint("https://example.com/v1", Some("KEY"));
        for (protocol, field) in [
            (OpenaiResponses, "instructions"),
            (OpenaiResponses, "reasoning"),
            (OpenaiResponses, "previous_response_id"),
            (Gemini, "generationConfig"),
            (Gemini, "systemInstruction"),
            (Gemini, "toolConfig"),
            (GeminiIx, "previous_interaction_id"),
            (Anthropic, "output_config"),
            (MiniMax, "thinking"),
            (OpenCodeGo, "output_config"),
            (Vertex, "generationConfig"),
            (Vertex, "thinking"),
        ] {
            e.protocol = protocol;
            e.extra_body = Some(ExtraBody::from_iter([(
                field.into(),
                serde_json::Value::Null,
            )]));
            let error = e.check_request_fields().unwrap_err();
            assert!(error.message.contains(field));
        }
        e.protocol = OpenRouter;
        e.extra_body = Some(parse_extra_body(r#"{"reasoning":{"enabled":true}}"#).unwrap());
        e.check_request_fields().unwrap();
    }

    #[test]
    fn extra_body_takes_no_field_mukade_sets_and_no_credential() {
        let body = |value: serde_json::Value| value.as_object().unwrap().clone();
        let mut endpoint = endpoint("https://openrouter.ai/api/v1", Some("OPENROUTER_API_KEY"));
        endpoint.extra_body = Some(body(serde_json::json!({
            "provider": {"only": ["deepinfra/fp8"], "allow_fallbacks": false}
        })));
        assert!(endpoint.clone().checked().is_ok());
        for reserved in [
            "model",
            "messages",
            "tools",
            "response_format",
            "max_tokens",
        ] {
            endpoint.extra_body = Some(body(serde_json::json!({ reserved: 1 })));
            let error = endpoint.clone().checked().unwrap_err();
            assert!(error.to_string().contains(reserved), "{error}");
        }
        endpoint.extra_body = Some(body(serde_json::json!({
            "headers": {"authorization": "Bearer sk-or-v1-0123456789abcdef0123456789abcdef"}
        })));
        assert!(
            endpoint.checked().is_err(),
            "a key goes in an environment variable"
        );
        assert!(parse_extra_body("[1]").is_err(), "an object only");
        assert!(parse_extra_body(r#"{"provider": {"ignore": ["alibaba"]}}"#).is_ok());
    }
}
