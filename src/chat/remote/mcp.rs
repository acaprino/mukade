//! MCP client pool for `mukade ask remote --mcp`: connects to Streamable HTTP and stdio MCP
//! servers via `rmcp`, lists their tools, executes tool calls within the run's deadline, and
//! closes sessions / child processes cleanly on exit.
//!
//! Security rules match endpoint profiles (`profile.rs`): credentials live in environment
//! variables (`bearer_env`, `headers_env`), never echoed in errors; plain `http://` with
//! credentials is refused outside loopback; redirects are disabled; loopback bypasses proxies;
//! tool outputs sent back to the model are bounded.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use reqwest::header::{HeaderName, HeaderValue};
use rmcp::{
    RoleClient, ServiceError, ServiceExt,
    model::{CallToolRequestParams, CallToolResult, ClientInfo, ContentBlock, ResourceContents},
    service::RunningService,
    transport::streamable_http_client::{
        StreamableHttpClientTransport, StreamableHttpClientTransportConfig,
    },
};
use serde_json::Value;

use crate::ask::{
    AskError, ErrorKind, McpServerSpec, McpTransport, RemoteToolCall, map_chat_error,
};
use crate::chat::remote::{ToolCall, ToolDef, ToolResult, profile};

/// Maximum time to open a TCP connection to an HTTP MCP server.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Grace period for a stdio MCP child process to exit after closing stdin before killing it.
const CHILD_EXIT_GRACE: Duration = Duration::from_millis(500);
/// Maximum MCP servers connected for one `ask remote` run.
pub const MAX_MCP_SERVERS: usize = 32;
/// Maximum total tools advertised across all MCP servers in one run.
pub const MAX_MCP_TOOLS: usize = 512;
/// Maximum bytes of one tool result sent back to the model (256 KiB).
pub const MAX_TOOL_RESULT_BYTES: usize = 256 * 1024;

/// HTTP headers controlled by `rmcp` or HTTP framing that callers may not override.
const RESERVED_HEADERS: &[&str] = &[
    "accept",
    "mcp-session-id",
    "last-event-id",
    "host",
    "content-length",
    "content-type",
    "transfer-encoding",
    "connection",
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

struct ConnectedServer {
    label: String,
    name: Option<String>,
    running: RunningService<RoleClient, ClientInfo>,
    child: Option<tokio::process::Child>,
}

/// Active MCP server connections and their discovered tool catalog for one `ask remote` run.
pub struct McpPool {
    servers: Vec<ConnectedServer>,
    tools: Vec<ToolDef>,
    tool_routes: HashMap<String, usize>,
}

/// Run an async operation bounded by `deadline`, mapping expiry to [`ErrorKind::Timeout`].
pub(crate) async fn with_deadline<T>(
    deadline: Option<tokio::time::Instant>,
    what: &str,
    fut: impl std::future::Future<Output = T>,
) -> Result<T, AskError> {
    match deadline {
        Some(at) => tokio::time::timeout_at(at, fut).await.map_err(|_| {
            AskError::new(ErrorKind::Timeout, format!("{what} did not finish in time"))
        }),
        None => Ok(fut.await),
    }
}

fn is_reserved_header(name: &HeaderName) -> bool {
    RESERVED_HEADERS
        .iter()
        .any(|reserved| name.as_str().eq_ignore_ascii_case(reserved))
}

fn header_carries_credential(name: &HeaderName, value: &str) -> bool {
    let lower = name.as_str().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "authorization" | "proxy-authorization" | "cookie" | "x-api-key" | "api-key"
    ) || lower.contains("token")
        || lower.contains("secret")
        || lower.contains("key")
        || lower.contains("auth")
        || profile::shaped_credential(value)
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

fn parse_header_value(name: &HeaderName, raw: &str) -> Result<HeaderValue, AskError> {
    if raw.chars().any(char::is_control) {
        return Err(AskError::invalid(format!(
            "MCP header '{}' value holds a control character",
            name.as_str()
        )));
    }
    HeaderValue::from_str(raw).map_err(|_| {
        AskError::invalid(format!(
            "MCP header '{}' value is not a valid HTTP header value",
            name.as_str()
        ))
    })
}

fn validate_http(
    index: usize,
    name: Option<&str>,
    url: &str,
    bearer_env: Option<&str>,
    headers_env: &BTreeMap<String, String>,
    headers: &BTreeMap<String, String>,
) -> Result<ValidatedServer, AskError> {
    let bearer = match bearer_env {
        Some(env) => {
            profile::check_env_var_name("bearer_env", env).map_err(map_chat_error)?;
            profile::read_key(Some(env), |var| std::env::var(var).ok()).map_err(map_chat_error)?
        }
        None => None,
    };

    let mut resolved_headers: HashMap<HeaderName, HeaderValue> = HashMap::new();
    let mut has_credentials = bearer.is_some();

    for (raw_name, env) in headers_env {
        let header_name = parse_header_name(raw_name)?;
        if header_name == reqwest::header::AUTHORIZATION && bearer.is_some() {
            return Err(AskError::invalid(
                "MCP server sets both bearer_env and an Authorization header",
            ));
        }
        if resolved_headers.contains_key(&header_name) {
            return Err(AskError::invalid(format!(
                "MCP server repeats header '{}'",
                header_name.as_str()
            )));
        }
        profile::check_env_var_name("headers_env", env).map_err(map_chat_error)?;
        let value = profile::read_key(Some(env), |var| std::env::var(var).ok())
            .map_err(map_chat_error)?
            .ok_or_else(|| AskError::invalid(format!("environment variable {env} is not set")))?;
        if header_carries_credential(&header_name, &value) {
            has_credentials = true;
        }
        let header_value = parse_header_value(&header_name, &value)?;
        resolved_headers.insert(header_name, header_value);
    }

    for (raw_name, value) in headers {
        let header_name = parse_header_name(raw_name)?;
        if header_name == reqwest::header::AUTHORIZATION && bearer.is_some() {
            return Err(AskError::invalid(
                "MCP server sets both bearer_env and an Authorization header",
            ));
        }
        if resolved_headers.contains_key(&header_name) {
            return Err(AskError::invalid(format!(
                "MCP server repeats header '{}'",
                header_name.as_str()
            )));
        }
        if header_carries_credential(&header_name, value) {
            has_credentials = true;
        }
        let header_value = parse_header_value(&header_name, value)?;
        resolved_headers.insert(header_name, header_value);
    }

    let checked_url = profile::check_http_url(url, has_credentials).map_err(map_chat_error)?;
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
    if command.trim().is_empty() {
        return Err(AskError::invalid("MCP stdio command is empty"));
    }
    if command.chars().any(char::is_control) {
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
                dir.display()
            )));
        }
    }
    let label = name
        .map(str::to_string)
        .unwrap_or_else(|| format!("mcp#{}", index + 1));
    Ok(ValidatedServer::Stdio {
        label,
        name: name.map(str::to_string),
        command: command.to_string(),
        args: args.to_vec(),
        env: env.clone(),
        cwd: cwd.map(Path::to_path_buf),
    })
}

async fn validate_specs(specs: &[McpServerSpec]) -> Result<Vec<ValidatedServer>, AskError> {
    if specs.len() > MAX_MCP_SERVERS {
        return Err(AskError::invalid(format!(
            "too many MCP servers ({}, at most {MAX_MCP_SERVERS})",
            specs.len()
        )));
    }
    let mut validated = Vec::with_capacity(specs.len());
    for (index, spec) in specs.iter().enumerate() {
        if let Some(name) = &spec.name
            && (name.trim().is_empty() || name.chars().any(char::is_control))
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
    Ok(validated)
}

fn build_mcp_http_client(url: &str, timeout: Duration) -> Result<reqwest::Client, AskError> {
    // Do not set a global request timeout on the reqwest client: Streamable HTTP may hold a
    // long-lived SSE stream open; individual MCP RPCs are bounded with `with_deadline`.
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
    deadline: Option<tokio::time::Instant>,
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
            let running = with_deadline(
                deadline,
                &format!("connecting to MCP server '{label}'"),
                ClientInfo::default().serve(transport),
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
            let program = crate::exe::spawnable(&command);
            let program = if Path::new(&program).components().count() > 1 {
                std::path::absolute(&program)
                    .map(|path| path.to_string_lossy().into_owned())
                    .unwrap_or(program)
            } else {
                program
            };
            let mut cmd = tokio::process::Command::new(&program);
            cmd.args(&args)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .kill_on_drop(true);
            if let Some(dir) = &cwd {
                cmd.current_dir(dir);
            }
            if !env.is_empty() {
                cmd.envs(&env);
            }
            let mut child = cmd.spawn().map_err(|error| {
                AskError::new(
                    ErrorKind::Spawn,
                    format!("could not start MCP server '{label}': {error}"),
                )
            })?;
            let stdin = child.stdin.take().ok_or_else(|| {
                AskError::new(
                    ErrorKind::Spawn,
                    format!("MCP server '{label}' has no stdin pipe"),
                )
            })?;
            let stdout = child.stdout.take().ok_or_else(|| {
                AskError::new(
                    ErrorKind::Spawn,
                    format!("MCP server '{label}' has no stdout pipe"),
                )
            })?;
            let init = with_deadline(
                deadline,
                &format!("initializing MCP server '{label}'"),
                ClientInfo::default().serve((stdout, stdin)),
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
                Err(timeout) => {
                    terminate_child(&mut child).await;
                    return Err(timeout);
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

async fn terminate_child(child: &mut tokio::process::Child) {
    if tokio::time::timeout(CHILD_EXIT_GRACE, child.wait())
        .await
        .is_err()
    {
        let _ = child.kill().await;
        let _ = child.wait().await;
    }
}

async fn close_server(server: ConnectedServer) {
    let _ = tokio::time::timeout(Duration::from_secs(2), server.running.cancel()).await;
    if let Some(mut child) = server.child {
        terminate_child(&mut child).await;
    }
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
        map.entry("properties".to_string())
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
    }
    Value::Object(map)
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

/// Format an MCP [`CallToolResult`] into the string payload sent back to the model.
pub(crate) fn format_tool_result(result: &CallToolResult) -> String {
    let mut parts: Vec<String> = Vec::new();
    for block in &result.content {
        match block {
            ContentBlock::Text(text) => {
                if !text.text.is_empty() {
                    parts.push(text.text.clone());
                }
            }
            ContentBlock::Resource(embedded) => match &embedded.resource {
                ResourceContents::TextResourceContents { text, .. } => {
                    if !text.is_empty() {
                        parts.push(text.clone());
                    }
                }
                ResourceContents::BlobResourceContents { uri, .. } => {
                    parts.push(format!("[binary resource: {uri}]"));
                }
                _ => {}
            },
            ContentBlock::ResourceLink(link) => {
                parts.push(format!("[resource link: {} ({})]", link.name, link.uri));
            }
            ContentBlock::Image(image) => {
                parts.push(format!("[image: {}]", image.mime_type));
            }
            ContentBlock::Audio(audio) => {
                parts.push(format!("[audio: {}]", audio.mime_type));
            }
            _ => {}
        }
    }
    let body = if !parts.is_empty() {
        parts.join("\n")
    } else if let Some(structured) = &result.structured_content {
        serde_json::to_string(structured).unwrap_or_default()
    } else if result.is_error == Some(true) {
        "tool returned an error".to_string()
    } else {
        String::new()
    };
    let text = if result.is_error == Some(true) && !body.to_ascii_lowercase().starts_with("error") {
        format!("Error: {body}")
    } else {
        body
    };
    truncate_utf8(&text, MAX_TOOL_RESULT_BYTES)
}

fn parse_tool_arguments(value: &Value) -> Result<serde_json::Map<String, Value>, &'static str> {
    match value {
        Value::Object(map) => Ok(map.clone()),
        Value::Null => Ok(serde_json::Map::new()),
        Value::String(raw) => match serde_json::from_str::<Value>(raw) {
            Ok(Value::Object(map)) => Ok(map),
            _ => Err("tool arguments must be a JSON object"),
        },
        _ => Err("tool arguments must be a JSON object"),
    }
}

impl McpPool {
    /// Validate every spec, connect to all MCP servers, and discover their tools.
    /// Any partial connection is cleanly closed if a later server fails.
    pub async fn connect(
        specs: &[McpServerSpec],
        deadline: Option<tokio::time::Instant>,
    ) -> Result<Self, AskError> {
        let validated = validate_specs(specs).await?;
        let mut servers: Vec<ConnectedServer> = Vec::with_capacity(validated.len());
        let mut tools: Vec<ToolDef> = Vec::new();
        let mut tool_routes: HashMap<String, usize> = HashMap::new();

        for item in validated {
            let connected = match connect_one(item, deadline).await {
                Ok(server) => server,
                Err(error) => {
                    for prev in servers {
                        close_server(prev).await;
                    }
                    return Err(error);
                }
            };
            let server_index = servers.len();
            let listed = with_deadline(
                deadline,
                &format!("listing tools from MCP server '{}'", connected.label),
                connected.running.list_all_tools(),
            )
            .await;
            let mcp_tools = match listed {
                Ok(Ok(list)) => list,
                Ok(Err(_)) => {
                    let label = connected.label.clone();
                    close_server(connected).await;
                    for prev in servers {
                        close_server(prev).await;
                    }
                    return Err(AskError::new(
                        ErrorKind::Failed,
                        format!("could not list tools from MCP server '{label}'"),
                    ));
                }
                Err(timeout) => {
                    close_server(connected).await;
                    for prev in servers {
                        close_server(prev).await;
                    }
                    return Err(timeout);
                }
            };
            for tool in mcp_tools {
                let tool_name = tool.name.into_owned();
                if tool_name.trim().is_empty() {
                    let label = connected.label.clone();
                    close_server(connected).await;
                    for prev in servers {
                        close_server(prev).await;
                    }
                    return Err(AskError::new(
                        ErrorKind::Answer,
                        format!("MCP server '{label}' advertised a tool with an empty name"),
                    ));
                }
                if let Some(&existing_idx) = tool_routes.get(&tool_name) {
                    let first_label = servers[existing_idx].label.clone();
                    let second_label = connected.label.clone();
                    close_server(connected).await;
                    for prev in servers {
                        close_server(prev).await;
                    }
                    return Err(AskError::invalid(format!(
                        "MCP servers '{first_label}' and '{second_label}' both expose tool '{tool_name}'"
                    )));
                }
                if tools.len() >= MAX_MCP_TOOLS {
                    close_server(connected).await;
                    for prev in servers {
                        close_server(prev).await;
                    }
                    return Err(AskError::invalid(format!(
                        "MCP servers expose more than {MAX_MCP_TOOLS} tools"
                    )));
                }
                tool_routes.insert(tool_name.clone(), server_index);
                tools.push(ToolDef {
                    name: tool_name,
                    description: tool.description.map(|d| d.into_owned()),
                    schema: normalize_tool_schema(tool.input_schema.as_ref()),
                });
            }
            servers.push(connected);
        }

        Ok(Self {
            servers,
            tools,
            tool_routes,
        })
    }

    /// All discovered tools formatted for the remote model.
    pub fn tools(&self) -> &[ToolDef] {
        &self.tools
    }

    /// Invoke one tool requested by the model. Unknown tools, non-object arguments, and MCP
    /// JSON-RPC tool errors are returned to the model as error tool responses so it can recover;
    /// transport failures and timeouts abort the run.
    pub async fn call(
        &self,
        call: &ToolCall,
        deadline: Option<tokio::time::Instant>,
    ) -> Result<(ToolResult, RemoteToolCall), AskError> {
        let started = Instant::now();
        let Some(&server_index) = self.tool_routes.get(&call.name) else {
            let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            return Ok((
                ToolResult {
                    call_id: call.call_id.clone(),
                    name: call.name.clone(),
                    content: format!("Error: unknown tool '{}'", call.name),
                },
                RemoteToolCall {
                    name: call.name.clone(),
                    server: None,
                    is_error: true,
                    duration_ms,
                },
            ));
        };
        let server = &self.servers[server_index];
        let args = match parse_tool_arguments(&call.arguments) {
            Ok(args) => args,
            Err(reason) => {
                let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
                return Ok((
                    ToolResult {
                        call_id: call.call_id.clone(),
                        name: call.name.clone(),
                        content: format!("Error: {reason}"),
                    },
                    RemoteToolCall {
                        name: call.name.clone(),
                        server: server.name.clone(),
                        is_error: true,
                        duration_ms,
                    },
                ));
            }
        };
        let params = CallToolRequestParams::new(call.name.clone()).with_arguments(args);
        let called = with_deadline(
            deadline,
            &format!("MCP tool '{}'", call.name),
            server.running.call_tool(params),
        )
        .await?;
        let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        match called {
            Ok(result) => {
                let is_error = result.is_error == Some(true);
                let content = format_tool_result(&result);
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
                    },
                ))
            }
            Err(ServiceError::McpError(err)) => {
                let content =
                    truncate_utf8(&format!("Error: {}", err.message), MAX_TOOL_RESULT_BYTES);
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
                    },
                ))
            }
            Err(ServiceError::Timeout { .. }) => Err(AskError::new(
                ErrorKind::Timeout,
                format!("MCP tool '{}' did not finish in time", call.name),
            )),
            Err(_) => Err(AskError::new(
                ErrorKind::Failed,
                format!(
                    "MCP server '{}' failed while calling tool '{}'",
                    server.label, call.name
                ),
            )),
        }
    }

    /// Shut down every MCP session and terminate any spawned stdio child processes.
    pub async fn close(self) {
        for server in self.servers {
            close_server(server).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rmcp::model::TextContent;
    use serde_json::json;

    #[test]
    fn normalize_tool_schema_adds_object_type_when_missing() {
        let empty = serde_json::Map::new();
        assert_eq!(
            normalize_tool_schema(&empty),
            json!({"type": "object", "properties": {}})
        );
        let mut typed = serde_json::Map::new();
        typed.insert("type".into(), json!("object"));
        assert_eq!(normalize_tool_schema(&typed), json!({"type": "object"}));
    }

    #[test]
    fn format_tool_result_handles_text_structured_and_errors() {
        let ok = CallToolResult::success(vec![
            ContentBlock::Text(TextContent::new("line 1")),
            ContentBlock::Text(TextContent::new("line 2")),
        ]);
        assert_eq!(format_tool_result(&ok), "line 1\nline 2");

        let structured: CallToolResult = serde_json::from_value(json!({
            "content": [],
            "structuredContent": {"count": 3},
            "isError": false
        }))
        .unwrap();
        assert_eq!(format_tool_result(&structured), r#"{"count":3}"#);

        let err = CallToolResult::error(vec![ContentBlock::Text(TextContent::new("not found"))]);
        assert_eq!(format_tool_result(&err), "Error: not found");
    }

    #[test]
    fn truncate_utf8_respects_char_boundaries() {
        let s = "è".repeat(100);
        let cut = truncate_utf8(&s, 30);
        assert!(cut.len() <= 30);
        assert!(cut.ends_with("\n[truncated]"));
    }

    #[test]
    fn parse_tool_arguments_handles_object_null_and_json_string() {
        assert_eq!(
            parse_tool_arguments(&json!({"a": 1})).unwrap().get("a"),
            Some(&json!(1))
        );
        assert!(parse_tool_arguments(&Value::Null).unwrap().is_empty());
        assert_eq!(
            parse_tool_arguments(&json!(r#"{"b":2}"#)).unwrap().get("b"),
            Some(&json!(2))
        );
        assert!(parse_tool_arguments(&json!([1, 2])).is_err());
        assert!(parse_tool_arguments(&json!("not json")).is_err());
    }

    #[test]
    fn validate_http_rejects_reserved_headers_and_plaintext_credentials() {
        let mut reserved = BTreeMap::new();
        reserved.insert("Accept".into(), "application/json".into());
        assert!(
            validate_http(
                0,
                None,
                "http://127.0.0.1:8080/mcp",
                None,
                &BTreeMap::new(),
                &reserved
            )
            .is_err()
        );

        let mut secret_header = BTreeMap::new();
        secret_header.insert("Authorization".into(), "Bearer supersecret".into());
        let Err(err) = validate_http(
            0,
            None,
            "http://10.0.0.5:8080/mcp",
            None,
            &BTreeMap::new(),
            &secret_header,
        ) else {
            panic!("expected plain HTTP non-loopback with Authorization to fail");
        };
        assert_eq!(err.kind, ErrorKind::Invalid);
        assert!(!err.message.contains("supersecret"));

        // Loopback allows plain HTTP with Authorization header.
        assert!(
            validate_http(
                0,
                Some("local"),
                "http://127.0.0.1:8080/mcp",
                None,
                &BTreeMap::new(),
                &secret_header,
            )
            .is_ok()
        );
    }
}
