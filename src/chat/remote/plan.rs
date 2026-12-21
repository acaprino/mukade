//! Deterministic decisions from the current invocation, the saved profile and one
//! exact local variant. There is no state to update on provider success or failure.
use super::{Protocol, registry::Variant};
use crate::ask::{AskError, RemoteAskOpts};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SchemaMode {
    Auto,
    Strict,
    Tool,
    Json,
    Prompt,
}

impl SchemaMode {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "auto" => Some(Self::Auto),
            "strict" => Some(Self::Strict),
            "tool" => Some(Self::Tool),
            "json" => Some(Self::Json),
            "prompt" => Some(Self::Prompt),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Strict => "strict",
            Self::Tool => "tool",
            Self::Json => "json",
            Self::Prompt => "prompt",
        }
    }
}

/// Where the system prompt travels: in the protocol's system role, or ahead of the first user
/// turn for a model that refuses or ignores that role.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SystemMode {
    #[default]
    Native,
    Prepended,
}

impl SystemMode {
    pub const ALL: [SystemMode; 2] = [SystemMode::Native, SystemMode::Prepended];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Prepended => "prepended",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.as_str() == name)
    }
}

pub(crate) fn schema_mode(
    opts: &RemoteAskOpts,
    protocol: Protocol,
    saved: Option<SchemaMode>,
    row: Option<&Variant>,
) -> Result<Option<SchemaMode>, AskError> {
    use SchemaMode::*;
    let Some(schema) = opts.schema.as_ref() else {
        if opts.schema_mode.is_some() {
            return Err(AskError::invalid("--schema-mode requires --schema"));
        }
        return Ok(None);
    };
    let choice = match opts.schema_mode.as_deref() {
        Some(s) => SchemaMode::parse(s).ok_or_else(|| {
            AskError::invalid("--schema-mode takes auto, strict, tool, json or prompt")
        })?,
        None => saved.unwrap_or(Auto),
    };
    let object = schema.get("type").is_some_and(|t| t == "object")
        || (schema.get("type").is_none()
            && schema.get("properties").is_some_and(|p| p.is_object()));
    let json = object && matches!(protocol, Protocol::OpenaiChat | Protocol::OpenaiResponses);
    let tool = object
        && opts.mcp_servers.is_empty()
        && matches!(
            protocol,
            Protocol::OpenaiChat | Protocol::OpenaiResponses | Protocol::Anthropic
        )
        && !(protocol == Protocol::Anthropic && opts.effort.is_some());
    let mode = match choice {
        Auto if row.and_then(|v| v.structured) != Some(false) => Strict,
        Auto if tool && row.and_then(|v| v.tools) == Some(true) => Tool,
        Auto if json => Json,
        Auto => Prompt,
        Tool if !tool => {
            return Err(AskError::unsupported(
                "tool schema mode needs an object schema, no MCP and OpenAI Chat, Responses or Anthropic without effort",
            ));
        }
        Json if !json => {
            return Err(AskError::unsupported(
                "json schema mode needs an object schema and OpenAI Chat or Responses",
            ));
        }
        other => other,
    };
    Ok(Some(mode))
}

pub(crate) fn warnings(row: &Variant, opts: &RemoteAskOpts, budget: Option<u32>) -> Vec<String> {
    let mut notes = Vec::new();
    if row.status.as_deref() == Some("deprecated") {
        notes.push("the catalog marks this model deprecated".into());
    }
    if row.tools == Some(false) && !opts.mcp_servers.is_empty() {
        notes.push("the catalog reports no tool support for --mcp".into());
    }
    if row.images == Some(false) && opts.vision {
        notes.push("the catalog reports no image input for --vision".into());
    }
    if let Some(effort) = opts.effort.as_ref()
        && (row.efforts.as_ref().is_some_and(|e| !e.contains(effort))
            || (row.reasoning == Some(false) && !matches!(effort.as_str(), "zero" | "none")))
    {
        notes.push("the requested effort is not advertised for this model".into());
    }
    if let (Some(limit), Some(tokens)) = (row.output, budget)
        && tokens > limit
    {
        notes.push(format!(
            "the output budget exceeds the current catalog limit of {limit} tokens"
        ));
    }
    notes
}
