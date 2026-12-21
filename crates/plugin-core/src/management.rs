//! Plugin Management: sources, target profiles and sync. Only reviewed settings may cross this
//! boundary. `mukade-plugins` is limited to these actions.
use anyhow::{Result, ensure};
use mukade_plugin_factory::{command::data_dir, factory::Factory, jobs, projects};
use mukade_plugin_registry::service;
use serde_json::{Value, json};
use vago_core::finder::{FinderContext, find_installations};

pub const ACTIONS: &[&str] = &[
    "list",
    "discover",
    "registry",
    "snapshot",
    "status",
    "watch_status",
    "scan",
    "save_target",
    "orchestration",
    "save_orchestration",
    "dispatch",
    "session_start",
    "post_tool_use",
    "remove_target",
    "save_plugin",
    "remove_plugin",
    "select_plugin_target",
    "settings",
    "inspect_plugin_source",
    "resolve",
    "check",
    "plan",
    "apply",
    "recover_sync",
    "sync_now",
    "import_registry",
    "import_muro",
    "set_removal_policy",
    "custom_instructions",
    "open_custom_instructions",
    "adapt",
    "extract_plugin",
    "mcp_status",
    "install_mcp",
    "remove_mcp",
    "jobs",
    "cancel_job",
];

pub const HELP: &str = "mukade-plugins [list | ACTION] [--input FILE]
List plugins and profiles, check a sync plan or apply a reviewed plan.
Use --input - for JSON on stdin. The default is list.
mukade-plugin-cli runs these actions and the project ones; mukade-synthesis runs the project ones.";

pub fn request(action: &str, payload: Value) -> Result<Value> {
    ensure!(payload.is_object(), "Expected a plugin request object");
    ensure!(
        ACTIONS.contains(&action),
        "Unsupported plugin action or policy: {action}"
    );
    if action == "discover" {
        return Ok(discover());
    }
    let data = data_dir()?;
    if action == "settings"
        && let Some(settings) = payload.get("settings")
    {
        ensure!(
            settings
                .as_object()
                .is_some_and(|s| s.keys().all(|k| k == "ai")),
            "Only AI settings are accepted here"
        );
    }
    let _guard = if matches!(
        action,
        "scan"
            | "orchestration"
            | "save_orchestration"
            | "dispatch"
            | "session_start"
            | "post_tool_use"
            | "check"
            | "plan"
            | "apply"
            | "sync_now"
            | "recover_sync"
            | "mcp_status"
            | "install_mcp"
            | "remove_mcp"
    ) {
        Some(vago_core::maintenance_lock(false).map_err(anyhow::Error::msg)?)
    } else {
        None
    };
    match action {
        "list" | "snapshot" => {
            let mut snapshot = service::request(&data, "snapshot", payload)?;
            snapshot["jobs"] = json!(jobs::list(&data)?);
            snapshot["data_dir"] = json!(data);
            Ok(snapshot)
        }
        "jobs" => {
            jobs::recover(&data)?;
            Ok(json!(jobs::list(&data)?))
        }
        "cancel_job" => jobs::cancel(&data, payload["id"].as_str().unwrap_or("")),
        "open_custom_instructions"
        | "adapt"
        | "extract_plugin"
        | "mcp_status"
        | "install_mcp"
        | "remove_mcp" => mukade_plugin_factory::request(&data, action, payload),
        // Only sources backed by a project need the factory to verify their builds.
        _ => service::request_with_projects(&data, action, payload, &|settings, file| {
            Factory::from_settings(settings)?.verified_build(file, &projects::cache_dir(&data))
        }),
    }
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
