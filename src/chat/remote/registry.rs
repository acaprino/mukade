//! Only catalog commands and explicit profile imports may refresh the local registry.
//! Model calls can read an existing variant without creating files or doing network I/O.
use super::{Protocol, profile, provider};
use crate::ask::{AskError, ErrorKind};
use crate::chat::security;
use chrono::{DateTime, Utc};
use mukade_model_registry::{Outcome, Registry, Snapshot, Status};
pub use mukade_model_registry::{Reference, Variant};
use reqwest::{StatusCode, header};
use std::path::Path;
use std::time::Duration;

const SOURCE: &str = "https://models.dev/api.json";
const MAX_BODY: usize = 64 * 1024 * 1024;
const DB: &str = "registry.db";
const MISSING: &str = "no local model snapshot available. Run `mukade models sync` first";

fn failed(reason: impl std::fmt::Display) -> AskError {
    AskError::new(ErrorKind::Failed, format!("model registry: {reason}"))
}

fn source() -> Result<String, AskError> {
    let url = match std::env::var("MUKADE_MODELS_URL") {
        Ok(v) => v,
        Err(std::env::VarError::NotPresent) => SOURCE.to_owned(),
        Err(_) => return Err(AskError::invalid("invalid MUKADE_MODELS_URL")),
    };
    let parsed = profile::parse_http_url(&url, true, "registry URL").map_err(|_| {
        AskError::invalid("MUKADE_MODELS_URL requires HTTPS or loopback HTTP without credentials")
    })?;
    if parsed.query().is_some() {
        return Err(AskError::invalid(
            "MUKADE_MODELS_URL must not include a query string",
        ));
    }
    Ok(parsed.to_string())
}

pub fn refresh_hours() -> Result<Option<u32>, AskError> {
    match std::env::var("MUKADE_MODELS_SYNC") {
        Err(std::env::VarError::NotPresent) => Ok(Some(24)),
        Ok(s) if s == "off" => Ok(None),
        other => other
            .ok()
            .and_then(|v| v.parse().ok())
            .map(Some)
            .ok_or_else(|| {
                AskError::invalid("MUKADE_MODELS_SYNC takes off or a whole number of hours")
            }),
    }
}

pub(crate) fn read(data: &Path) -> Result<Option<Registry>, AskError> {
    let dir = data.join("models");
    let path = dir.join(DB);
    if !path.try_exists().map_err(failed)? {
        return Ok(None);
    }
    security::verify_directory(data).map_err(failed)?;
    security::verify_directory(&dir).map_err(failed)?;
    security::verify_file(&path).map_err(failed)?;
    Registry::open_read_only(&path).map(Some).map_err(failed)
}

pub fn status(data: &Path) -> Result<Status, AskError> {
    match read(data)? {
        None => Ok(Status::default()),
        Some(db) => db.status().map_err(failed),
    }
}

/// Best-effort, read-only metadata for an explicitly linked profile.
pub fn local_variant(data: &Path, id: &Reference) -> Option<Variant> {
    read(data).ok()??.variant(id).ok()?
}

pub fn reference(spec: &str) -> Result<Reference, AskError> {
    Reference::parse(spec)
        .ok_or_else(|| AskError::invalid("use a model reference of the form provider/model"))
}

fn fresh(snapshot: &Snapshot, url: &str, hours: u32) -> bool {
    snapshot.source_url == url
        && DateTime::parse_from_rfc3339(&snapshot.checked_at).is_ok_and(|at| {
            let age = Utc::now().signed_duration_since(at);
            age.num_seconds() >= 0 && age.num_seconds() < i64::from(hours) * 3600
        })
}

pub struct Catalog {
    pub db: Registry,
    pub warning: Option<String>,
}

/// Read first. A failed refresh never prevents offline work on a valid snapshot.
pub fn catalog(data: &Path, offline: bool) -> Result<Catalog, AskError> {
    let old = status(data)?.current;
    let refresh = || -> Result<(), AskError> {
        if offline {
            return Ok(());
        }
        if let Some(hours) = refresh_hours()? {
            let url = source()?;
            if !old.as_ref().is_some_and(|s| fresh(s, &url, hours)) {
                update(data, Some(hours), false)?;
            }
        }
        Ok(())
    };
    let warning = match refresh() {
        Ok(()) => None,
        Err(e) if old.is_some() => Some(format!("{}; using the last valid snapshot", e.message)),
        Err(e) => return Err(AskError::invalid(format!("{}. {MISSING}", e.message))),
    };
    let db = read(data)?.ok_or_else(|| AskError::invalid(MISSING))?;
    if db.status().map_err(failed)?.current.is_none() {
        return Err(AskError::invalid(MISSING));
    }
    Ok(Catalog { db, warning })
}

impl Catalog {
    pub fn lookup(&self, reference: &Reference) -> Result<Variant, AskError> {
        self.db.variant(reference).map_err(failed)?.ok_or_else(|| {
            AskError::invalid("model not found in the local snapshot. Try `mukade models search`")
        })
    }
}

pub fn sync(data: &Path, previous: bool) -> Result<&'static str, AskError> {
    update(data, None, previous)
}

fn update(data: &Path, automatic: Option<u32>, previous: bool) -> Result<&'static str, AskError> {
    let url = if previous { None } else { Some(source()?) };
    let dir = data.join("models");
    security::create_private_directory(data).map_err(failed)?;
    security::create_private_directory(&dir).map_err(failed)?;
    let _hold = security::hold_directory(&dir).map_err(failed)?;
    let lock = security::open_lock(&dir.join("sync.lock"), true).map_err(failed)?;
    lock.try_lock()
        .map_err(|_| failed("another sync is in progress"))?;
    let path = dir.join(DB);
    if path.try_exists().map_err(failed)? {
        security::verify_file(&path).map_err(failed)?;
    } else {
        security::create_private_file(&path).map_err(failed)?;
    }
    let mut db = Registry::open(&path).map_err(failed)?;
    let Some(url) = url else {
        if db.status().map_err(failed)?.previous.is_none() {
            return Err(AskError::invalid("no previous model snapshot to restore"));
        }
        db.swap_previous(&Utc::now().to_rfc3339()).map_err(failed)?;
        return Ok("restored");
    };
    let current = db
        .status()
        .map_err(failed)?
        .current
        .filter(|s| s.source_url == url);
    if let Some(hours) = automatic
        && current.as_ref().is_some_and(|s| fresh(s, &url, hours))
    {
        return Ok("unchanged");
    }
    let timeout = Duration::from_secs(if automatic.is_some() { 10 } else { 60 });
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(failed)?;
    let fetched = runtime.block_on(fetch(
        &url,
        current.as_ref().and_then(|s| s.etag.as_deref()),
        timeout,
    ))?;
    let now = Utc::now().to_rfc3339();
    let Some((bytes, etag)) = fetched else {
        let snapshot = current.ok_or_else(|| failed("unexpected HTTP 304"))?;
        db.touch(snapshot.id, &now).map_err(failed)?;
        return Ok("unchanged");
    };
    let hash = crate::sha256::sha256_hex(&bytes);
    match db
        .apply(&bytes, &hash, etag.as_deref(), &url, &now)
        .map_err(failed)?
    {
        Outcome::Applied => Ok("applied"),
        Outcome::Unchanged => Ok("unchanged"),
        Outcome::Rejected(why) => Err(failed(format!("download rejected: {why}"))),
    }
}

async fn fetch(
    url: &str,
    etag: Option<&str>,
    timeout: Duration,
) -> Result<Option<(Vec<u8>, Option<String>)>, AskError> {
    let client = provider::build_http_client(url, timeout).map_err(failed)?;
    let mut request = client.get(url).header(header::ACCEPT, "application/json");
    if let Some(tag) = etag {
        request = request.header(header::IF_NONE_MATCH, tag);
    }
    let response = request.send().await.map_err(|e| {
        failed(if e.is_timeout() {
            "download timed out"
        } else {
            "could not download catalog"
        })
    })?;
    match response.status() {
        StatusCode::NOT_MODIFIED if etag.is_some() => return Ok(None),
        StatusCode::OK => (),
        code => return Err(failed(format!("catalog returned HTTP {}", code.as_u16()))),
    }
    let tag = response
        .headers()
        .get(header::ETAG)
        .and_then(|h| h.to_str().ok())
        .filter(|s| s.len() <= 1024)
        .map(str::to_owned);
    let bytes = provider::read_bounded_body(response, MAX_BODY)
        .await
        .map_err(failed)?;
    Ok(Some((bytes, tag)))
}

/// Package names describe wire formats. Never guess a deployment from the model name.
pub fn protocol(row: &Variant) -> Option<Protocol> {
    match (row.npm.as_deref(), row.shape.as_deref()) {
        (_, Some("completions")) => Some(Protocol::OpenaiChat),
        (Some("@ai-sdk/openai" | "@ai-sdk/openai-compatible"), Some("responses")) => {
            Some(Protocol::OpenaiResponses)
        }
        (_, Some("responses")) => None,
        (Some("@ai-sdk/openai-compatible" | "@openrouter/ai-sdk-provider"), _) => {
            Some(Protocol::OpenaiChat)
        }
        (Some("@ai-sdk/anthropic"), _) => Some(Protocol::Anthropic),
        (Some("@ai-sdk/google"), _) => Some(Protocol::Gemini),
        _ => None,
    }
}

/// Only addresses shipped here can be selected without explicit URL consent.
pub fn known_url(provider: &str) -> Option<&'static str> {
    match provider {
        "openai" => Some("https://api.openai.com/v1"),
        "anthropic" => Some("https://api.anthropic.com/v1"),
        "google" => Some("https://generativelanguage.googleapis.com/v1beta"),
        _ => None,
    }
}

/// Reject templates and apparent credentials before displaying a suggested destination.
pub fn catalog_url(row: &Variant) -> Option<&str> {
    let api = row.api.as_deref()?;
    if api.contains(['{', '}', '$']) || api.chars().any(char::is_whitespace) {
        return None;
    }
    profile::parse_http_url(api, true, "catalog address").ok()?;
    Some(api)
}
