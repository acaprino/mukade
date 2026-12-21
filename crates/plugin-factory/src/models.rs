//! The models a coding agent on this computer has, asked of the agent itself: Mukade holds no list. A run that names
//! no model starts with whatever the agent picks, which moves by itself: on 2026-11-29 the same Claude Code line
//! started on Fable, whose limit was reached, and on Opus six minutes later. So the person chooses one
//! (`settings.ai.harness_model`) and every run names it (`model_args`).
//!
//! - Claude Code: `initialize`, the request its SDK opens a stream-json session with, answered from the agent's own
//!   catalog with no call to a model. It is not in `claude --help` (2.1.332): a Claude Code that does not answer it is
//!   an error with what it printed, and the page still takes a name typed by hand. It runs as a simulation does
//!   (`--setting-sources project,local`), so no hook or plugin of the person starts.
//! - Codex: `codex debug models` (0.169.0), of which the ones it shows in its own picker.
use crate::{exec, simulate};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::{path::Path, time::Duration};

/// What an agent may take to list its models.
const LIMIT: Duration = Duration::from_secs(60);
const REQUEST_ID: &str = "models";

/// How both agents are told the model: nothing when none was chosen.
pub fn model_args(model: &str) -> Vec<String> {
    match model {
        "" => vec![],
        name => vec!["--model".into(), name.into()],
    }
}

/// The arguments the agent lists its models with, and what it reads as its input.
pub fn question(harness: &str) -> Result<(Vec<String>, String)> {
    let words = |args: &[&str]| args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
    match harness {
        "claude-code" => Ok((
            words(&[
                "-p",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--verbose",
                "--setting-sources",
                "project,local",
                "--strict-mcp-config",
                "--tools",
                "",
                "--no-session-persistence",
            ]),
            format!(
                "{}\n",
                json!({"type":"control_request","request_id":REQUEST_ID,"request":{"subtype":"initialize"}})
            ),
        )),
        "codex" => Ok((words(&["debug", "models"]), String::new())),
        _ => bail!("Mukade can ask only Claude Code and Codex for their models"),
    }
}

/// The models the agent's output lists, in its own order: `{value, name, description}`, `value` being what it takes
/// as `--model`. Output that lists none is an error with the end of it.
pub fn listed(harness: &str, output: &str) -> Result<Vec<Value>> {
    let (entries, value, name) = match harness {
        "claude-code" => (claude_models(output), "value", "displayName"),
        _ => (codex_models(output), "slug", "display_name"),
    };
    let models: Vec<Value> = entries
        .iter()
        .filter_map(|entry| {
            let id = entry[value].as_str().filter(|id| !id.is_empty())?;
            Some(json!({"value":id,"name":entry[name].as_str().unwrap_or(id),"description":entry["description"].as_str().unwrap_or("")}))
        })
        .collect();
    if models.is_empty() {
        match exec::tail(output) {
            said if said.is_empty() => bail!("It printed no list of models"),
            said => bail!("It printed no list of models. It printed: {said}"),
        }
    }
    Ok(models)
}

/// The `models` of the answer to `initialize`, among whatever else the stream holds.
fn claude_models(output: &str) -> Vec<Value> {
    output
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line.trim()).ok())
        .find(|event| {
            event["type"] == "control_response" && event["response"]["request_id"] == REQUEST_ID
        })
        .and_then(|event| event["response"]["response"]["models"].as_array().cloned())
        .unwrap_or_default()
}

/// The models Codex shows in its picker (`visibility` "list"): the others are its own.
fn codex_models(output: &str) -> Vec<Value> {
    let all = serde_json::from_str::<Value>(output.trim())
        .ok()
        .and_then(|catalog| catalog["models"].as_array().cloned())
        .unwrap_or_default();
    all.into_iter()
        .filter(|model| model["visibility"] == "list")
        .collect()
}

/// `models {harness}`: the models the agent lists. A failure is the agent's own words.
pub fn models(data: &Path, payload: &Value) -> Result<Value> {
    let harness = payload["harness"]
        .as_str()
        .context("Name the coding agent")?;
    let (args, input) = question(harness)?;
    let registry = mukade_plugin_registry::service::read_registry(data)?;
    // An empty folder: nothing in it configures the agent.
    let work = tempfile::tempdir()?;
    let command = simulate::harness_command(
        &simulate::resolved(data, harness)?,
        args,
        work.path(),
        &registry["settings"]["ai"],
    );
    let done = exec::capture_with_input(command, &input, "The list of models", &|| false, LIMIT)?;
    let models = listed(harness, &done.stdout).map_err(|error| exec::with_output(error, &done))?;
    Ok(json!({"harness":harness,"models":models}))
}
