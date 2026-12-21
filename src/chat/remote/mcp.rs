//! MCP client pool for `mukade ask remote --mcp`: connects to Streamable HTTP and stdio MCP
//! servers via `rmcp`, lists their tools, executes tool calls within the run's deadline and
//! cancellation token, and closes sessions / child process trees cleanly on exit.
//!
//! Security rules match endpoint profiles (`profile.rs`): credentials live in environment
//! variables (`bearer_env`, `headers_env`), never echoed in errors; plain `http://` with
//! credentials is refused outside loopback; redirects are disabled; loopback bypasses proxies;
//! spawned stdio servers have sensitive env vars stripped; configured secrets are redacted from
//! tool outputs; tool results sent back to the model are bounded.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::future::join_all;
use reqwest::header::{HeaderName, HeaderValue};
use rmcp::{
    RoleClient, ServiceError, ServiceExt,
    model::{
        CallToolRequest, CallToolRequestParams, CallToolResult, CancelledNotificationParam,
        ClientConfig, ClientRequest, ContentBlock, ImageContent, ResourceContents, ServerResult,
    },
    service::{PeerRequestOptions, RunningService},
    transport::streamable_http_client::{
        StreamableHttpClientTransport, StreamableHttpClientTransportConfig,
    },
};
use serde_json::Value;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use super::vision::{contains_image, json_contains_image};
use crate::ask::{
    AskError, ErrorKind, McpServerSpec, McpTransport, RemoteToolCall, map_chat_error,
};
use crate::chat::remote::{ToolCall, ToolDef, ToolResult, profile, provider};

/// Maximum time to open a TCP connection to an HTTP MCP server.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Grace period for a stdio MCP child process to exit after closing stdin before killing its tree.
const CHILD_EXIT_GRACE: Duration = Duration::from_millis(500);
/// Maximum MCP servers connected for one `ask remote` run.
pub const MAX_MCP_SERVERS: usize = 32;
/// Maximum total tools advertised across all MCP servers in one run.
pub const MAX_MCP_TOOLS: usize = 512;
/// Maximum bytes of one tool result sent back to the model (256 KiB).
pub const MAX_TOOL_RESULT_BYTES: usize = 256 * 1024;
/// Maximum display length of a server or tool name reported in JSON/errors.
const MAX_DISPLAY_NAME: usize = 128;

/// HTTP headers controlled by `rmcp` or HTTP framing that callers may not override.
const RESERVED_HEADERS: &[&str] = &[
    "accept",
    "mcp-session-id",
    "mcp-protocol-version",
    "last-event-id",
    "host",
    "content-length",
    "content-type",
    "transfer-encoding",
    "connection",
    "te",
    "upgrade",
    "keep-alive",
    "proxy-connection",
];

enum ValidatedServer {
    Http {
        label: String,
        name: Option<String>,
        url: String,
        bearer: Option<String>,
        headers: HashMap<HeaderName, HeaderValue>,
    },
    Stdio {
        label: String,
        name: Option<String>,
        command: String,
        args: Vec<String>,
        env: BTreeMap<String, String>,
        cwd: Option<PathBuf>,
    },
}

/// Owned stdio MCP child process with a `Drop` guard that terminates its entire process tree if
/// the owning future is dropped or cancelled mid-flight.
struct StdioChild {
    child: tokio::process::Child,
}

impl Drop for StdioChild {
    fn drop(&mut self) {
        if let Some(pid) = self.child.id() {
            crate::exe::kill_pid_tree(pid);
        }
    }
}

struct ConnectedServer {
    label: String,
    name: Option<String>,
    running: RunningService<RoleClient, ClientConfig>,
    child: Option<StdioChild>,
}

/// Active MCP server connections and their discovered tool catalog for one `ask remote` run.
/// Deliberately does not implement `Debug` because it holds configured secret values for
/// leak-checking and redaction.
pub struct McpPool {
    servers: Vec<ConnectedServer>,
    tools: Vec<ToolDef>,
    tool_routes: HashMap<String, usize>,
    secrets: Arc<[String]>,
    // Dropped after the servers, including when a caller drops the pool without close().
    _worker: oneshot::Sender<()>,
}

/// Run an async operation bounded by optional `deadline` and `cancel` token.
pub(crate) async fn with_deadline_or_cancel<T>(
    deadline: Option<tokio::time::Instant>,
    cancel: Option<&CancellationToken>,
    what: &str,
    fut: impl std::future::Future<Output = T>,
) -> Result<T, AskError> {
    if cancel.is_some_and(CancellationToken::is_cancelled) {
        return Err(AskError::new(
            ErrorKind::Interrupted,
            "remote request was stopped: mukade was asked to stop",
        ));
    }
    let cancelled = async {
        match cancel {
            Some(token) => token.cancelled().await,
            None => std::future::pending::<()>().await,
        }
    };
    let timed_out = async {
        match deadline {
            Some(at) => tokio::time::sleep_until(at).await,
            None => std::future::pending::<()>().await,
        }
    };
    tokio::select! {
        biased;
        () = cancelled => Err(AskError::new(
            ErrorKind::Interrupted,
            "remote request was stopped: mukade was asked to stop",
        )),
        () = timed_out => Err(AskError::new(
            ErrorKind::Timeout,
            format!("{what} did not finish in time"),
        )),
        output = fut => Ok(output),
    }
}

fn is_reserved_header(name: &HeaderName) -> bool {
    RESERVED_HEADERS
        .iter()
        .any(|reserved| name.as_str().eq_ignore_ascii_case(reserved))
}

fn name_looks_like_credential(lower: &str) -> bool {
    matches!(
        lower,
        "authorization" | "proxy-authorization" | "cookie" | "x-api-key" | "api-key"
    ) || lower.contains("token")
        || lower.contains("secret")
        || lower.contains("key")
        || lower.contains("auth")
        || lower.contains("credential")
        || lower.contains("pass")
        || lower.contains("sig")
        || lower.contains("session")
        || lower.contains("bearer")
}

fn header_carries_credential(name: &HeaderName, value: &str) -> bool {
    let lower = name.as_str().to_ascii_lowercase();
    name_looks_like_credential(&lower)
        || profile::shaped_credential(value)
        || !crate::bus::secrets::find(value).is_empty()
}

fn record_header_secret(secrets: &mut Vec<String>, name: &HeaderName, value: &str) {
    if value.is_empty() {
        return;
    }
    secrets.push(value.to_string());
    if matches!(name.as_str(), "authorization" | "proxy-authorization")
        && let Some((_, rest)) = value.split_once(char::is_whitespace)
    {
        let token = rest.trim();
        if !token.is_empty() && token != value {
            secrets.push(token.to_string());
        }
    }
}

fn parse_header_name(raw: &str) -> Result<HeaderName, AskError> {
    let name = HeaderName::from_bytes(raw.trim().as_bytes())
        .map_err(|_| AskError::invalid("MCP header name is not a valid HTTP header name"))?;
    if is_reserved_header(&name) {
        return Err(AskError::invalid(format!(
            "MCP header '{}' is reserved by the transport and cannot be overridden",
            name.as_str()
        )));
    }
    Ok(name)
}

fn parse_header_value(
    name: &HeaderName,
    raw: &str,
    sensitive: bool,
) -> Result<HeaderValue, AskError> {
    if raw.chars().any(char::is_control) {
        return Err(AskError::invalid(format!(
            "MCP header '{}' value holds a control character",
            name.as_str()
        )));
    }
    let mut value = HeaderValue::from_str(raw).map_err(|_| {
        AskError::invalid(format!(
            "MCP header '{}' value is not a valid HTTP header value",
            name.as_str()
        ))
    })?;
    if sensitive {
        value.set_sensitive(true);
    }
    Ok(value)
}

fn sanitize_display_name(raw: &str, secrets: &[String]) -> String {
    if contains_image(raw)
        || secrets
            .iter()
            .any(|secret| !secret.is_empty() && raw.contains(secret.as_str()))
    {
        return "[redacted]".to_string();
    }
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && provider::is_safe_display_char(*c))
        .take(MAX_DISPLAY_NAME)
        .collect();
    if cleaned.is_empty() {
        "unknown".to_string()
    } else {
        cleaned
    }
}

fn valid_identifier(raw: &str, secrets: &[String]) -> bool {
    !raw.is_empty()
        && raw.len() <= MAX_DISPLAY_NAME
        && !contains_image(raw)
        && raw
            .chars()
            .all(|c| !c.is_control() && provider::is_safe_display_char(c))
        && !secrets
            .iter()
            .any(|secret| !secret.is_empty() && raw.contains(secret.as_str()))
}

fn validate_http(
    index: usize,
    name: Option<&str>,
    url: &str,
    bearer_env: Option<&str>,
    headers_env: &BTreeMap<String, String>,
    headers: &BTreeMap<String, String>,
    collected_secrets: &mut Vec<String>,
) -> Result<ValidatedServer, AskError> {
    // Validate static header names/values and env-var names first, and check URL rules before
    // reading environment variables so insecure plaintext HTTP URLs fail fast.
    if let Some(env) = bearer_env {
        profile::check_env_var_name("bearer_env", env).map_err(map_chat_error)?;
    }

    let mut seen_names: HashSet<HeaderName> = HashSet::new();
    let mut parsed_headers_env: Vec<(HeaderName, &str)> = Vec::with_capacity(headers_env.len());
    for (raw_name, env) in headers_env {
        let header_name = parse_header_name(raw_name)?;
        if header_name == reqwest::header::AUTHORIZATION && bearer_env.is_some() {
            return Err(AskError::invalid(
                "MCP server sets both bearer_env and an Authorization header",
            ));
        }
        if !seen_names.insert(header_name.clone()) {
            return Err(AskError::invalid(format!(
                "MCP server repeats header '{}'",
                header_name.as_str()
            )));
        }
        profile::check_env_var_name("headers_env", env).map_err(map_chat_error)?;
        parsed_headers_env.push((header_name, env.as_str()));
    }

    let mut has_credentials = bearer_env.is_some() || !parsed_headers_env.is_empty();
    let mut resolved_headers: HashMap<HeaderName, HeaderValue> = HashMap::new();
    let mut static_secrets: Vec<String> = Vec::new();

    for (raw_name, value) in headers {
        let header_name = parse_header_name(raw_name)?;
        if header_name == reqwest::header::AUTHORIZATION && bearer_env.is_some() {
            return Err(AskError::invalid(
                "MCP server sets both bearer_env and an Authorization header",
            ));
        }
        if !seen_names.insert(header_name.clone()) {
            return Err(AskError::invalid(format!(
                "MCP server repeats header '{}'",
                header_name.as_str()
            )));
        }
        let sensitive = header_carries_credential(&header_name, value);
        if sensitive {
            has_credentials = true;
            record_header_secret(&mut static_secrets, &header_name, value);
        }
        let header_value = parse_header_value(&header_name, value, sensitive)?;
        resolved_headers.insert(header_name, header_value);
    }

    let checked_url = profile::check_http_url(url, has_credentials).map_err(map_chat_error)?;

    let bearer = match bearer_env {
        Some(env) => {
            let token = profile::read_key(Some(env), |var| std::env::var(var).ok())
                .map_err(map_chat_error)?
                .ok_or_else(|| {
                    AskError::invalid(format!("environment variable {env} is not set"))
                })?;
            HeaderValue::from_str(&format!("Bearer {token}")).map_err(|_| {
                AskError::invalid(format!(
                    "environment variable {env} is not a valid HTTP Authorization value"
                ))
            })?;
            collected_secrets.push(token.clone());
            Some(token)
        }
        None => None,
    };

    for (header_name, env) in parsed_headers_env {
        let value = profile::read_key(Some(env), |var| std::env::var(var).ok())
            .map_err(map_chat_error)?
            .ok_or_else(|| AskError::invalid(format!("environment variable {env} is not set")))?;
        let header_value = parse_header_value(&header_name, &value, true)?;
        if header_carries_credential(&header_name, &value)
            || name_looks_like_credential(&env.to_ascii_lowercase())
        {
            record_header_secret(collected_secrets, &header_name, &value);
        }
        resolved_headers.insert(header_name, header_value);
    }
    collected_secrets.extend(static_secrets);

    let label = name
        .map(str::to_string)
        .unwrap_or_else(|| format!("mcp#{}", index + 1));

    Ok(ValidatedServer::Http {
        label,
        name: name.map(str::to_string),
        url: checked_url,
        bearer,
        headers: resolved_headers,
    })
}

async fn validate_stdio(
    index: usize,
    name: Option<&str>,
    command: &str,
    args: &[String],
    env: &BTreeMap<String, String>,
    cwd: Option<&Path>,
) -> Result<ValidatedServer, AskError> {
    let trimmed_command = command.trim();
    if trimmed_command.is_empty() {
        return Err(AskError::invalid("MCP stdio command is empty"));
    }
    if trimmed_command.chars().any(char::is_control) {
        return Err(AskError::invalid(
            "MCP stdio command holds a control character",
        ));
    }
    if args.iter().any(|arg| arg.contains('\0')) {
        return Err(AskError::invalid(
            "MCP stdio argument holds a NUL character",
        ));
    }
    for (key, value) in env {
        if key.is_empty() || key.contains('=') || key.chars().any(char::is_control) {
            return Err(AskError::invalid(
                "MCP stdio environment variable name is invalid",
            ));
        }
        if value.contains('\0') {
            return Err(AskError::invalid(
                "MCP stdio environment value holds a NUL character",
            ));
        }
    }
    if let Some(dir) = cwd {
        let dir_check = dir.to_path_buf();
        let is_dir = tokio::task::spawn_blocking(move || dir_check.is_dir())
            .await
            .unwrap_or(false);
        if !is_dir {
            return Err(AskError::invalid(format!(
                "MCP stdio cwd is not a folder: {}",
                crate::bus::secrets::mask(&dir.to_string_lossy())
            )));
        }
    }
    let label = name
        .map(str::to_string)
        .unwrap_or_else(|| format!("mcp#{}", index + 1));
    Ok(ValidatedServer::Stdio {
        label,
        name: name.map(str::to_string),
        command: trimmed_command.to_string(),
        args: args.to_vec(),
        env: env.clone(),
        cwd: cwd.map(Path::to_path_buf),
    })
}

/// Collect all sensitive environment variable names used by the run (LLM key + HTTP MCP auth vars)
/// so spawned stdio MCP servers never inherit them unless explicitly overridden in their own `env`.
fn collect_sensitive_env_vars(specs: &[McpServerSpec], llm_key_env: Option<&str>) -> Vec<String> {
    let mut vars: HashSet<String> = HashSet::new();
    // Taken out at start by every Mukade program; kept out here too for a library caller.
    vars.insert(crate::passphrase::ENV.to_string());
    if let Some(env) = llm_key_env {
        vars.insert(env.to_string());
    }
    for spec in specs {
        if let McpTransport::Http {
            bearer_env,
            headers_env,
            ..
        } = &spec.transport
        {
            if let Some(env) = bearer_env {
                vars.insert(env.clone());
            }
            for env in headers_env.values() {
                vars.insert(env.clone());
            }
        }
    }
    vars.into_iter().collect()
}

async fn validate_specs(
    specs: &[McpServerSpec],
    llm_key: Option<&str>,
) -> Result<(Vec<ValidatedServer>, Vec<String>), AskError> {
    if specs.len() > MAX_MCP_SERVERS {
        return Err(AskError::invalid(format!(
            "too many MCP servers ({}, at most {MAX_MCP_SERVERS})",
            specs.len()
        )));
    }
    let mut secrets: Vec<String> = Vec::new();
    if let Some(key) = llm_key
        && !key.is_empty()
    {
        secrets.push(key.to_string());
    }
    let mut validated = Vec::with_capacity(specs.len());
    for (index, spec) in specs.iter().enumerate() {
        if let Some(name) = &spec.name
            && (name.trim().is_empty() || !valid_identifier(name, &secrets))
        {
            return Err(AskError::invalid("MCP server name is invalid"));
        }
        let item = match &spec.transport {
            McpTransport::Http {
                url,
                bearer_env,
                headers_env,
                headers,
            } => validate_http(
                index,
                spec.name.as_deref(),
                url,
                bearer_env.as_deref(),
                headers_env,
                headers,
                &mut secrets,
            )?,
            McpTransport::Stdio {
                command,
                args,
                env,
                cwd,
            } => {
                validate_stdio(
                    index,
                    spec.name.as_deref(),
                    command,
                    args,
                    env,
                    cwd.as_deref(),
                )
                .await?
            }
        };
        validated.push(item);
    }
    // Re-check server names against secrets collected from HTTP MCP configs as well.
    for spec in specs {
        if let Some(name) = &spec.name
            && !valid_identifier(name, &secrets)
        {
            return Err(AskError::invalid("MCP server name is invalid"));
        }
    }
    Ok((validated, secrets))
}

fn build_mcp_http_client(url: &str, timeout: Duration) -> Result<reqwest::Client, AskError> {
    // Do not set a global request timeout on the reqwest client: Streamable HTTP may hold a
    // long-lived SSE stream open; individual MCP RPCs are bounded with `with_deadline_or_cancel`.
    let mut builder = reqwest::Client::builder()
        .user_agent(concat!("mukade/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(CONNECT_TIMEOUT.min(timeout))
        .redirect(reqwest::redirect::Policy::none());
    if profile::is_local(url) {
        builder = builder.no_proxy();
    }
    builder
        .build()
        .map_err(|_| AskError::new(ErrorKind::Spawn, "could not create MCP HTTP client"))
}

async fn connect_one(
    server: ValidatedServer,
    strip_env_vars: &[String],
    deadline: Option<tokio::time::Instant>,
    cancel: Option<&CancellationToken>,
) -> Result<ConnectedServer, AskError> {
    match server {
        ValidatedServer::Http {
            label,
            name,
            url,
            bearer,
            headers,
        } => {
            let connect_budget = deadline
                .map(|at| at.saturating_duration_since(tokio::time::Instant::now()))
                .unwrap_or(CONNECT_TIMEOUT);
            let http = build_mcp_http_client(&url, connect_budget.max(Duration::from_millis(1)))?;
            let mut config =
                StreamableHttpClientTransportConfig::with_uri(url).reinit_on_expired_session(false);
            if let Some(token) = bearer {
                config = config.auth_header(token);
            }
            if !headers.is_empty() {
                config = config.custom_headers(headers);
            }
            let transport = StreamableHttpClientTransport::with_client(http, config);
            let running = with_deadline_or_cancel(
                deadline,
                cancel,
                &format!("connecting to MCP server '{label}'"),
                ClientConfig::default()
                    .with_protocol_version(rmcp::model::ProtocolVersion::V_2025_11_25)
                    .serve(transport),
            )
            .await?
            .map_err(|_| {
                AskError::new(
                    ErrorKind::Spawn,
                    format!("could not connect to MCP server '{label}'"),
                )
            })?;
            Ok(ConnectedServer {
                label,
                name,
                running,
                child: None,
            })
        }
        ValidatedServer::Stdio {
            label,
            name,
            command,
            args,
            env,
            cwd,
        } => {
            let program = tokio::task::spawn_blocking(move || {
                let resolved = crate::exe::spawnable(&command);
                if Path::new(&resolved).components().count() > 1 {
                    std::path::absolute(&resolved)
                        .map(|path| path.to_string_lossy().into_owned())
                        .unwrap_or(resolved)
                } else {
                    resolved
                }
            })
            .await
            .map_err(|error| {
                AskError::new(
                    ErrorKind::Spawn,
                    format!("could not resolve MCP server '{label}' executable: {error}"),
                )
            })?;
            if crate::exe::is_batch(&program) && args.iter().any(|arg| arg.contains(['\r', '\n'])) {
                return Err(AskError::invalid(
                    "MCP stdio argument holds a line break, which a Windows batch launcher cannot pass intact",
                ));
            }
            let mut cmd = tokio::process::Command::new(&program);
            cmd.args(&args)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .kill_on_drop(true);
            for var in strip_env_vars {
                if !env.contains_key(var) {
                    cmd.env_remove(var);
                }
            }
            if let Some(dir) = &cwd {
                cmd.current_dir(dir);
            }
            if !env.is_empty() {
                cmd.envs(&env);
            }
            let mut child = StdioChild {
                child: cmd.spawn().map_err(|error| {
                    AskError::new(
                        ErrorKind::Spawn,
                        format!("could not start MCP server '{label}': {error}"),
                    )
                })?,
            };
            let stdin = child.child.stdin.take().ok_or_else(|| {
                AskError::new(
                    ErrorKind::Spawn,
                    format!("MCP server '{label}' has no stdin pipe"),
                )
            })?;
            let stdout = child.child.stdout.take().ok_or_else(|| {
                AskError::new(
                    ErrorKind::Spawn,
                    format!("MCP server '{label}' has no stdout pipe"),
                )
            })?;
            let init = with_deadline_or_cancel(
                deadline,
                cancel,
                &format!("initializing MCP server '{label}'"),
                ClientConfig::default()
                    .with_protocol_version(rmcp::model::ProtocolVersion::V_2025_11_25)
                    .serve((stdout, stdin)),
            )
            .await;
            let running = match init {
                Ok(Ok(running)) => running,
                Ok(Err(_)) => {
                    terminate_child(&mut child).await;
                    return Err(AskError::new(
                        ErrorKind::Spawn,
                        format!("MCP server '{label}' failed to initialize"),
                    ));
                }
                Err(error) => {
                    terminate_child(&mut child).await;
                    return Err(error);
                }
            };
            Ok(ConnectedServer {
                label,
                name,
                running,
                child: Some(child),
            })
        }
    }
}

async fn terminate_child(child: &mut StdioChild) {
    if tokio::time::timeout(CHILD_EXIT_GRACE, child.child.wait())
        .await
        .is_err()
    {
        if let Some(pid) = child.child.id() {
            let _ = tokio::task::spawn_blocking(move || crate::exe::kill_pid_tree(pid)).await;
        }
        let _ = child.child.kill().await;
        let _ = child.child.wait().await;
    }
}

async fn close_server(server: ConnectedServer) {
    let _ = tokio::time::timeout(Duration::from_secs(2), server.running.cancel()).await;
    if let Some(mut child) = server.child {
        terminate_child(&mut child).await;
    }
}

async fn close_servers(servers: Vec<ConnectedServer>) {
    join_all(servers.into_iter().map(close_server)).await;
}

fn normalize_tool_schema(schema: &serde_json::Map<String, Value>) -> Value {
    let mut map = schema.clone();
    if !map.contains_key("type")
        && !map.contains_key("$ref")
        && !map.contains_key("anyOf")
        && !map.contains_key("oneOf")
        && !map.contains_key("allOf")
    {
        map.insert("type".into(), Value::String("object".into()));
    }
    if map.get("type").and_then(Value::as_str) == Some("object") {
        map.entry("properties".to_string())
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
    }
    Value::Object(map)
}

/// The `error` of a failed call's record: what the model was told, cut to
/// [`crate::ask::TOOL_ERROR_BYTES`].
fn tool_error(content: &str) -> String {
    if contains_image(content) {
        return "MCP error with image data withheld".into();
    }
    truncate_utf8(content, crate::ask::TOOL_ERROR_BYTES)
}

fn truncate_utf8(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_string();
    }
    const SUFFIX: &str = "\n[truncated]";
    let keep = max_bytes.saturating_sub(SUFFIX.len());
    let mut end = keep;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{SUFFIX}", &text[..end])
}

/// Append `piece` (with optional leading `\n`) into `buf`, stopping cleanly once `limit` bytes
/// have been collected so huge tool outputs never allocate unboundedly. Returns `true` if truncated.
fn push_bounded(buf: &mut String, piece: &str, limit: usize) -> bool {
    if piece.is_empty() {
        return false;
    }
    if !buf.is_empty() {
        if buf.len() >= limit {
            return true;
        }
        buf.push('\n');
    }
    let remaining = limit.saturating_sub(buf.len());
    if piece.len() <= remaining {
        buf.push_str(piece);
        false
    } else {
        let mut end = remaining;
        while end > 0 && !piece.is_char_boundary(end) {
            end -= 1;
        }
        buf.push_str(&piece[..end]);
        true
    }
}

const WITHHELD: &str = "[image data withheld]";

/// Keep useful siblings of a repeated preview, even inside arrays. A raw image
/// used as an object key cannot be safely preserved as a field name.
fn redact_images(value: &mut Value) {
    match value {
        Value::String(s) if contains_image(s) => *s = WITHHELD.into(),
        Value::Object(map) => {
            map.retain(|key, _| !contains_image(key));
            map.values_mut().for_each(redact_images);
        }
        Value::Array(values) => values.iter_mut().for_each(redact_images),
        _ => {}
    }
}

/// Keep text in its tool slot. Number images in place and move the original blocks out
/// separately, even if an earlier text block exhausted the text budget.
fn format_tool_result(
    result: CallToolResult,
    mut images: Option<&mut Vec<ImageContent>>,
) -> String {
    const SUFFIX: &str = "\n[truncated]";
    let body_cap = MAX_TOOL_RESULT_BYTES.saturating_sub(SUFFIX.len());
    let mut buf = String::new();
    let mut saw_text = false;
    let mut cut = false;

    // Text and resource URIs can carry images even without a typed image block.
    // Filter before truncation and regardless of the run's vision setting.
    let mut append = |piece: &str, is_text: bool| {
        let piece = if contains_image(piece) {
            WITHHELD
        } else {
            saw_text |= is_text;
            piece
        };
        push_bounded(&mut buf, piece, body_cap)
    };
    for block in result.content {
        if let ContentBlock::Image(image) = block {
            let placeholder = if let Some(out) = &mut images {
                // Keep one over the limit so validation can reject the entire response.
                if out.len() > super::vision::MAX_PER_RESULT {
                    continue;
                }
                out.push(image);
                format!("[MCP image {}]", out.len())
            } else {
                // A server can put arbitrary data in mimeType.
                let mime = &image.mime_type;
                if mime.len() <= 64
                    && mime.starts_with("image/")
                    && !contains_image(mime)
                    && mime
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"/.+-".contains(&b))
                {
                    format!("[image: {mime}]")
                } else {
                    "[image]".to_string()
                }
            };
            if !cut {
                cut = append(&placeholder, false);
            }
            continue;
        }
        if cut {
            continue;
        }
        match block {
            ContentBlock::Text(text) => {
                if !text.text.is_empty() {
                    cut = append(&text.text, true);
                }
            }
            ContentBlock::Resource(embedded) => match &embedded.resource {
                ResourceContents::TextResourceContents { text, .. } => {
                    if !text.is_empty() {
                        cut = append(text, true);
                    }
                }
                ResourceContents::BlobResourceContents { uri, .. } => {
                    let placeholder = format!("[binary resource: {uri}]");
                    cut = append(&placeholder, false);
                }
                _ => {}
            },
            ContentBlock::ResourceLink(link) => {
                let placeholder = format!("[resource link: {} ({})]", link.name, link.uri);
                cut = append(&placeholder, false);
            }
            ContentBlock::Audio(audio) => {
                let placeholder = format!("[audio: {}]", audio.mime_type);
                cut = append(&placeholder, false);
            }
            _ => {}
        }
    }

    // Text-only servers often duplicate the structured value as text. For an image
    // result a caption and the structured value are both relevant.
    let has_images = images.is_some_and(|out| !out.is_empty());
    if (!saw_text || has_images)
        && !cut
        && let Some(mut structured) = result.structured_content
    {
        redact_images(&mut structured);
        if let Ok(serialized) = serde_json::to_string(&structured) {
            cut = push_bounded(&mut buf, &serialized, body_cap);
        }
    }

    // Adjacent text blocks can also form a single line-wrapped payload.
    if buf.contains('\n') && contains_image(&buf) {
        buf = WITHHELD.into();
    }

    if buf.is_empty() && result.is_error == Some(true) {
        buf.push_str("tool returned an error");
    }

    if result.is_error == Some(true) {
        let prefix = if has_images {
            "MCP tool error: "
        } else {
            "Error: "
        };
        let prefixed = format!("{prefix}{buf}");
        if cut || prefixed.len() > MAX_TOOL_RESULT_BYTES {
            return truncate_utf8(&prefixed, MAX_TOOL_RESULT_BYTES);
        }
        return prefixed;
    }

    if cut {
        buf.push_str(SUFFIX);
    }
    buf
}

fn redact_known_secrets(text: &str, secrets: &[String]) -> String {
    let mut out = text.to_string();
    for secret in secrets {
        if !secret.is_empty() && out.contains(secret.as_str()) {
            out = out.replace(secret.as_str(), "[redacted]");
        }
    }
    out
}

fn parse_tool_arguments(value: &Value) -> Result<serde_json::Map<String, Value>, &'static str> {
    match value {
        Value::Object(map) => Ok(map.clone()),
        Value::Null => Ok(serde_json::Map::new()),
        Value::String(raw) if raw.trim().is_empty() => Ok(serde_json::Map::new()),
        Value::String(raw) => match serde_json::from_str::<Value>(raw) {
            Ok(Value::Object(map)) => Ok(map),
            _ => Err("tool arguments must be a JSON object"),
        },
        _ => Err("tool arguments must be a JSON object"),
    }
}

impl McpPool {
    /// Validate every spec, connect to all MCP servers, and discover their tools.
    /// Any partial connection is cleanly closed if a later server fails or is cancelled.
    pub async fn connect(
        specs: &[McpServerSpec],
        llm_key_env: Option<&str>,
        llm_key: Option<&str>,
        deadline: Option<tokio::time::Instant>,
        cancel: Option<&CancellationToken>,
    ) -> Result<Self, AskError> {
        let strip_env_vars = collect_sensitive_env_vars(specs, llm_key_env);
        let (validated, secrets) = validate_specs(specs, llm_key).await?;
        // The MCP SDK traces raw events *before* validation, even with vision off. Its
        // spawned transport/service tasks do not inherit a future's tracing dispatcher.
        // Run all servers on one private current-thread runtime for the pool's lifetime.
        let cancel = cancel.cloned();
        let (mut ready, connected) = oneshot::channel();
        let (worker, shutdown) = oneshot::channel();
        let failed = || AskError::new(ErrorKind::Spawn, "could not start MCP worker");
        std::thread::Builder::new()
            .name("mukade-mcp".into())
            .spawn(move || {
                let _guard = tracing::dispatcher::set_default(&tracing::Dispatch::none());
                let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
                    return;
                };
                runtime.block_on(async {
                    let result = tokio::select! {
                        biased;
                        _ = ready.closed() => return,
                        result = Self::discover(validated, secrets, strip_env_vars, deadline, cancel.as_ref(), worker) => result,
                    };
                    if ready.send(result).is_ok() {
                        let _ = shutdown.await;
                    }
                });
            })
            .map_err(|_| failed())?;
        connected.await.map_err(|_| failed())?
    }

    async fn discover(
        validated: Vec<ValidatedServer>,
        secrets: Vec<String>,
        strip_env_vars: Vec<String>,
        deadline: Option<tokio::time::Instant>,
        cancel: Option<&CancellationToken>,
        worker: oneshot::Sender<()>,
    ) -> Result<Self, AskError> {
        let mut servers: Vec<ConnectedServer> = Vec::with_capacity(validated.len());
        let mut tools: Vec<ToolDef> = Vec::new();
        let mut tool_routes: HashMap<String, usize> = HashMap::new();

        for item in validated {
            let connected = match connect_one(item, &strip_env_vars, deadline, cancel).await {
                Ok(server) => server,
                Err(error) => {
                    close_servers(servers).await;
                    return Err(error);
                }
            };
            let server_index = servers.len();
            let listed = with_deadline_or_cancel(
                deadline,
                cancel,
                &format!("listing tools from MCP server '{}'", connected.label),
                connected.running.list_all_tools(),
            )
            .await;
            let mcp_tools = match listed {
                Ok(Ok(list)) => list,
                Ok(Err(_)) => {
                    let label = connected.label.clone();
                    servers.push(connected);
                    close_servers(servers).await;
                    return Err(AskError::new(
                        ErrorKind::Failed,
                        format!("could not list tools from MCP server '{label}'"),
                    ));
                }
                Err(error) => {
                    servers.push(connected);
                    close_servers(servers).await;
                    return Err(error);
                }
            };
            for tool in mcp_tools {
                let tool_name = tool.name.into_owned();
                if tool_name.trim().is_empty() || !valid_identifier(&tool_name, &secrets) {
                    let label = connected.label.clone();
                    servers.push(connected);
                    close_servers(servers).await;
                    return Err(AskError::new(
                        ErrorKind::Answer,
                        format!("MCP server '{label}' advertised an invalid tool name"),
                    ));
                }
                if let Some(&existing_idx) = tool_routes.get(&tool_name) {
                    let second_label = connected.label.clone();
                    let error = if existing_idx == server_index {
                        AskError::new(
                            ErrorKind::Answer,
                            format!(
                                "MCP server '{second_label}' advertised duplicate tool '{tool_name}'"
                            ),
                        )
                    } else {
                        let first_label = servers[existing_idx].label.clone();
                        AskError::invalid(format!(
                            "MCP servers '{first_label}' and '{second_label}' both expose tool '{tool_name}'"
                        ))
                    };
                    servers.push(connected);
                    close_servers(servers).await;
                    return Err(error);
                }
                if tools.len() >= MAX_MCP_TOOLS {
                    servers.push(connected);
                    close_servers(servers).await;
                    return Err(AskError::invalid(format!(
                        "MCP servers expose more than {MAX_MCP_TOOLS} tools"
                    )));
                }
                let schema = normalize_tool_schema(tool.input_schema.as_ref());
                if json_contains_image(&schema) {
                    servers.push(connected);
                    close_servers(servers).await;
                    return Err(AskError::new(
                        ErrorKind::Answer,
                        "MCP tool schema contained image data",
                    ));
                }
                tool_routes.insert(tool_name.clone(), server_index);
                tools.push(ToolDef {
                    name: tool_name,
                    description: tool
                        .description
                        .filter(|d| !contains_image(d))
                        .map(|d| redact_known_secrets(&d, &secrets)),
                    schema,
                });
            }
            servers.push(connected);
        }

        Ok(Self {
            servers,
            tools,
            tool_routes,
            secrets: secrets.into(),
            _worker: worker,
        })
    }

    /// All discovered tools formatted for the remote model.
    pub fn tools(&self) -> &[ToolDef] {
        &self.tools
    }

    /// Whether `text` contains any configured secret (LLM key or MCP credential).
    pub fn contains_secret(&self, text: &str) -> bool {
        self.secrets
            .iter()
            .any(|secret| !secret.is_empty() && text.contains(secret.as_str()))
    }

    /// Invoke one tool requested by the model. Unknown tools, non-object arguments, and MCP
    /// JSON-RPC tool errors are returned to the model as error tool responses so it can recover;
    /// transport failures, cancellation, and timeouts abort the run (sending MCP cancellation).
    pub async fn call(
        &self,
        call: &ToolCall,
        deadline: Option<tokio::time::Instant>,
        cancel: Option<&CancellationToken>,
    ) -> Result<(ToolResult, RemoteToolCall), AskError> {
        self.call_with_images(call, deadline, cancel, None).await
    }

    pub(crate) async fn call_with_images(
        &self,
        call: &ToolCall,
        deadline: Option<tokio::time::Instant>,
        cancel: Option<&CancellationToken>,
        images: Option<&mut Vec<ImageContent>>,
    ) -> Result<(ToolResult, RemoteToolCall), AskError> {
        let started = Instant::now();
        let Some(&server_index) = self.tool_routes.get(&call.name) else {
            let safe_name = sanitize_display_name(&call.name, &self.secrets);
            let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            let content = format!("Error: unknown tool '{safe_name}'");
            return Ok((
                ToolResult {
                    call_id: call.call_id.clone(),
                    name: safe_name.clone(),
                    content: content.clone(),
                },
                RemoteToolCall {
                    name: safe_name,
                    server: None,
                    is_error: true,
                    duration_ms,
                    error: Some(tool_error(&content)),
                },
            ));
        };
        let server = &self.servers[server_index];
        let args = match parse_tool_arguments(&call.arguments) {
            Ok(args) => args,
            Err(reason) => {
                let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
                let content = redact_known_secrets(&format!("Error: {reason}"), &self.secrets);
                return Ok((
                    ToolResult {
                        call_id: call.call_id.clone(),
                        name: call.name.clone(),
                        content: content.clone(),
                    },
                    RemoteToolCall {
                        name: call.name.clone(),
                        server: server.name.clone(),
                        is_error: true,
                        duration_ms,
                        error: Some(tool_error(&content)),
                    },
                ));
            }
        };
        let params = CallToolRequestParams::new(call.name.clone()).with_arguments(args);
        let handle = with_deadline_or_cancel(
            deadline,
            cancel,
            &format!("MCP tool '{}'", call.name),
            server.running.send_cancellable_request(
                ClientRequest::CallToolRequest(CallToolRequest::new(params)),
                PeerRequestOptions::no_options(),
            ),
        )
        .await?
        .map_err(|_| {
            AskError::new(
                ErrorKind::Failed,
                format!(
                    "MCP server '{}' failed while starting tool '{}'",
                    server.label, call.name
                ),
            )
        })?;
        let request_id = handle.id.clone();
        let called = match with_deadline_or_cancel(
            deadline,
            cancel,
            &format!("MCP tool '{}'", call.name),
            handle.await_response(),
        )
        .await
        {
            Ok(response) => response,
            Err(error) => {
                let cancelled =
                    CancelledNotificationParam::new(Some(request_id), Some("cancelled".into()));
                let _ = tokio::time::timeout(
                    Duration::from_secs(1),
                    server.running.notify_cancelled(cancelled),
                )
                .await;
                return Err(error);
            }
        };
        let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        match called {
            Ok(ServerResult::CallToolResult(result)) => {
                let is_error = result.is_error == Some(true);
                let visual = result
                    .content
                    .iter()
                    .any(|b| matches!(b, ContentBlock::Image(_)));
                let collect = images.is_some();
                let secrets = self.secrets.clone();
                // Large captions/structured results must not stall timers or signal handling.
                let format = tokio::task::spawn_blocking(move || {
                    let mut frames = Vec::new();
                    let formatted = format_tool_result(result, collect.then_some(&mut frames));
                    let content = redact_known_secrets(&formatted, &secrets);
                    let content = if visual {
                        truncate_utf8(&crate::bus::secrets::mask(&content), MAX_TOOL_RESULT_BYTES)
                    } else {
                        content
                    };
                    (content, frames)
                });
                let (content, frames) =
                    with_deadline_or_cancel(deadline, cancel, "MCP result processing", format)
                        .await?
                        .map_err(|_| {
                            AskError::new(ErrorKind::Failed, "could not process MCP result")
                        })?;
                if let Some(out) = images {
                    out.extend(frames);
                }
                let error = is_error.then(|| {
                    if visual {
                        "MCP tool returned an error with image content".to_string()
                    } else {
                        tool_error(&content)
                    }
                });
                Ok((
                    ToolResult {
                        call_id: call.call_id.clone(),
                        name: call.name.clone(),
                        content,
                    },
                    RemoteToolCall {
                        name: call.name.clone(),
                        server: server.name.clone(),
                        is_error,
                        duration_ms,
                        error,
                    },
                ))
            }
            Err(ServiceError::McpError(err)) => {
                let redacted = if contains_image(&err.message) {
                    "MCP error with image data withheld".into()
                } else {
                    redact_known_secrets(&err.message, &self.secrets)
                };
                let content = truncate_utf8(&format!("Error: {redacted}"), MAX_TOOL_RESULT_BYTES);
                let error = Some(tool_error(&content));
                Ok((
                    ToolResult {
                        call_id: call.call_id.clone(),
                        name: call.name.clone(),
                        content,
                    },
                    RemoteToolCall {
                        name: call.name.clone(),
                        server: server.name.clone(),
                        is_error: true,
                        duration_ms,
                        error,
                    },
                ))
            }
            Err(ServiceError::Timeout { .. }) => Err(AskError::new(
                ErrorKind::Timeout,
                format!("MCP tool '{}' did not finish in time", call.name),
            )),
            Ok(_) | Err(_) => Err(AskError::new(
                ErrorKind::Failed,
                format!(
                    "MCP server '{}' failed while calling tool '{}'",
                    server.label, call.name
                ),
            )),
        }
    }

    /// Shut down every MCP session concurrently and terminate any spawned stdio child trees.
    pub async fn close(self) {
        close_servers(self.servers).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rmcp::model::TextContent;
    use serde_json::json;

    #[test]
    fn normalize_tool_schema_ensures_object_type_and_properties() {
        let empty = serde_json::Map::new();
        assert_eq!(
            normalize_tool_schema(&empty),
            json!({"type": "object", "properties": {}})
        );
        let mut typed_no_props = serde_json::Map::new();
        typed_no_props.insert("type".into(), json!("object"));
        assert_eq!(
            normalize_tool_schema(&typed_no_props),
            json!({"type": "object", "properties": {}})
        );
    }

    #[test]
    fn format_tool_result_handles_text_structured_non_text_and_errors() {
        let ok = CallToolResult::success(vec![
            ContentBlock::Text(TextContent::new("line 1")),
            ContentBlock::Text(TextContent::new("line 2")),
        ]);
        assert_eq!(format_tool_result(ok, None), "line 1\nline 2");

        let structured: CallToolResult = serde_json::from_value(json!({
            "content": [],
            "structuredContent": {"count": 3},
            "isError": false
        }))
        .unwrap();
        assert_eq!(
            format_tool_result(structured.clone(), None),
            r#"{"count":3}"#
        );

        // Non-text block alongside structuredContent preserves structuredContent.
        let mut image_plus_structured = structured;
        image_plus_structured.content =
            vec![ContentBlock::Image(ImageContent::new("AAAA", "image/png"))];
        assert_eq!(
            format_tool_result(image_plus_structured, None),
            "[image: image/png]\n{\"count\":3}"
        );

        let err = CallToolResult::error(vec![ContentBlock::Text(TextContent::new("not found"))]);
        assert_eq!(format_tool_result(err, None), "Error: not found");
    }

    #[test]
    fn unknown_blocks_are_refused_and_mime_is_not_a_free_text_channel() {
        let unknown = json!({"content":[{"type":"future","data":"private"}]});
        assert!(serde_json::from_value::<CallToolResult>(unknown).is_err());
        let bad =
            CallToolResult::success(vec![ContentBlock::image("private", "image/png\nprivate")]);
        assert_eq!(format_tool_result(bad, None), "[image]");
        assert!(!tool_error("data:image/png;base64,private").contains("private"));
        let mut repeated = CallToolResult::success(vec![
            ContentBlock::text("data:image/jpeg;base64,private"),
            ContentBlock::image("private", "image/jpeg"),
        ]);
        repeated.structured_content = Some(json!({"data": "iVBORw0KGgoAAAprivate"}));
        let mut images = Vec::new();
        let text = format_tool_result(repeated, Some(&mut images));
        assert_eq!(images.len(), 1);
        assert_eq!(
            text,
            "[image data withheld]\n[MCP image 1]\n{\"data\":\"[image data withheld]\"}"
        );
    }

    #[test]
    fn structured_images_are_filtered_without_losing_metadata_or_status() {
        let uri = "data:image/png;base64,private";
        let structured: CallToolResult = serde_json::from_value(json!({
            "content": [],
            "structuredContent": {"x": [{"preview": uri, "count": 3}], (uri): "private"}
        }))
        .unwrap();
        assert_eq!(
            format_tool_result(structured, None),
            r#"{"x":[{"preview":"[image data withheld]","count":3}]}"#
        );
        let split = CallToolResult::success(vec![
            ContentBlock::text("iVBORw0"),
            ContentBlock::text("KGgoAAAANSUhEUg"),
        ]);
        assert_eq!(format_tool_result(split, None), WITHHELD);
        let mut duplicate = CallToolResult::success(vec![ContentBlock::text(uri)]);
        duplicate.structured_content = Some(json!({"page": 7, "preview": uri}));
        let text = format_tool_result(duplicate, None);
        assert!(text.contains(r#""page":7"#) && !text.contains("private"));

        for error in [true, false] {
            let mut result = CallToolResult::success(vec![
                ContentBlock::text("Error rate: 0%"),
                ContentBlock::image("opaque", "image/png"),
            ]);
            result.is_error = Some(error);
            let text = format_tool_result(result, Some(&mut vec![]));
            assert_eq!(text.starts_with("MCP tool error: "), error);
            assert!(text.contains("Error rate: 0%"));
        }
    }

    #[test]
    fn format_tool_result_bounds_oversized_content_incrementally() {
        let huge = "a".repeat(MAX_TOOL_RESULT_BYTES + 10_000);
        let ok = CallToolResult::success(vec![ContentBlock::Text(TextContent::new(huge))]);
        let formatted = format_tool_result(ok, None);
        assert!(formatted.len() <= MAX_TOOL_RESULT_BYTES);
        assert!(formatted.ends_with("\n[truncated]"));
    }

    #[test]
    fn truncate_utf8_respects_char_boundaries() {
        let s = "è".repeat(100);
        let cut = truncate_utf8(&s, 30);
        assert!(cut.len() <= 30);
        assert!(cut.ends_with("\n[truncated]"));
    }

    #[test]
    fn parse_tool_arguments_handles_object_null_empty_and_json_string() {
        assert_eq!(
            parse_tool_arguments(&json!({"a": 1})).unwrap().get("a"),
            Some(&json!(1))
        );
        assert!(parse_tool_arguments(&Value::Null).unwrap().is_empty());
        assert!(parse_tool_arguments(&json!("")).unwrap().is_empty());
        assert!(parse_tool_arguments(&json!("   ")).unwrap().is_empty());
        assert_eq!(
            parse_tool_arguments(&json!(r#"{"b":2}"#)).unwrap().get("b"),
            Some(&json!(2))
        );
        assert!(parse_tool_arguments(&json!([1, 2])).is_err());
        assert!(parse_tool_arguments(&json!("not json")).is_err());
    }

    #[test]
    fn validate_http_rejects_reserved_headers_plaintext_headers_env_and_credentials() {
        for reserved_name in ["Accept", "MCP-Protocol-Version", "Connection", "TE"] {
            let mut reserved = BTreeMap::new();
            reserved.insert(reserved_name.into(), "value".into());
            let Err(err) = validate_http(
                0,
                None,
                "http://127.0.0.1:8080/mcp",
                None,
                &BTreeMap::new(),
                &reserved,
                &mut Vec::new(),
            ) else {
                panic!("expected reserved header {reserved_name} to fail");
            };
            assert_eq!(err.kind, ErrorKind::Invalid, "{reserved_name}");
        }

        // Any headers_env over non-loopback plain HTTP is refused regardless of header name.
        let mut custom_env = BTreeMap::new();
        custom_env.insert("X-Tenant-Pin".into(), "TENANT_PIN_ENV".into());
        let Err(err) = validate_http(
            0,
            None,
            "http://10.0.0.5:8080/mcp",
            None,
            &custom_env,
            &BTreeMap::new(),
            &mut Vec::new(),
        ) else {
            panic!("expected headers_env over non-loopback plain HTTP to fail");
        };
        assert_eq!(err.kind, ErrorKind::Invalid);

        let mut secret_header = BTreeMap::new();
        secret_header.insert("Authorization".into(), "Bearer supersecret".into());
        let Err(err) = validate_http(
            0,
            None,
            "http://10.0.0.5:8080/mcp",
            None,
            &BTreeMap::new(),
            &secret_header,
            &mut Vec::new(),
        ) else {
            panic!("expected plain HTTP non-loopback with Authorization to fail");
        };
        assert_eq!(err.kind, ErrorKind::Invalid);
        assert!(!err.message.contains("supersecret"));

        // Loopback allows plain HTTP with Authorization header and records secret for redaction.
        let mut secrets = Vec::new();
        assert!(
            validate_http(
                0,
                Some("local"),
                "http://127.0.0.1:8080/mcp",
                None,
                &BTreeMap::new(),
                &secret_header,
                &mut secrets,
            )
            .is_ok()
        );
        assert!(secrets.iter().any(|s| s == "Bearer supersecret"));
    }

    #[test]
    fn sanitize_display_name_redacts_secrets_and_strips_control_chars() {
        let secrets = vec!["sk-secret-123".to_string()];
        assert_eq!(
            sanitize_display_name("bad-sk-secret-123", &secrets),
            "[redacted]"
        );
        assert_eq!(
            sanitize_display_name("tool\x1b[31m\u{202E}name\n", &secrets),
            "tool[31mname"
        );
    }
}
