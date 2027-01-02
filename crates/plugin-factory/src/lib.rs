mod archive_reads;
pub mod cli;
pub mod command;
pub mod exec;
pub mod factory;
pub mod jobs;
pub mod mcp_server;
pub mod models;
pub mod project_jobs;
pub mod projects;
pub mod simulate;
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::path::Path;

/// Opens a folder in the system's file manager. The one launch, for the custom-instructions folder and
/// for the folder of a project file.
pub fn open_in_file_manager(path: &Path) -> Result<()> {
    #[cfg(windows)]
    let mut command = std::process::Command::new("explorer.exe");
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");
    command
        .arg(path)
        .spawn()
        .with_context(|| format!("Cannot open the folder {}", path.display()))?;
    Ok(())
}

pub fn request(data: &Path, action: &str, payload: Value) -> Result<Value> {
    if matches!(action, "check" | "sync_now") {
        projects::refresh_native(data, action, &payload)?;
        archive_reads::warm(data, &payload);
    }
    match action {
        "projects" => projects::projects(data),
        "project" => projects::project(data, &payload),
        "open_project" => projects::open(data, &payload),
        "sync_project" => projects::sync_project(data, &payload),
        "install_project" => projects::install(data, &payload),
        "extract_project" => projects::extract(data, &payload),
        "extract_plugin" => projects::extract_plugin(data, &payload),
        "remove_project" => projects::remove(data, &payload),
        "open_folder" => projects::open_folder(data, &payload),
        "create_project" => project_jobs::create(data, &payload),
        "project_job" => project_jobs::change(data, &payload),
        "rebuild_project" => project_jobs::rebuild(data, &payload),
        "edit_project" => project_jobs::edit(data, &payload),
        "release_project" => project_jobs::release(data, &payload),
        "delete_project" => project_jobs::delete(data, &payload),
        "project_updates" => project_jobs::updates(data, &payload),
        "env_present" => projects::env_present(&payload),
        "simulate" => simulate::simulate(data, &payload),
        "cancel_simulation" => simulate::cancel(data, &payload),
        "models" => models::models(data, &payload),
        "mcp_status" => mcp_server::status(data, &payload),
        "install_mcp" => mcp_server::install(data, &payload),
        "remove_mcp" => mcp_server::remove(data, &payload),
        "recover_jobs" => {
            jobs::recover(data)?;
            Ok(json!({"status":"ok"}))
        }
        "adapt" => jobs::start(data, &payload),
        "jobs" => Ok(json!(jobs::list(data)?)),
        "cancel_job" => jobs::cancel(data, payload["id"].as_str().unwrap_or("")),
        "open_custom_instructions" => {
            let info = mukade_plugin_registry::service::request(
                data,
                "custom_instructions",
                json!({"id":payload["id"],"create":true}),
            )?;
            let path = info["path"]
                .as_str()
                .context("Instruction directory missing")?;
            open_in_file_manager(Path::new(path))?;
            Ok(info)
        }
        "snapshot" => {
            let mut snapshot = mukade_plugin_registry::service::request(data, action, payload)?;
            snapshot["jobs"] = json!(jobs::list(data)?);
            snapshot["data_dir"] = json!(data);
            Ok(snapshot)
        }
        _ => mukade_plugin_registry::service::request_with_factory(
            data,
            action,
            payload,
            &|settings, file| {
                archive_reads::build(
                    &factory::Factory::from_settings(settings)?,
                    file,
                    &projects::cache_dir(data),
                )
            },
            Some(&|settings, source, out, version| {
                factory::Factory::from_settings(settings)?.json(
                    &[
                        "project".into(),
                        "native".into(),
                        source.to_string_lossy().into_owned(),
                        "--out".into(),
                        out.to_string_lossy().into_owned(),
                        "--plugin-version".into(),
                        version.into(),
                    ],
                    "Adapting portable skills",
                    &|| false,
                    std::time::Duration::from_secs(600),
                )
            }),
        ),
    }
}

/// One-shot CLI clients must keep the worker alive until it has written its final state.
pub fn wait_job(data: &Path, id: &str) -> Result<Value> {
    let dir = jobs::job_dir(data, id)?;
    loop {
        let state = jobs::read_state(&dir).context("Cannot read the factory job")?;
        if state["status"] != "running" {
            return Ok(state);
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}
