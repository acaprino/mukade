//! The registry has its own output contract. Harness and live endpoint lists keep theirs.
use super::{AskError, ErrorKind, error_json};
use crate::ask::{RemoteAskOpts, map_chat_error};
use crate::chat::{
    lifecycle::Paths,
    remote::{
        Endpoints, plan, profile,
        registry::{self, Variant},
    },
};
use crate::models::ModelSource;
use serde_json::{Value, json};
use std::io::Write;
use std::path::Path;

enum Command<'a> {
    Sync(bool),
    Status,
    Search(&'a str, Option<&'a str>),
    Inspect(&'a str),
    Profile(&'a str),
}

pub(super) fn run(args: &[String]) -> anyhow::Result<()> {
    let mut out = crate::output::Stdout;
    if args.iter().any(|a| matches!(a.as_str(), "-h" | "--help")) {
        write!(out, "{}", super::MODELS_USAGE)?;
        return Ok(());
    }
    let json = args.iter().any(|a| a == "--json");
    let offline = args.iter().any(|a| a == "--offline");
    let words = args
        .iter()
        .map(String::as_str)
        .filter(|a| !matches!(*a, "--json" | "--offline"))
        .collect::<Vec<_>>();
    let command = match words.as_slice() {
        ["sync"] if !offline => Command::Sync(false),
        ["sync", "--previous"] if !offline => Command::Sync(true),
        ["status"] => Command::Status,
        ["search", text] if !text.starts_with('-') => Command::Search(text, None),
        ["search", text, "--provider", p] | ["search", "--provider", p, text]
            if !text.starts_with('-') && mukade_model_registry::valid_id(p) =>
        {
            Command::Search(text, Some(p))
        }
        ["inspect", "--endpoint", name] if profile::valid_name(name) => Command::Profile(name),
        ["inspect", id] if !id.starts_with('-') => Command::Inspect(id),
        _ => anyhow::bail!("invalid model registry arguments. See mukade models --help"),
    };
    let mut result = Paths::from_env()
        .map_err(map_chat_error)
        .and_then(|paths| execute(&paths.data_dir, command, offline));
    if json {
        let mut report = match &mut result {
            Ok(value) => value.take(),
            Err(error) => json!({"error":error_json(error)}),
        };
        report["schema"] = json!("mukade.models.registry/1");
        report["source"] = json!(ModelSource::ModelsDev);
        report["ok"] = json!(result.is_ok());
        report["command"] = json!(words[0]);
        writeln!(out, "{report}")?;
    } else if let Ok(value) = &result {
        if let Some(note) = value["warning"].as_str() {
            eprintln!("mukade: {note}");
        }
        if let Some(models) = value["models"].as_array() {
            for model in models {
                writeln!(out, "{}", model["spec"].as_str().unwrap_or_default())?;
            }
            eprintln!(
                "mukade: {} matches in the local models.dev registry",
                models.len()
            );
        } else if value.get("variant").is_some() {
            print_variant(&mut out, value)?;
        } else {
            if let Some(outcome) = value["outcome"].as_str() {
                writeln!(out, "{outcome}")?;
            }
            for label in ["current", "previous", "rejected"] {
                let s = &value[label];
                if let Some(reason) = s["reason"].as_str() {
                    writeln!(out, "last rejection  {reason}")?;
                } else if !s.is_null() {
                    writeln!(
                        out,
                        "{label}  {} providers, {} chat models ({} skipped), checked {}  {}",
                        s["providers"],
                        s["variants"],
                        s["skipped"],
                        s["checked_at"].as_str().unwrap_or_default(),
                        s["source_url"].as_str().unwrap_or_default()
                    )?;
                }
            }
            if value["current"].is_null() {
                writeln!(out, "No snapshot. Run mukade models sync.")?;
            }
            if let Some(changes) = value["differences"].as_array() {
                for change in changes {
                    writeln!(out, "{change}")?;
                }
            }
            if value.get("refresh_hours").is_some() {
                match value["refresh_hours"].as_u64() {
                    Some(n) => writeln!(out, "Automatic refresh after {n} hours")?,
                    None => writeln!(out, "Automatic refresh off")?,
                }
            }
        }
    }
    result?;
    Ok(())
}

fn print_variant(out: &mut impl Write, value: &Value) -> std::io::Result<()> {
    let row = &value["variant"];
    writeln!(out, "{}", row["spec"].as_str().unwrap_or_default())?;
    for (label, key) in [
        ("Name", "name"),
        ("Family", "family"),
        ("Canonical ID", "canonical"),
        ("Status", "status"),
        ("Suggested protocol", "protocol"),
        ("Catalog URL", "api"),
        ("Context limit", "context"),
        ("Output limit", "output"),
        ("Tools", "tools"),
        ("Structured output", "structured"),
        ("Images", "images"),
        ("Reasoning", "reasoning"),
        ("Efforts", "efforts"),
    ] {
        let field = &row[key];
        if let Some(text) = field.as_str() {
            writeln!(out, "  {label:<20} {text}")?;
        } else if !field.is_null() {
            writeln!(out, "  {label:<20} {field}")?;
        }
    }
    if let Some(name) = value["endpoint"].as_str() {
        let profile = &value["profile"];
        writeln!(out, "Saved endpoint {name}")?;
        for key in [
            "protocol",
            "base_url",
            "model",
            "key_env",
            "context_window",
            "max_output",
            "output_field",
            "schema_mode",
        ] {
            if let Some(text) = profile[key].as_str() {
                writeln!(out, "  {key:<20} {text}")?;
            } else if !profile[key].is_null() {
                writeln!(out, "  {key:<20} {}", profile[key])?;
            }
        }
        let preview = &value["object_schema"];
        if let Some(via) = preview["structured_via"]
            .as_str()
            .or_else(|| preview["error"].as_str())
        {
            writeln!(out, "  Object schema        {via} (no MCP or effort)")?;
        }
    }
    Ok(())
}

fn describe(mut row: Variant) -> Value {
    let protocol = registry::protocol(&row);
    let id = row.reference.spec();
    if registry::catalog_url(&row).is_none() {
        row.api = None;
    }
    let mut result = json!(row);
    result["spec"] = json!(id);
    result["protocol"] = json!(protocol.map(|p| p.as_str()));
    result
}

fn execute(data: &Path, command: Command<'_>, offline: bool) -> Result<Value, AskError> {
    match command {
        Command::Sync(previous) => {
            let outcome = registry::sync(data, previous)?;
            let mut value = json!(registry::status(data)?);
            value["outcome"] = json!(outcome);
            Ok(value)
        }
        Command::Status => {
            let failed = |e: anyhow::Error| AskError::new(ErrorKind::Failed, e.to_string());
            let db = registry::read(data)?;
            let snapshots = db
                .as_ref()
                .map(|r| r.status())
                .transpose()
                .map_err(failed)?
                .unwrap_or_default();
            let mut value = json!(snapshots);
            value["refresh_hours"] = json!(registry::refresh_hours()?);
            let mut changes = Vec::new();
            let profiles = Endpoints::load(data).map_err(map_chat_error)?;
            if profiles.vault == crate::chat::remote::profile::Vault::Sealed {
                eprintln!(
                    "mukade: {} is sealed; set {} to compare its profiles too",
                    crate::chat::remote::vault::FILE,
                    crate::chat::remote::vault::PASSPHRASE_ENV
                );
            }
            for (name, ep) in profiles.endpoints {
                let Some(id) = ep.registry else { continue };
                let variant = match &db {
                    Some(r) => r.variant(&id).map_err(failed)?,
                    None => None,
                };
                match variant {
                    None => changes.push(json!({"endpoint":name,"missing":true})),
                    Some(v)
                        if v.context.is_some_and(|n| n != ep.context_window)
                            || v.output.is_some_and(|n| n < ep.max_output) =>
                    {
                        changes.push(json!({
                            "endpoint": name,
                            "context_window": ep.context_window,
                            "catalog_context": v.context,
                            "max_output": ep.max_output,
                            "catalog_output": v.output
                        }));
                    }
                    _ => (),
                }
            }
            value["differences"] = json!(changes);
            Ok(value)
        }
        Command::Search(text, provider) => {
            let catalog = registry::catalog(data, offline)?;
            let rows = catalog
                .db
                .search(text, provider)
                .map_err(|e| AskError::new(ErrorKind::Failed, e.to_string()))?;
            let mut value = json!({"warning":catalog.warning});
            value["models"] = Value::Array(rows.into_iter().map(describe).collect());
            Ok(value)
        }
        Command::Inspect(spec) => {
            let id = registry::reference(spec)?;
            let catalog = registry::catalog(data, offline)?;
            Ok(json!({"variant":describe(catalog.lookup(&id)?),"warning":catalog.warning}))
        }
        Command::Profile(name) => {
            let profiles = Endpoints::load(data).map_err(map_chat_error)?;
            let ep = profiles.get(name).map_err(map_chat_error)?;
            let id = ep.registry.as_ref().ok_or_else(|| {
                AskError::invalid("this endpoint has no --from registry reference")
            })?;
            let catalog = registry::catalog(data, offline)?;
            let row = catalog.lookup(id)?;
            let example = RemoteAskOpts {
                schema: Some(json!({"type":"object"})),
                ..Default::default()
            };
            let mode = plan::schema_mode(&example, ep.protocol, ep.schema_mode, Some(&row));
            let (via, error) = match mode {
                Ok(chosen) => (chosen, None),
                Err(e) => (None, Some(e.message)),
            };
            Ok(json!({
                "endpoint":name, "profile":ep, "variant":describe(row), "warning":catalog.warning,
                "object_schema":{"structured_via":via, "error":error},
                "origins": {
                    "model":"profile","protocol":"profile","base_url":"profile",
                    "key_env": if ep.key.is_some() { "vault" } else if ep.key_env.is_some() { "profile" } else { "none" },
                    "context_window":"profile","max_output":"profile",
                    "output_field":if ep.output_field.is_some(){"profile"}else{"adapter"},
                    "schema_mode":if ep.schema_mode.is_some(){"profile"}else{"auto"}
                }
            }))
        }
    }
}
