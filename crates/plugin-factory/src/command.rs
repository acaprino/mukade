//! Shared JSON command transport. The caller owns the public action list and dispatch.
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::io::{self, Write};
use std::path::PathBuf;

pub fn data_dir() -> Result<PathBuf> {
    Ok(vago_core::data::data_dir()
        .context("Plugin sync needs an absolute MUKADE_DATA_DIR or a portable data folder")?
        .join("plugins"))
}

pub fn run(
    args: &[String],
    default: &str,
    help: &str,
    actions: &[&str],
    request: fn(&str, Value) -> Result<Value>,
    mut out: impl Write,
) -> Result<()> {
    let (action, payload) = match args {
        [] => (default, json!({})),
        [opt] if matches!(opt.as_str(), "--help" | "-h" | "help") => {
            writeln!(out, "{help}\n\nActions:")?;
            for row in actions.chunks(5) {
                writeln!(out, "  {}", row.join(", "))?;
            }
            return Ok(());
        }
        [action] => (action.as_str(), json!({})),
        [action, flag, path] if flag == "--input" => {
            let payload = if path == "-" {
                serde_json::from_reader(io::stdin().lock())?
            } else {
                serde_json::from_reader(
                    std::fs::File::open(path).with_context(|| format!("Reading {path}"))?,
                )?
            };
            (action.as_str(), payload)
        }
        _ => bail!("{help}"),
    };
    let mut result = request(action, payload)?;
    if matches!(
        action,
        "adapt" | "create_project" | "project_job" | "rebuild_project"
    ) {
        result = crate::wait_job(
            &data_dir()?,
            result["id"].as_str().context("Job ID missing")?,
        )?;
        writeln!(out, "{result}")?;
        ensure!(result["status"] == "completed", "{}", result["message"]);
        return Ok(());
    }
    writeln!(out, "{result}")?;
    Ok(())
}

/// Standalone commands have the same build identity conventions as Mukade.
pub fn program(name: &str, version: &str, execute: fn(&[String]) -> Result<i32>) -> i32 {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [opt] if opt == "--identity" => {
            let target = if cfg!(all(windows, target_arch = "x86_64", target_env = "msvc")) {
                "x86_64-pc-windows-msvc"
            } else {
                "other"
            };
            let commit = option_env!("MUKADE_SOURCE_COMMIT").or(option_env!("GITHUB_SHA"));
            let id = json!({"name":name, "version":version, "target":target, "commit":commit});
            writeln!(io::stdout(), "{id}")
                .map(|_| 0)
                .map_err(Into::into)
        }
        [opt] if opt == "--version" || opt == "-V" => writeln!(io::stdout(), "{name} {version}")
            .map(|_| 0)
            .map_err(Into::into),
        _ => execute(&args),
    };
    match result {
        Ok(code) => code,
        Err(error)
            if error
                .downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe) =>
        {
            0
        }
        Err(error) => {
            let _ = writeln!(io::stderr(), "{error:#}");
            1
        }
    }
}
