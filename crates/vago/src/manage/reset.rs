//! Reset swaps in a fresh home on the same volume. Until the last
//! rename, recovery moves the program back. After it, only the old
//! data and the explicitly previewed sidecar still need deletion.
use super::*;

pub fn pending(ctx: &FinderContext, harness: &str) -> Result<PathBuf> {
    ensure!(catalog::entry(harness).is_some(), "Unknown harness");
    Ok(data(ctx)?.join("locks").join(format!("{harness}.lock")))
}

pub fn plan(p: &mut Plan, d: &InstallationDescription) -> Result<()> {
    for part in d.inspection.parts.iter().filter(|e| e.exists) {
        let path = Path::new(&part.path);
        if part.kind == "program" {
            guard::contained(&p.home, path)?;
            p.keep.push(path.strip_prefix(&p.home)?.to_owned());
            p.steps
                .push(format!("Keep program files in {}", path.display()));
        } else if !path.starts_with(&p.home) && p.harness == "claude_code" && p.source == "default"
        {
            guard::plain(path)?;
            ensure!(path.is_file(), "Unexpected Claude sidecar");
            p.remove_path(path.to_owned())?;
        }
    }
    if let Some(exe) = &p.executable
        && exe.starts_with(&p.home)
    {
        ensure!(
            p.keep.iter().any(|k| exe.starts_with(p.home.join(k))),
            "The program would be removed by this reset"
        );
    }
    p.bytes += home::dir_size_bytes(&p.home).saturating_sub(
        p.keep
            .iter()
            .map(|k| home::dir_size_bytes(&p.home.join(k)))
            .sum(),
    );
    p.steps.push(format!(
        "Replace {} with a fresh home and permanently erase the old data",
        p.home.display()
    ));
    Ok(())
}

#[derive(Serialize, serde::Deserialize)]
struct Transaction {
    pid: u32,
    operation: String,
    home: PathBuf,
    keep: Vec<PathBuf>,
    #[serde(default)]
    folder: Option<PathBuf>,
    #[serde(default)]
    extra: Vec<PathBuf>,
    #[serde(default)]
    executable: Option<PathBuf>,
    nonce: String,
}

impl Transaction {
    fn dirs(&self) -> (PathBuf, PathBuf) {
        let parent = self.home.parent().unwrap();
        (
            parent.join(format!(".vago-new-{}", self.nonce)),
            parent.join(format!(".vago-deleting-{}", self.nonce)),
        )
    }

    fn validate(&self, ctx: &FinderContext, harness: &str) -> Result<()> {
        guard::safe_root(ctx, &self.home)?;
        ensure!(
            self.operation == "reset"
                && self.nonce.len() == 64
                && self.nonce.bytes().all(|c| c.is_ascii_hexdigit()),
            "Invalid reset journal"
        );
        for rel in &self.keep {
            ensure!(
                !rel.as_os_str().is_empty()
                    && rel
                        .components()
                        .all(|c| matches!(c, std::path::Component::Normal(_))),
                "Unsafe recovery entry"
            );
        }
        if let Some(folder) = self.folder.as_deref() {
            guard::safe_root(ctx, folder)?;
            ensure!(
                self.home.starts_with(folder),
                "Invalid portable recovery folder"
            );
        }
        for file in &self.extra {
            if harness == "claude_code" {
                ensure!(
                    self.folder.is_none()
                        && Some(&self.home)
                            == catalog::home_default_on(harness, &ctx.platform, &ctx.vars).as_ref()
                        && file == &self.home.with_file_name(".claude.json"),
                    "Invalid sidecar"
                );
            } else {
                profiles::check_extra(ctx, self.folder.as_deref(), harness, file)?;
            }
        }
        Ok(())
    }

    fn verify_fresh(&self, j: &mut Journal) -> Result<()> {
        let p = j.plan;
        if let Some(folder) = &self.folder {
            portable::initialize(&p.harness, folder, &self.home)?;
        }
        if let Some(exe) = &p.executable {
            system::verify(p, exe, None, j)?;
        }
        Ok(())
    }

    fn finish(&self, j: &mut Journal) -> Result<()> {
        let (new, old) = self.dirs();
        for path in [&new, &old, &self.home] {
            if path.try_exists()? || path.is_symlink() {
                guard::plain(path)?;
            }
        }
        if new.try_exists()? {
            if old.try_exists()? {
                ensure!(
                    !self.home.try_exists()?,
                    "Home was recreated during reset. Resolve the conflict before recovery."
                );
                for rel in &self.keep {
                    let staged = new.join(rel);
                    if staged.try_exists()? {
                        guard::contained(&new, &staged)?;
                        ensure!(!old.join(rel).try_exists()?, "Conflicting program files");
                        j.note(
                            "step",
                            &format!("Return {} to original home", rel.display()),
                        )?;
                        fs::rename(staged, old.join(rel))?;
                    }
                }
                j.note("step", "Restore original home")?;
                fs::rename(&old, &self.home)?;
            }
            ensure!(self.home.is_dir(), "Original home is missing");
            // Only empty directories created for program parents may remain.
            for rel in &self.keep {
                if let Some(parent) = rel.parent().filter(|r| !r.as_os_str().is_empty()) {
                    let path = new.join(parent);
                    if path.try_exists()? {
                        fs::remove_dir(path)?;
                    }
                }
            }
            fs::remove_dir(new)?;
        } else if old.try_exists()? {
            ensure!(
                self.home.is_dir() && self.keep.iter().all(|k| self.home.join(k).exists()),
                "Fresh home is incomplete"
            );
            // Keep the old data and journal until the fresh profile is usable.
            // OpenCode's old config lives outside the data home and must be
            // removed before initializing its replacement.
            if j.plan.harness != "opencode" {
                self.verify_fresh(j)?;
            }
            for path in &self.extra {
                if path.try_exists()? {
                    guard::plain(path)?;
                    j.note("step", &format!("Erase {}", path.display()))?;
                    guard::remove(path)?;
                }
            }
            if j.plan.harness == "opencode" {
                self.verify_fresh(j)?;
            }
            j.note("step", &format!("Erase {}", old.display()))?;
            fs::remove_dir_all(old)?;
        } else {
            ensure!(self.home.is_dir(), "Home is missing");
        }
        Ok(())
    }
}

fn read(ctx: &FinderContext, harness: &str) -> Result<Transaction> {
    let path = pending(ctx, harness)?;
    guard::plain(&path)?;
    let tx: Transaction = serde_json::from_slice(&fs::read(path)?)?;
    tx.validate(ctx, harness)?;
    Ok(tx)
}

pub fn recovery_plan(ctx: &FinderContext, harness: &str) -> Result<Plan> {
    let tx = read(ctx, harness)?;
    let (new, old) = tx.dirs();
    // Resolve the executable from the installation, never run a command
    // supplied by the recovery journal. Older transactions store no exe.
    let mut discovery = ctx.clone();
    discovery.probe_versions = false;
    let list = finder::find_installations(&discovery, Some(harness));
    let executable = list
        .installations
        .iter()
        .filter(|r| {
            r.folder.as_deref().map(Path::new) == tx.folder.as_deref()
                && r.home.path.as_deref().map(Path::new) == Some(&tx.home)
        })
        .filter_map(|r| r.executable.as_ref().map(|e| PathBuf::from(&e.path)))
        .find(|exe| {
            tx.executable.as_ref() == Some(exe) || (tx.executable.is_none() && tx.folder.is_some())
        });
    if tx.executable.is_some() && !new.try_exists()? && old.try_exists()? {
        ensure!(
            executable.is_some(),
            "The original program is missing. Restore it before finishing recovery."
        );
    }
    let mut p = Plan {
        harness: harness.into(),
        action: "recover".into(),
        target: harness.into(),
        method: "reset".into(),
        home: tx.home,
        folder: tx.folder,
        executable,
        source: "journal".into(),
        explicit: true,
        fingerprint: tx.nonce,
        ..Default::default()
    };
    if p.folder.is_some() {
        portable::validate(&p, ctx)?;
    }
    guard::check_processes(&p, &[])?;
    if new.try_exists()? {
        p.steps.push(format!(
            "Revert the interrupted reset and restore {}",
            p.home.display()
        ));
    } else if old.try_exists()? {
        p.steps.push(format!(
            "Finish the confirmed reset and permanently erase {}",
            old.display()
        ));
        p.bytes = home::dir_size_bytes(&old);
        p.remove.push(old);
        for extra in tx.extra {
            p.remove_path(extra)?;
        }
        guard::check_processes(&p, &[])?;
        guard::protect(ctx, &p)?;
        guard::fingerprint(&mut p)?;
    } else {
        p.steps.push("Clear the completed reset journal".into());
    }
    Ok(p)
}

pub fn recover(ctx: &FinderContext, p: &Plan, j: &mut Journal) -> Result<()> {
    read(ctx, &p.harness)?.finish(j)?;
    fs::remove_file(pending(ctx, &p.harness)?)?;
    Ok(())
}

pub fn apply(ctx: &FinderContext, p: &Plan, j: &mut Journal) -> Result<()> {
    portable::preflight_reset(p)?;
    let tx = Transaction {
        pid: std::process::id(),
        operation: "reset".into(),
        home: p.home.clone(),
        keep: p.keep.clone(),
        extra: p.remove.clone(),
        folder: p.folder.clone(),
        executable: p.executable.clone(),
        nonce: p.id()?,
    };
    tx.validate(ctx, &p.harness)?;
    let (new, old) = tx.dirs();
    ensure!(
        !new.try_exists()? && !old.try_exists()? && !new.is_symlink() && !old.is_symlink(),
        "Reset staging area is occupied"
    );
    let lock = pending(ctx, &p.harness)?;
    fs::create_dir_all(lock.parent().unwrap())?;
    let mut tmp = tempfile::NamedTempFile::new_in(lock.parent().unwrap())?;
    serde_json::to_writer(&mut tmp, &tx)?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(&lock)?;
    let staged = (|| -> Result<()> {
        j.note("step", "Create empty home")?;
        fs::create_dir(&new)?;
        fs::set_permissions(&new, fs::metadata(&p.home)?.permissions())?;
        j.note("step", &format!("Move old data to {}", old.display()))?;
        fs::rename(&p.home, &old)?;
        for rel in &p.keep {
            j.note("step", &format!("Preserve {}", rel.display()))?;
            guard::contained(&old, &old.join(rel))?;
            fs::create_dir_all(new.join(rel).parent().unwrap())?;
            fs::rename(old.join(rel), new.join(rel))?;
        }
        j.note("step", "Activate the fresh home")?;
        fs::rename(&new, &p.home)?;
        Ok(())
    })();
    tx.finish(j)
        .context("Reset interrupted. Use Recover to complete it.")?;
    fs::remove_file(lock)?;
    staged
}
