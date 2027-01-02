//! Plan and re-resolve every target before acting. The caller only supplies
//! selectors, never a command, deletion list or environment.
mod guard;
mod node;
mod portable;
mod profiles;
mod relocate;
mod reset;
mod system;

use anyhow::{Context, Result, bail, ensure};
pub(crate) use portable::launcher;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use vago_core::{
    catalog, exe,
    finder::{self, FinderContext, InstallationDescription},
    home, marker,
};

#[derive(Default, Debug, Serialize)]
struct Request {
    action: String,
    target: String,
    version: Option<String>,
    portable: Option<PathBuf>,
    method: Option<String>,
    deep: bool,
}

#[derive(Default)]
struct Options {
    cwd: Option<PathBuf>,
    launch_flags: Vec<String>,
    no_wait: bool,
    dry: bool,
    yes: bool,
    json: bool,
    confirm: Option<String>,
}

fn parse(action: &str, args: &[OsString]) -> Result<(Request, Options)> {
    let mut req = Request {
        action: action.to_owned(),
        ..Default::default()
    };
    let mut opt = Options::default();
    let mut args = args
        .iter()
        .map(|s| s.to_str().context("Expected UTF-8 argument"));
    let mut flags = true;
    while let Some(arg) = args.next() {
        let arg = arg?;
        let mut next = || {
            args.next()
                .context("Missing option value")?
                .map(str::to_owned)
        };
        match arg {
            "--" if flags => flags = false,
            "--cwd" if flags && action == "run" && opt.cwd.is_none() => {
                opt.cwd = Some(next()?.into());
            }
            "--flag" if flags && action == "run" => opt.launch_flags.push(next()?),
            // For a caller that gave Vago a console of its own, which the harness then keeps.
            "--no-wait" if flags && action == "run" => opt.no_wait = true,
            "--deep" if flags && action == "clean" && !req.deep => req.deep = true,
            "--json" if flags => opt.json = true,
            "--dry-run" if flags => opt.dry = true,
            "--yes" if flags => opt.yes = true,
            "--confirm" if flags && opt.confirm.is_none() => opt.confirm = Some(next()?),
            "--method" if flags && action == "install" && req.method.is_none() => {
                req.method = Some(next()?)
            }
            "--portable" if flags && action == "install" && req.portable.is_none() => {
                req.portable = Some(next()?.into())
            }
            "--to-version"
                if flags && matches!(action, "install" | "update") && req.version.is_none() =>
            {
                let v = next()?;
                semver::Version::parse(&v).context("Expected an exact release version")?;
                req.version = Some(v);
            }
            s if flags && s.starts_with('-') => bail!("Unexpected option {s}"),
            s if action != "history" && req.target.is_empty() && !s.trim().is_empty() => {
                req.target = s.to_owned()
            }
            _ => bail!("Unexpected argument {arg}"),
        }
    }
    ensure!(
        action == "history" || !req.target.is_empty(),
        "Choose a target"
    );
    ensure!(
        !(opt.yes && opt.confirm.is_some()),
        "Choose one confirmation method"
    );
    ensure!(
        req.portable.is_none() || req.method.is_none(),
        "Portable copies use their own method"
    );
    Ok((req, opt))
}

#[derive(Debug, Default, Serialize, Clone)]
struct Plan {
    action: String,
    target: String,
    harness: String,
    method: String,
    executable: Option<PathBuf>,
    version: Option<String>,
    requested_version: Option<String>,
    home: PathBuf,
    source: String,
    folder: Option<PathBuf>,
    steps: Vec<String>,
    warnings: Vec<String>,
    remove: Vec<PathBuf>,
    keep: Vec<PathBuf>,
    bytes: u64,
    explicit: bool,
    fingerprint: String,
    #[serde(skip)]
    program: Option<system::Program>,
    // The npm package a change replaces: a program running from it is in use with any profile.
    #[serde(skip)]
    package: Option<PathBuf>,
    #[serde(skip)]
    tools: Vec<PathBuf>,
    #[serde(skip)]
    stops: Vec<Vec<String>>,
}

impl Plan {
    fn exe(&self) -> Result<&Path> {
        self.executable
            .as_deref()
            .context("Select an installed copy")
    }

    fn remove_path(&mut self, p: PathBuf) -> Result<()> {
        if p.try_exists()? || p.is_symlink() {
            let size = if p.is_symlink() {
                0
            } else {
                home::dir_size_bytes(&p)
            };
            self.bytes += size;
            self.steps
                .push(format!("Remove {} ({size} bytes)", p.display()));
            self.remove.push(p);
        }
        Ok(())
    }

    fn id(&self) -> Result<String> {
        Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(self)?)))
    }
}

fn data(ctx: &FinderContext) -> Result<&Path> {
    ctx.vago_data_dir
        .as_deref()
        .context("Cannot locate the Vago data folder")
}

fn make(req: &Request, ctx: &FinderContext) -> Result<Plan> {
    if req.action == "recover" {
        return reset::recovery_plan(ctx, &req.target);
    }
    // Even --version can write temporary files inside the profile (Codex
    // creates tmp/arg0-*). A destructive preview must not change its subject.
    let mut discovery = ctx.clone();
    discovery.probe_versions = matches!(req.action.as_str(), "update" | "repair");
    let mut desc = finder::describe_target(&discovery, &req.target).map_err(anyhow::Error::msg)?;
    if req.portable.is_none() && req.action != "run" {
        profiles::services(ctx, &mut desc)?;
    }
    let r = &desc.installation;
    let create = req.portable.is_some();
    let installed = r.executable.is_some();
    ensure!(
        !r.bundled && r.marker_error.is_none() && r.origin != "mukade_sandbox",
        "Select an independently managed installation"
    );
    ensure!(
        r.kind == "system" || !create,
        "Choose the system harness for a new portable"
    );
    if req.action == "install" {
        ensure!(
            create || !installed,
            "Already installed. Choose update or repair."
        );
    } else if !matches!(req.action.as_str(), "reset" | "clean") {
        ensure!(
            installed
                || (r.kind == "portable" && matches!(req.action.as_str(), "uninstall" | "repair")),
            "No installed program was found"
        );
    }
    let mut p = Plan {
        action: req.action.clone(),
        target: r.target.clone(),
        harness: r.harness.clone(),
        method: r.method.clone(),
        version: r.version.clone(),
        requested_version: req.version.clone(),
        home: PathBuf::from(r.home.path.as_ref().context("No home could be resolved")?),
        source: r.home.source.clone(),
        folder: r.folder.as_ref().map(PathBuf::from),
        executable: r.executable.as_ref().map(|e| PathBuf::from(&e.path)),
        ..Default::default()
    };
    ensure!(
        !reset::pending(ctx, &p.harness)?.try_exists()?,
        "An interrupted reset needs recovery first"
    );
    if create {
        portable::creation(&mut p, req, ctx)?;
    } else {
        ensure!(p.home.is_absolute(), "The home must be absolute");
        ensure!(
            r.home.unreadable_sources.is_empty() && r.home.conflicts.is_empty(),
            "Home sources disagree or are unreadable. Resolve the home warnings first."
        );
        if p.folder.is_some() {
            portable::validate(&p, ctx)?;
        }
    }
    if req.action == "run" {
        return Ok(p);
    }
    if !create && req.action != "install" {
        if p.method == "npm" && matches!(p.action.as_str(), "update" | "repair" | "uninstall") {
            p.package = exe::package_info(p.exe()?).map(|i| marker::canonicalize_clean(&i.dir));
        }
        guard::idle(&mut p, &desc)?;
    }
    let destructive = matches!(p.action.as_str(), "reset" | "clean")
        || (p.folder.is_some() && p.action == "uninstall");
    if destructive {
        guard::home(&p, ctx, &desc)?;
        p.explicit = true;
        for t in desc.inspection.co_tenants.iter().filter(|t| t.present) {
            p.warnings.push(format!(
                "{} · {} ({} bytes)",
                t.name,
                t.impact,
                t.size_bytes.unwrap_or_default()
            ));
        }
        for other in &desc.sharing_home_with {
            p.warnings.push(format!("Shared with {other}"));
        }
        if p.harness == "opencode" && p.action != "uninstall" {
            profiles::opencode(ctx, &mut p)?;
        } else if p.action == "reset"
            && let Some(config) = &r.config
            && let Some(path) = &config.path
            && !Path::new(path).starts_with(&p.home)
        {
            p.warnings
                .push(format!("Separate configuration stays in {path}"));
        }
        if p.action != "clean" {
            p.warnings.push("This permanently deletes sessions, settings, plugins and saved logins in the selected folder. External credentials may remain. Automatic sync can reinstall selected plugins.".into());
        }
    }
    match p.action.as_str() {
        "reset" => reset::plan(&mut p, &desc)?,
        "clean" => profiles::clean(ctx, &mut p, &desc, req.deep)?,
        _ if p.folder.is_some() => portable::plan(&mut p)?,
        _ => system::plan(&mut p, req, ctx)?,
    }
    if p.action == "uninstall" {
        p.explicit = true;
    }
    if p.action != "uninstall" && p.action != "clean" && (p.action != "reset" || installed) {
        p.steps
            .push("Check the installed program with --version".into());
    }
    if destructive && !p.remove.is_empty() {
        guard::check_processes(
            &p,
            &desc
                .inspection
                .services
                .iter()
                .filter_map(|s| s.pid)
                .collect::<Vec<_>>(),
        )?;
    }
    guard::protect(ctx, &p)?;
    guard::fingerprint(&mut p)?;
    Ok(p)
}

fn now() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

struct Journal<'a> {
    file: File,
    plan: &'a Plan,
}

impl Journal<'_> {
    fn note(&mut self, state: &str, detail: &str) -> Result<()> {
        let p = self.plan;
        let mut entry = json!({"at":now() as u64,"action":p.action,"target":p.target,"harness":p.harness,"home":p.home,"state":state,"detail":detail});
        if state == "started" {
            entry["plan"] = serde_json::to_value(p)?;
        }
        writeln!(self.file, "{entry}")?;
        self.file.sync_all()?;
        Ok(())
    }
}

fn history(ctx: &FinderContext) -> Result<Value> {
    let path = data(ctx)?.join("journal.jsonl");
    let mut rows = std::collections::VecDeque::new();
    if path.try_exists()? {
        for line in std::io::BufReader::new(File::open(path)?).lines() {
            if let Ok(mut entry) = serde_json::from_str::<Value>(&line?) {
                if let Some(obj) = entry.as_object_mut() {
                    obj.remove("plan");
                }
                rows.push_front(entry);
                rows.truncate(100);
            }
        }
    }
    Ok(json!({"schema":"vago.history/1","entries":rows}))
}

fn execute(ctx: &FinderContext, p: &Plan, journal: &mut Journal) -> Result<()> {
    for args in &p.stops {
        journal.note("step", &format!("Stop service with {}", args.join(" ")))?;
        let status = Command::new(p.exe()?)
            .args(args)
            .envs(home::probe_env_for_home(&p.harness, Some(&p.home)))
            .stdout(std::process::Stdio::null())
            .status()?;
        ensure!(status.success(), "The service could not be stopped");
    }
    if !p.stops.is_empty() {
        let mut fresh = FinderContext::from_host();
        fresh.probe_versions = false;
        let mut d = finder::describe_target(&fresh, &p.target).map_err(anyhow::Error::msg)?;
        profiles::services(&fresh, &mut d)?;
        ensure!(
            d.installation.home.path.as_deref().map(Path::new) == Some(&p.home),
            "Home changed during service shutdown"
        );
        ensure!(
            !d.inspection.services.iter().any(|s| s.running),
            "Service is still running"
        );
        guard::check_processes(p, &[])?;
        let mut after = p.clone();
        guard::protect(&fresh, &after)?;
        guard::fingerprint(&mut after)
            .context("Files changed while stopping the service. Review the plan again.")?;
        ensure!(
            after.fingerprint == p.fingerprint,
            "Files changed while stopping the service. Review the plan again."
        );
    }
    match p.action.as_str() {
        "recover" => reset::recover(ctx, p, journal),
        "reset" => reset::apply(ctx, p, journal),
        "clean" => {
            for path in &p.remove {
                journal.note("step", &format!("Remove {}", path.display()))?;
                if path.starts_with(&p.home)
                    || p.folder.as_ref().is_some_and(|r| path.starts_with(r))
                {
                    guard::contained(p.folder.as_deref().unwrap_or(&p.home), path)?;
                } else {
                    profiles::check_extra(ctx, None, &p.harness, path)?;
                }
                guard::remove(path)?;
            }
            Ok(())
        }
        _ if p.folder.is_some() => portable::apply(ctx, p, journal),
        _ => system::apply(ctx, p, journal),
    }
}

fn apply(req: &Request, id: &str) -> Result<()> {
    let _exclusive = vago_core::maintenance_lock(true).map_err(anyhow::Error::msg)?;
    let ctx = FinderContext::from_host();
    let p = make(req, &ctx)?;
    ensure!(
        p.id()? == id,
        "The installation or plan changed. Review it again."
    );
    let dir = data(&ctx)?;
    let pending = reset::pending(&ctx, &p.harness)?;
    ensure!(
        p.action == "recover" || !pending.try_exists()?,
        "An interrupted reset needs recovery first"
    );
    let mut journal = Journal {
        file: File::options()
            .create(true)
            .append(true)
            .open(dir.join("journal.jsonl"))?,
        plan: &p,
    };
    journal.note("started", "Plan confirmed")?;
    let result = execute(&ctx, &p, &mut journal);
    match &result {
        Ok(()) => journal.note("completed", "Finished")?,
        Err(e) => journal.note("failed", &format!("{e:#}"))?,
    }
    result
}

pub(crate) fn command(action: &str, args: &[OsString], mut out: impl Write) -> Result<()> {
    let (req, opt) = parse(action, args)?;
    if action == "history" {
        writeln!(out, "{}", history(&FinderContext::for_scan())?)?;
        return Ok(());
    }
    let ctx = FinderContext::from_host();
    let mut plan = make(&req, &ctx)?;
    if action == "run" {
        let args = vago_core::launch::arguments(&plan.harness, &opt.launch_flags)
            .map_err(anyhow::Error::msg)?;
        let mut command = Command::new(plan.exe()?);
        if let Some(cwd) = &opt.cwd {
            ensure!(
                cwd.is_absolute() && cwd.is_dir(),
                "Choose an existing folder using its full path: {}",
                cwd.display()
            );
            command.current_dir(cwd);
            plan.steps
                .push(format!("Working folder: {}", cwd.display()));
        }
        if !opt.dry {
            command
                .args(args)
                .envs(home::probe_env_for_home(&plan.harness, Some(&plan.home)));
            if opt.no_wait {
                command.spawn()?;
                return Ok(());
            }
            let status = command.status()?;
            ensure!(status.success(), "The harness exited with {status}");
            return Ok(());
        }
        let mut step = format!("Run {}", plan.exe()?.display());
        for arg in args {
            step.push(' ');
            step.push_str(&arg);
        }
        plan.steps.push(step);
    }
    let id = plan.id()?;
    if !opt.json {
        writeln!(
            out,
            "{} {} ({})\nHome {} ({})",
            plan.action,
            plan.harness,
            plan.method,
            plan.home.display(),
            plan.source
        )?;
        for step in &plan.steps {
            writeln!(out, "  {step}")?;
        }
        for warning in &plan.warnings {
            writeln!(out, "  Warning: {warning}")?;
        }
        writeln!(out, "{} bytes selected · plan {id}", plan.bytes)?;
    }
    if !opt.dry {
        if let Some(expected) = opt.confirm {
            ensure!(expected == id, "This plan changed. Review a new preview.");
        } else if !opt.yes || plan.explicit {
            ensure!(
                !opt.json && !opt.yes,
                "Preview with --dry-run and supply the reviewed --confirm <plan-id>"
            );
            let expected = if plan.explicit {
                plan.folder
                    .as_ref()
                    .filter(|_| action == "uninstall")
                    .unwrap_or(&plan.home)
                    .display()
                    .to_string()
            } else {
                "yes".into()
            };
            write!(out, "Type {expected} to continue: ")?;
            out.flush()?;
            let mut answer = String::new();
            std::io::stdin().read_line(&mut answer)?;
            ensure!(answer.trim_end() == expected, "Cancelled");
        }
        apply(&req, &id)?;
    }
    if opt.json {
        writeln!(
            out,
            "{}",
            json!({"schema":"vago.operation/1","plan":plan,"id":id,"applied":!opt.dry})
        )?;
    } else if !opt.dry {
        writeln!(out, "Completed")?;
    }
    Ok(())
}
