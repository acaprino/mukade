//! Plugin management is independent of session stores. Only this allowlist crosses
//! the CLI/desktop boundary. No project editor, adapter generator or job runner.

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use vago_core::finder::{FinderContext, find_installations};

const HELP: &str = "\
mukade plugins [list | ACTION] [--input payload.json]

list (the default) returns the saved list and last observed installations.
discover lists plugin configuration folders. scan refreshes installed plugins.
check resolves sources and proposes changes. apply requires the reviewed plan_id.
sync_now checks the whole list and applies safe changes on selected harnesses.
Use --input for a JSON object, or --input - to read it from stdin.

Actions:
  discover, registry, snapshot, status, scan, save_target, remove_target,
  save_plugin, remove_plugin, select_plugin_target, settings,
  inspect_plugin_source, resolve, check, plan, apply, recover_sync, sync_now";

pub(crate) fn run(args: &[String]) -> Result<()> {
    use crate::output::outln;
    let (action, payload) = match args {
        [] => ("list", json!({})),
        [help] if matches!(help.as_str(), "--help" | "-h") => {
            outln!("{HELP}")?;
            return Ok(());
        }
        [action] => (action.as_str(), json!({})),
        [action, flag, path] if flag == "--input" => {
            let payload = if path == "-" {
                serde_json::from_reader(std::io::stdin().lock())?
            } else {
                serde_json::from_reader(
                    std::fs::File::open(path).with_context(|| format!("Reading {path}"))?,
                )?
            };
            (action.as_str(), payload)
        }
        _ => bail!("{HELP}"),
    };
    outln!("{}", request(action, payload)?)?;
    Ok(())
}

pub(crate) fn request(action: &str, payload: Value) -> Result<Value> {
    ensure!(payload.is_object(), "Expected a plugin request object");
    let action = match action {
        "discover" => return Ok(discover()),
        "list" => "snapshot",
        "registry"
        | "snapshot"
        | "status"
        | "scan"
        | "save_target"
        | "remove_target"
        | "save_plugin"
        | "remove_plugin"
        | "select_plugin_target"
        | "inspect_plugin_source"
        | "resolve"
        | "check"
        | "plan"
        | "apply"
        | "recover_sync"
        | "settings"
        | "sync_now" => action,
        _ => bail!("Unsupported plugin action or policy: {action}"),
    };
    let data = crate::portable::data_dir()
        .context("Plugin sync needs an absolute MUKADE_DATA_DIR or a portable data folder")?
        .join("plugins");
    let _guard = if matches!(
        action,
        "scan" | "check" | "plan" | "apply" | "sync_now" | "recover_sync"
    ) {
        Some(vago_core::maintenance_lock(false).map_err(anyhow::Error::msg)?)
    } else {
        None
    };
    mukade_plugin_registry::request(&data, action, payload)
}

fn registry_id(harness: &str) -> &str {
    match harness {
        "claude_code" => "claude-code",
        "deepseek_harness" => "deepseek",
        other => other,
    }
}

/// Use Vago's configuration folder, never infer permission from a session store.
/// Prefer the active executable when several installations share one profile.
fn discover() -> Value {
    let mut copies = find_installations(&FinderContext::from_host(), None).installations;
    copies.sort_by_key(|copy| !copy.active);
    let mut seen = std::collections::HashSet::new();
    let mut rows = Vec::new();
    for copy in copies {
        let harness = registry_id(&copy.harness);
        let Some(executable) = copy.executable else {
            continue;
        };
        let root = copy.config.and_then(|config| config.path);
        if copy.bundled
            || copy.interrupted_operation.is_some()
            || !mukade_plugin_registry::HARNESSES.contains(&harness)
            || matches!(copy.status.as_str(), "missing" | "broken" | "not_found")
            || !seen.insert((harness.to_owned(), root.clone(), executable.path.clone()))
        {
            continue;
        }
        let executable = if harness == "codex" {
            vago_core::exe::stable_codex_launcher(std::path::Path::new(&executable.path))
        } else {
            executable.path.into()
        };
        rows.push(json!({
            "harness":harness, "name":copy.display, "executable":executable,
            "version":copy.version, "config_root":root
        }));
    }
    Value::Array(rows)
}
