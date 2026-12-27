//! Plugin Synthesis: project authoring and the bundled package factory. Registry edits belong to
//! Plugin Management. `mukade-synthesis` is limited to these actions.
use anyhow::{Context, Result, ensure};
use mukade_plugin_factory::{command::data_dir, jobs, projects};
use serde_json::Value;

pub const ACTIONS: &[&str] = &[
    "projects",
    "project",
    "open_project",
    "sync_project",
    "remove_project",
    "install_project",
    "open_folder",
    "extract_project",
    "create_project",
    "project_job",
    "rebuild_project",
    "edit_project",
    "release_project",
    "delete_project",
    "project_updates",
    "simulate",
    "cancel_simulation",
    "models",
    "env_present",
    "jobs",
    "cancel_job",
];

pub const HELP: &str = "mukade-synthesis [projects | ACTION] [--input FILE]
mukade-synthesis factory COMMAND [OPTIONS]
Use --input - for JSON on stdin. The default is projects.
Run mukade-synthesis factory --help for the package commands.
mukade-plugin-cli runs these actions and the profile and sync ones.";

pub fn request(action: &str, payload: Value) -> Result<Value> {
    ensure!(payload.is_object(), "Expected a plugin request object");
    ensure!(
        ACTIONS.contains(&action),
        "Unsupported plugin action or policy: {action}"
    );
    let data = data_dir()?;
    if action == "projects" {
        static CLEANUP: std::sync::Once = std::sync::Once::new();
        CLEANUP.call_once(|| projects::sweep(&data));
    }
    if action == "jobs" {
        jobs::recover(&data)?;
    }
    mukade_plugin_factory::request(&data, action, payload)
}

/// Run the package CLI in the caller's directory and preserve its exit status and stdio. `program`
/// names the command line the factory's help shows (`factory/mukade/cli.py`): `plugin-cli`, `1` for
/// `mukade factory` or `synthesis` for `mukade-synthesis factory`.
pub fn factory(program: &str, rest: &[String]) -> Result<i32> {
    let factory = mukade_plugin_factory::factory::Factory::from_settings(&serde_json::Value::Null)?;
    let (python, args) = factory.invocation(rest);
    // Keep the caller's working directory, stdio (including MCP) and exit status.
    let status = std::process::Command::new(python)
        .env("MUKADE_FACTORY_CLI", program)
        .args(args)
        .status()
        .context("Starting the plugin factory")?;
    Ok(status.code().unwrap_or(1))
}
