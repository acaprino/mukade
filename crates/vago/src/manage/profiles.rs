//! Paths beyond the main home must be resolved from the same confirmed
//! environment. Only the OpenCode child belongs to it, never an XDG root.
use super::*;

fn opencode_dirs(ctx: &FinderContext, folder: Option<&Path>) -> Result<[PathBuf; 3]> {
    if let Some(root) = folder {
        return Ok([
            "home/config/opencode",
            "home/state/opencode",
            "cache/xdg/opencode",
        ]
        .map(|s| root.join(s)));
    }
    let base = ctx.vars.home.as_deref().context("Unknown user profile")?;
    let xdg = |key: &str, fallback: &str| -> Result<PathBuf> {
        let active = ctx.env.process_var(key, &ctx.platform);
        let saved = ctx.env.persistent_var(key, &ctx.platform);
        ensure!(
            active.is_none() || saved.is_none() || active == saved,
            "Sources disagree for {key}"
        );
        let parent = active
            .or(saved)
            .map(PathBuf::from)
            .unwrap_or_else(|| base.join(fallback));
        ensure!(parent.is_absolute(), "Expected an absolute {key}");
        Ok(parent.join("opencode"))
    };
    Ok([
        xdg("XDG_CONFIG_HOME", ".config")?,
        xdg("XDG_STATE_HOME", ".local/state")?,
        xdg("XDG_CACHE_HOME", ".cache")?,
    ])
}

pub fn opencode(ctx: &FinderContext, p: &mut Plan) -> Result<()> {
    let paths = opencode_dirs(ctx, p.folder.as_deref())?;
    for (i, path) in paths.iter().enumerate() {
        if i != 2 && p.action == "clean" {
            continue;
        }
        if path == &p.home || paths[..i].contains(path) {
            continue;
        }
        ensure!(
            !path.starts_with(&p.home)
                && !p.home.starts_with(path)
                && !paths
                    .iter()
                    .any(|other| other != path
                        && (path.starts_with(other) || other.starts_with(path))),
            "Overlapping OpenCode folders"
        );
        guard::safe_root(ctx, path)?;
        if path.try_exists()? || path.is_symlink() {
            guard::plain(path)?;
            ensure!(path.is_dir(), "Unexpected OpenCode folder");
            p.remove_path(path.clone())?;
        }
    }
    Ok(())
}

pub fn check_extra(
    ctx: &FinderContext,
    folder: Option<&Path>,
    harness: &str,
    path: &Path,
) -> Result<()> {
    ensure!(
        harness == "opencode" && opencode_dirs(ctx, folder)?.iter().any(|dir| dir == path),
        "Unrecognized OpenCode path"
    );
    guard::safe_root(ctx, path)?;
    if path.try_exists()? || path.is_symlink() {
        guard::plain(path)?;
        ensure!(path.is_dir(), "Unexpected OpenCode folder");
    }
    Ok(())
}

pub fn clean(
    ctx: &FinderContext,
    p: &mut Plan,
    d: &InstallationDescription,
    deep: bool,
) -> Result<()> {
    if deep {
        ensure!(
            p.harness == "claude_code",
            "Deep cleaning is only available for Claude Code"
        );
        p.warnings.push(
            "Permanently remove saved plans, todos, backups and downloads in this profile.".into(),
        );
    }
    for part in &d.inspection.parts {
        if !part.exists || !part.disposable || !part.verified || (!deep && part.kind == "history") {
            continue;
        }
        let path = PathBuf::from(&part.path);
        guard::contained(&p.home, &path)?;
        if p.harness == "pi"
            && path.ends_with("tmp/extensions")
            && (p.folder.is_some() || ctx.env.process_var("PI_OFFLINE", &ctx.platform).is_some())
        {
            continue;
        }
        if p.harness == "hermes" && path.is_dir() {
            // Keep update receipts and resumable partial downloads.
            let mut files = fs::read_dir(&path)?
                .map(|e| e.map(|e| e.path()))
                .collect::<std::io::Result<Vec<_>>>()?;
            files.sort();
            for child in files {
                if child.ends_with("update_receipts") || child.ends_with("partials") {
                    continue;
                }
                guard::contained(&path, &child)?;
                p.remove_path(child)?;
            }
        } else {
            p.remove_path(path)?;
        }
    }
    if p.harness == "claude_code" {
        for name in ["plugins/.trash", "skills/.trash"] {
            let path = p.home.join(name);
            if path.try_exists()? {
                guard::contained(&p.home, &path)?;
                p.remove_path(path)?;
            }
        }
    }
    if p.folder.is_some() {
        portable::clean(p)?;
    }
    ensure!(
        !p.remove.is_empty(),
        "No verified disposable entries were found"
    );
    Ok(())
}

// The state file follows this copy's XDG_STATE_HOME. Never stop a service
// that belongs to a different copy just because the user has both.
pub fn services(ctx: &FinderContext, d: &mut InstallationDescription) -> Result<()> {
    let r = &d.installation;
    if r.harness != "opencode" {
        return Ok(());
    }
    let folder = r.folder.as_deref().map(Path::new);
    let state = &opencode_dirs(ctx, folder)?[1];
    let path = state.join("service.json");
    let pid = if path.try_exists()? {
        guard::contained(state, &path)?;
        let value: Value = serde_json::from_slice(&fs::read(path)?)?;
        value["pid"]
            .as_u64()
            .and_then(|pid| u32::try_from(pid).ok())
            .filter(|pid| ctx.pids.is_alive(*pid))
    } else {
        None
    };
    for service in &mut d.inspection.services {
        service.pid = pid;
        service.running = pid.is_some();
    }
    Ok(())
}
