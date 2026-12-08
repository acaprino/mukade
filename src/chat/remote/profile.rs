//! Endpoint profiles: `<data dir>/endpoints.json`, private to the user and written atomically.
//!
//! A profile names how to reach one model: its protocol, its base URL, the model's id, the *name*
//! of the environment variable that holds the key (never the key), the model's context window and
//! the output limit of one answer. The window and the limit are what the user declares: mukade
//! never guesses a window and keeps no price.

use crate::bus::ChatError;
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
/// The suffixes genai 0.7.7 turns into a reasoning setting (`ReasoningEffort::from_keyword`): a
/// model named `x-high` would be sent as `x` with `reasoning_effort: high`.
const REWRITTEN_SUFFIXES: [&str; 8] = [
    "zero", "none", "low", "medium", "high", "xhigh", "max", "minimal",
];

/// The wire protocol of an endpoint. Each is one adapter of the provider library, set from the
/// profile and never inferred from the model's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Protocol {
    /// Chat Completions (`POST <base>chat/completions`, `Authorization: Bearer`): OpenAI and any
    /// OpenAI-compatible server (vLLM, llama.cpp, LM Studio, Ollama's `/v1/`, OpenRouter, a gateway).
    OpenaiChat,
    /// The Responses API (`POST <base>responses`, `Authorization: Bearer`).
    OpenaiResponses,
    /// Anthropic Messages (`POST <base>messages`, `x-api-key`).
    Anthropic,
}

impl Protocol {
    pub const ALL: [Protocol; 3] = [
        Protocol::OpenaiChat,
        Protocol::OpenaiResponses,
        Protocol::Anthropic,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Protocol::OpenaiChat => "openai-chat",
            Protocol::OpenaiResponses => "openai-responses",
            Protocol::Anthropic => "anthropic",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == text)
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
    /// (a local OpenAI-compatible server); an Anthropic endpoint always has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_env: Option<String>,
    /// The model's context window in tokens, as the user declares it.
    pub context_window: u32,
    /// The most output tokens one answer may take; at most half the window.
    pub max_output: u32,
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

/// Whether the provider library would send a model under another name: a `ns::` prefix is taken as
/// a namespace and a reasoning keyword after the last `-` as a reasoning setting.
fn rewritten_model(model: &str) -> bool {
    model.contains("::")
        || model
            .rsplit_once('-')
            .is_some_and(|(_, last)| REWRITTEN_SUFFIXES.contains(&last))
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

/// The base URL checked and made to end with `/`, before its query: the protocol's path is joined
/// to it, and without the slash `…/v1` would lose `v1` or become `…/v1messages`.
fn base_url(text: &str, keyed: bool) -> Result<String, ChatError> {
    let mut url =
        reqwest::Url::parse(text.trim()).map_err(|_| invalid(format!("{text} is not a URL")))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(invalid("the base URL must start with https:// or http://"));
    }
    if url.host().is_none() {
        return Err(invalid("the base URL names no host"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(invalid(
            "the base URL holds a user or a password; the key goes in its environment variable",
        ));
    }
    if url.fragment().is_some() {
        return Err(invalid("the base URL may not have a #fragment"));
    }
    if url.scheme() == "http" && keyed && !local_host(&url) {
        return Err(invalid(
            "a key would travel unencrypted to another computer: use https, or a server on this computer",
        ));
    }
    if !url.path().ends_with('/') {
        let path = format!("{}/", url.path());
        url.set_path(&path);
    }
    Ok(url.to_string())
}

impl Endpoint {
    /// The profile checked, with its base URL ending in `/`.
    pub fn checked(mut self) -> Result<Self, ChatError> {
        if let Some(env) = &self.key_env
            && !valid_key_env(env)
        {
            return Err(invalid(format!(
                "{env} is not the name of an environment variable (letters, digits and _)"
            )));
        }
        if self.protocol == Protocol::Anthropic && self.key_env.is_none() {
            return Err(invalid("an anthropic endpoint needs --key-env"));
        }
        self.base_url = base_url(&self.base_url, self.key_env.is_some())?;
        // The library appends `messages` to an Anthropic base as text: a query would end up
        // before the path.
        if self.protocol == Protocol::Anthropic && self.base_url.contains('?') {
            return Err(invalid("an anthropic base URL may not have a ?query"));
        }
        let model = self.model.trim();
        if model.is_empty()
            || model.len() > MAX_MODEL
            || model.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(invalid(
                "the model is the provider's id for it: no spaces, at most 256 characters",
            ));
        }
        if rewritten_model(model) {
            return Err(invalid(format!(
                "model {model} cannot be used as it is named: the provider library would send a name ending in -{} as a reasoning setting, and a name with :: as a namespace",
                REWRITTEN_SUFFIXES.join(", -")
            )));
        }
        self.model = model.to_string();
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
        Ok(self)
    }

    /// The key, read now from the variable the profile names. `Ok(None)`: the endpoint takes none.
    pub fn key(&self, get: impl Fn(&str) -> Option<String>) -> Result<Option<String>, ChatError> {
        let Some(env) = &self.key_env else {
            return Ok(None);
        };
        match get(env).filter(|value| !value.trim().is_empty()) {
            Some(value) => Ok(Some(value)),
            None => Err(ChatError::new(
                "key_missing",
                format!(
                    "environment variable {env} is not set; the endpoint's key is read from it in the terminal that runs the member"
                ),
            )),
        }
    }
}

/// Every profile, by name.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoints {
    #[serde(default)]
    pub endpoints: BTreeMap<String, Endpoint>,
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

    /// The profiles in `data_dir`; none when the file is not there. A file that another account
    /// could write, or that does not parse, or that holds a profile that does not check, is refused
    /// whole: its base URLs decide where a key is sent.
    pub fn load(data_dir: &Path) -> Result<Self, ChatError> {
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
        let parsed: Endpoints = serde_json::from_slice(&bytes)
            .map_err(|error| unreadable(&path, format!("it is not a profile file ({error})")))?;
        let mut checked = Endpoints::default();
        for (name, endpoint) in parsed.endpoints {
            if !valid_name(&name) {
                return Err(unreadable(
                    &path,
                    format!("{name} is not a profile name (a-z, 0-9, - and _, at most 32)"),
                ));
            }
            let endpoint = endpoint
                .checked()
                .map_err(|error| unreadable(&path, format!("{name}: {}", error.message)))?;
            checked.endpoints.insert(name, endpoint);
        }
        Ok(checked)
    }

    /// Write every profile to `data_dir`, private, replacing the file atomically.
    pub fn save(&self, data_dir: &Path) -> Result<(), ChatError> {
        let path = Self::path(data_dir);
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
            ChatError::new(
                "unknown_endpoint",
                format!(
                    "no endpoint named {name}; add one with mukade chat endpoints add, list them with mukade chat endpoints"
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
            context_window: 32_000,
            max_output: 1024,
        }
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
        ] {
            let error = endpoint(url, key).checked().unwrap_err();
            assert_eq!(error.code, "invalid_endpoint", "{url}");
        }
        // Without a key, a server elsewhere on the network may be plain http.
        endpoint("http://10.0.0.5:8000/v1", None).checked().unwrap();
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
        let set = |name: &str| (name == "THE_KEY").then(|| "sk-value".to_string());
        assert_eq!(e.key(set).unwrap().as_deref(), Some("sk-value"));
        let keyless = endpoint("http://127.0.0.1:8000/v1", None)
            .checked()
            .unwrap();
        assert_eq!(keyless.key(none).unwrap(), None);
    }

    #[test]
    fn protocols_read_and_write_their_names() {
        for protocol in Protocol::ALL {
            assert_eq!(Protocol::parse(protocol.as_str()), Some(protocol));
            assert_eq!(
                serde_json::to_value(protocol).unwrap(),
                serde_json::json!(protocol.as_str())
            );
        }
        assert_eq!(Protocol::parse("ollama"), None);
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
}
