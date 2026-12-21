//! Bring the desired list across from the legacy plugin registry. Receipts, generated builds, executable
//! overrides and unattended sync permissions belong to the old installation.
use super::*;

pub(super) fn import(data: &Path, current: &Value, payload: &Value) -> Result<Value> {
    let source = Path::new(str_field(payload, "directory")?);
    ensure!(
        source.is_absolute() && source.join("registry.json").is_file(),
        "Choose the legacy data directory containing registry.json"
    );
    ensure!(
        source.canonicalize()? != data.canonicalize()?,
        "Choose a separate registry directory"
    );
    let old = load_registry(source)?;
    let mut next = current.clone();
    let mut warnings = Vec::new();
    let mut copied = Vec::new();
    let mut digests = BTreeMap::new();

    for row in old["projects"].as_array().context("projects")? {
        let path = Path::new(str_field(row, "path")?);
        if !path.is_file() || path.starts_with(source) {
            warnings.push(format!(
                "Keep or relocate the project file {}",
                path.display()
            ));
        }
        let list = next["projects"].as_array_mut().context("projects")?;
        if !list.contains(row) {
            list.push(row.clone());
        }
    }
    next["projects"] = projects::validate_list(&next["projects"])?;
    for legacy in old["targets"].as_array().context("targets")? {
        let tid = str_field(legacy, "id")?;
        id(tid)?;
        let mut target = json!({"id":tid,"name":str_field(legacy,"name")?,"harness":str_field(legacy,"harness")?,
            "root":str_field(legacy,"root")?,"executable":"","enabled":false});
        if let Some(found) = next["targets"]
            .as_array()
            .context("targets")?
            .iter()
            .find(|t| t["id"] == tid)
        {
            ensure!(
                found["root"] == target["root"] && found["harness"] == target["harness"],
                "Conflicting harness profile {tid}"
            );
            ensure!(
                found["enabled"] == false,
                "Disable profile {tid} before adding imported plugins to it"
            );
            continue;
        }
        let root = validate_target(&target, &next)?;
        target["root"] = json!(root);
        next["targets"]
            .as_array_mut()
            .context("targets")?
            .push(target);
    }
    for legacy in old["plugins"].as_array().context("plugins")? {
        let pid = str_field(legacy, "id")?;
        id(pid)?;
        ensure!(
            !next["plugins"]
                .as_array()
                .context("plugins")?
                .iter()
                .any(|p| p["id"] == pid),
            "Conflicting plugin {pid}"
        );
        let mut plugin = json!({"id":pid,"name":legacy["name"], "policy":legacy["policy"],
            "pinned_version":legacy["pinned_version"].as_str().unwrap_or(""),"targets":legacy["targets"],"distributions":[]});
        for key in ["project", "store_plugin"] {
            if let Some(value) = legacy[key].as_str() {
                plugin[key] = json!(value);
            }
        }
        let location = match plugin["project"].as_str() {
            Some(project) => projects::listed_path(&old, project)
                .context("Plugin points to an unlisted project")?,
            None => str_field(legacy, "source")?,
        };
        plugin["source"] = json!(sources::normalized_source(location)?);
        if Path::new(location).starts_with(source) {
            warnings.push(format!(
                "Relocate the source of {pid} before retiring the old directory"
            ));
        }
        for build in legacy["distributions"]
            .as_array()
            .context("distributions")?
        {
            match build["origin"].as_str() {
                Some("mukade" | "muro") => warnings.push(format!(
                    "Adapt {pid} again for {}",
                    str_field(build, "harness")?
                )),
                None | Some("manual") if plugin["project"].is_null() => {
                    let path = str_field(build, "path")?;
                    if Path::new(path).starts_with(source) {
                        warnings.push(format!("Recreate the manual build of {pid} at {path}"));
                    } else {
                        plugin["distributions"].as_array_mut().context("distributions")?.push(json!({
                            "harness":build["harness"],"path":path,"version":build["version"],"origin":"manual"}));
                    }
                }
                _ => {}
            }
        }
        validate_plugin(&plugin, &next)?;
        let instructions = instructions::read(source, legacy)?;
        let existing = instructions::read(data, &plugin)?;
        ensure!(
            existing.files.is_empty() || existing.files == instructions.files,
            "Conflicting instructions for {pid}"
        );
        digests.insert(pid, instructions.digest());
        if existing.files.is_empty() && !instructions.files.is_empty() {
            copied.push((instructions::directory(data, &plugin)?, instructions));
        }
        next["plugins"]
            .as_array_mut()
            .context("plugins")?
            .push(plugin);
    }
    if payload["include_ai"] == true {
        ai::validate(&old["settings"]["ai"])?;
        next["settings"]["ai"] = old["settings"]["ai"].clone();
        next["settings"]["agent"] = old["settings"]["agent"].clone();
    }
    let review = hash(&json!([source, old["revision"], next, digests, warnings]));
    let mut result = json!({"imported":false,"revision":current["revision"],"review":review,
        "projects":next["projects"],"plugins":next["plugins"],"targets":next["targets"],
        "instructions":digests,"warnings":warnings});
    if payload["include_ai"] == true {
        result["ai"] = next["settings"]["ai"].clone();
    }
    if let Some(confirm) = payload.get("confirm") {
        revision(current, payload)?;
        ensure!(
            confirm.as_str() == Some(&review),
            "Import changed. Review it again"
        );
        // No file in the source is moved or replaced. A retry accepts identical snapshots.
        for (dir, set) in copied {
            fs::create_dir_all(&dir)?;
            for (relative, bytes) in set.files {
                let path = dir.join(Path::new(&relative).strip_prefix("custom-instructions")?);
                let parent = path.parent().context("Instruction directory missing")?;
                fs::create_dir_all(parent)?;
                let mut file = tempfile::NamedTempFile::new_in(parent)?;
                std::io::Write::write_all(&mut file, &bytes)?;
                file.persist_noclobber(path)?;
            }
        }
        sync_status::invalidate_plan(data, true)?;
        save_registry(data, &mut next)?;
        result["revision"] = next["revision"].clone();
        result["imported"] = json!(true);
    }
    Ok(result)
}
