//! Project-owned sources use the ordinary registry, receipts, planner and host installers.
use super::*;

/// Fill missing harness variants from one selected marketplace entry. Its siblings,
/// native executables and already available distributions stay outside the projection.
pub(crate) fn complete_variants(
    root: &Path,
    settings: &Value,
    plugin: &Value,
    writer: &projects::NativeWriter<'_>,
    fallback: Option<&Path>,
    excluded: &[&Path],
    builds: &mut Vec<Value>,
) -> Result<Value> {
    let portable = |p: &Path| {
        is_regular_file(&p.join("SKILL.md"))
            || ["skills", "commands"].iter().any(|folder| {
                let dir = p.join(folder);
                is_real_dir(&dir)
                    && fs::read_dir(dir).is_ok_and(|list| {
                        list.flatten().any(|e| {
                            if *folder == "commands" {
                                e.path().extension().is_some_and(|ext| ext == "md")
                            } else {
                                is_real_dir(&e.path())
                                    && is_regular_file(&e.path().join("SKILL.md"))
                            }
                        })
                    })
            })
    };
    let native = builds.iter().find(|d| {
        d["origin"] == "native" && d["path"].as_str().is_some_and(|p| portable(Path::new(p)))
    });
    let (source, name, omitted) = if let Some(d) = native {
        (
            Path::new(str_field(d, "path")?),
            str_field(d, "name")?,
            serde_json::from_value::<Vec<std::path::PathBuf>>(d["excluded"].clone())?,
        )
    } else if let Some(dir) = fallback.filter(|path| portable(path)) {
        let name = plugin["store_plugin"]
            .as_str()
            .or_else(|| dir.file_name()?.to_str())
            .context("Plugin name")?;
        (
            dir,
            name,
            excluded
                .iter()
                .filter(|p| p.starts_with(dir))
                .map(|p| p.to_path_buf())
                .collect(),
        )
    } else {
        return Ok(Value::Null);
    };
    if id(name).is_err() || fleet::read_mukade_package(source)?.is_some() {
        return Ok(Value::Null);
    }
    ensure!(
        !root.canonicalize()?.starts_with(source.canonicalize()?),
        "The plugin folder contains the registry"
    );
    let digest = tree_hash_except(source, &omitted)?;
    let local = format!("0.0.0+{}", &digest[..12]);
    let version = native
        .and_then(|d| d["version"].as_str())
        .filter(|v| !v.is_empty())
        .unwrap_or(&local);
    let stamp = hash(&json!([name, version, digest, "portable/2"]));
    let previous = &plugin["portable"];
    let generated = if previous["input"] == stamp
        && previous["builds"].as_array().is_some_and(|old| {
            !old.is_empty()
                && old.iter().all(|d| {
                    d["path"].as_str().is_some_and(|p| {
                        Path::new(p).starts_with(root.join("native"))
                            && tree_hash(Path::new(p)).is_ok_and(|h| d["source_digest"] == h)
                    })
                })
        }) {
        previous.clone()
    } else {
        let temp = tempfile::tempdir_in(root)?;
        let input = temp.path().join("input").join(name);
        publish_copy(source, &input, &digest, &omitted)?;
        let stage = temp.path().join("adapters");
        let doc = writer(settings, &input, &stage, version)?;
        ensure!(
            doc["slug"] == name,
            "Portable adapter changed plugin identity"
        );
        let packages = publish(root, &stage)?;
        let mut variants = vec![];
        for h in native::HARNESSES {
            let path = packages.join(name).join("adapters").join(h);
            if !path.is_dir() {
                continue;
            }
            let (found, actual) = native::identity(h, &path)?;
            let expected = if h == "deepseek" {
                name.to_ascii_lowercase()
            } else {
                name.to_owned()
            };
            ensure!(
                expected == found && version == actual,
                "Wrong {h} adapter for {name}"
            );
            variants.push(
                json!({"harness":h,"name":found,"version":version,"path":path,"origin":"native",
                "source_digest":tree_hash(&path)?,"portable_input":stamp}),
            );
        }
        json!({"input":stamp, "source":name, "routes":doc["routes"], "warnings":doc["warnings"],
            "builds":variants, "bindings":previous["bindings"]})
    };
    for build in generated["builds"]
        .as_array()
        .context("Portable adapters")?
    {
        if !builds.iter().any(|d| d["harness"] == build["harness"]) {
            builds.push(build.clone());
        }
    }
    Ok(generated)
}

pub(super) fn bind_portable(root: &Path, reg: &mut Value, plugin: &mut Value) -> Result<()> {
    if !plugin["portable"].is_object() {
        return Ok(());
    }
    let mut warnings = Vec::new();
    for target in reg["targets"]
        .as_array_mut()
        .context("targets")?
        .iter_mut()
        .filter(|t| t["enabled"] == true)
    {
        let tid = str_field(target, "id")?.to_owned();
        let old = &plugin["portable"]["bindings"][&tid];
        let bindings = bind_target(
            root,
            target,
            std::slice::from_ref(plugin),
            &plugin["portable"]["routes"],
            old,
            &mut warnings,
        )?;
        plugin["portable"]["bindings"][&tid] = bindings;
    }
    plugin["portable"]["binding_warnings"] = json!(warnings);
    Ok(())
}

fn selection(reg: &Value, slug: &str) -> String {
    let targets: Vec<_> = reg["targets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| t["enabled"] == true)
        .map(|t| {
            json!([
                t["id"],
                t["root"],
                t["harness"],
                t["orchestration"]["routes"]
            ])
        })
        .collect();
    let plugins: Vec<_> = reg["plugins"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["native_project"] == slug)
        .map(|p| json!([p["id"], p["targets"]]))
        .collect();
    hash(&json!([targets, plugins]))
}

pub fn native_project_current(reg: &Value, slug: &str, revision: &Value) -> bool {
    let state = &reg["native_projects"][slug];
    state["format"] == 2
        && state["refresh_error"].is_null()
        && state["revision"] == *revision
        && state["selection"] == selection(reg, slug)
}

/// A malformed update blocks its own sources, leaving other collections eligible for sync.
pub fn native_project_failure(
    root: &Path,
    slug: &str,
    previous: &Value,
    reason: &str,
) -> Result<()> {
    let (_lock, mut reg) = locked_registry(root)?;
    let state = &mut reg["native_projects"][slug];
    if *state != *previous || state["refresh_error"] == reason {
        return Ok(());
    }
    state["refresh_error"] = json!(reason);
    state["warnings"] = json!([reason]);
    for row in reg["plugins"]
        .as_array_mut()
        .context("plugins")?
        .iter_mut()
        .filter(|p| p["native_project"] == slug)
    {
        row["project_source_error"] = json!(reason);
        row["source_error"] = json!(reason);
    }
    sync_status::invalidate_plan(root, true)?;
    save_registry(root, &mut reg)
}

fn publish(root: &Path, stage: &Path) -> Result<std::path::PathBuf> {
    let parent = root.join("native");
    fs::create_dir_all(&parent)?;
    ensure!(
        is_real_dir(&parent) && is_real_dir(stage),
        "Invalid native package folder"
    );
    let digest = tree_hash(stage)?;
    let dest = verified_slot(&parent.join(&digest), &digest)?;
    if !dest.try_exists()? {
        fs::create_dir_all(dest.parent().context("Native package parent")?)?;
        fs::rename(stage, &dest)?;
    }
    ensure!(
        is_real_dir(&dest) && tree_hash(&dest)? == digest,
        "Native package changed"
    );
    Ok(dest)
}

fn bind_target(
    root: &Path,
    target: &mut Value,
    plugins: &[Value],
    routes: &Value,
    previous: &Value,
    warnings: &mut Vec<String>,
) -> Result<Value> {
    let h = str_field(target, "harness")?;
    let mut entries = vec![];
    for plugin in plugins.iter().filter(|p| {
        p["native_source"] != "_coordinator"
            && p["targets"]
                .as_array()
                .is_some_and(|ts| ts.contains(&target["id"]))
    }) {
        let pid = str_field(plugin, "id")?;
        let Some(build) = plugin["distributions"]
            .as_array()
            .context("distributions")?
            .iter()
            .find(|d| d["harness"] == h)
        else {
            continue;
        };
        let path = Path::new(str_field(build, "path")?);
        let name = str_field(build, "name")?;
        let mut artifact = json!({"name":name, "digest":build["source_digest"],
            "native_id":native::native_id(h, pid, name, path)?});
        set_profile_destination(root, target, h, pid, &mut artifact)?;
        let source = plugin
            .get("native_source")
            .unwrap_or(&plugin["portable"]["source"]);
        entries.push(json!({"source":source, "id":artifact["native_id"], "path":path}));
    }
    orchestration::bind_project(target, &entries, routes, previous, warnings)
}

fn install_selected(
    root: &Path,
    reg: &Value,
    ids: &BTreeSet<String>,
    warnings: &mut Vec<String>,
) -> Result<Value> {
    let mut receipts = load_receipts(root, reg)?;
    let mut plan = plan_scoped(root, reg, &receipts, (None, None, None), None, Some(ids))?;
    warnings.extend(
        plan["blockers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned),
    );
    if plan["operations"].as_array().is_none_or(Vec::is_empty) {
        return Ok(json!(0));
    }
    let scope = ids.first().context("Empty installation scope")?;
    plan["plugin_id"] = json!(scope);
    persist_plan(root, reg, &plan, (None, Some(scope), None), None)?;
    let result = apply(
        root,
        reg,
        &mut receipts,
        &json!({
            "plan_id":plan["id"],"allow_blocked":true,"skip_removals":true,"skip_replacements":true
        }),
    )?;
    Ok(result["applied"].clone())
}

/// A profile may omit a source or keep a local edit. Never advertise those routes
/// through its installed hook, even if another profile uses the complete package.
fn filter_coordinator(
    root: &Path,
    target: &Value,
    plugin: &mut Value,
    doc: &Value,
    bindings: &Value,
    render: &impl Fn(&Path, &Path, &str) -> Result<()>,
) -> Result<()> {
    let intents = doc["routes"]["intents"]
        .as_array()
        .context("Project workflows")?;
    let selected: Vec<_> = intents
        .iter()
        .filter(|i| i["id"].as_str().is_some_and(|id| bindings[id].is_object()))
        .collect();
    if selected.len() == intents.len() {
        return Ok(());
    }
    let h = str_field(target, "harness")?;
    let tid = str_field(target, "id")?;
    let build = plugin["distributions"]
        .as_array_mut()
        .context("distributions")?
        .iter_mut()
        .find(|d| d["harness"] == h)
        .context("Missing coordinator adapter")?;
    let temp = tempfile::tempdir_in(root)?;
    let spec = temp.path().join("coordinator.json");
    let stage = temp.path().join("adapter");
    write(
        &spec,
        &json!({"plugin": doc["coordinator"], "intents": selected}),
    )?;
    render(&spec, &stage, h)?;
    let path = publish(root, &stage)?.join(h);
    let (name, version) = native::identity(h, &path)?;
    ensure!(
        build["name"] == name && build["version"] == version,
        "Wrong coordinator for {tid}"
    );
    build["profiles"][tid] = json!({"path":path, "source_digest":tree_hash(&path)?});
    Ok(())
}

/// An explicit open replaces the single package built from the same archive. The coordinator has its
/// name: a host would keep two plugins called the same, or block both where only one copy fits.
/// The profile leaves the package and its receipt passes to the coordinator, so the install that
/// follows replaces that copy. Returns the names of the profiles that changed.
fn take_over_package(
    root: &Path,
    reg: &mut Value,
    slug: &str,
    file: &Path,
    coordinator: &Value,
) -> Result<Vec<String>> {
    let pid = str_field(coordinator, "id")?;
    let wanted = coordinator["targets"].as_array().context("targets")?;
    let archive = projects::same_file(&file.to_string_lossy());
    let mut receipts = load_receipts(root, reg)?;
    let mut taken = vec![];
    for package in reg["plugins"].as_array_mut().context("plugins")? {
        let same_archive = package["project"] == slug
            || package["source"]
                .as_str()
                .is_some_and(|source| projects::same_file(source) == archive);
        if !package["native_project"].is_null() || !same_archive {
            continue;
        }
        let old = str_field(package, "id")?.to_owned();
        let targets = package["targets"]
            .as_array_mut()
            .context("plugin targets")?;
        let mut kept = vec![];
        for target in std::mem::take(targets) {
            let tid = target.as_str().context("plugin target")?;
            // shortcut: two copies already installed stay until the person removes one, extend this
            // when opening a collection may also uninstall.
            let both = [pid, old.as_str()]
                .iter()
                .all(|id| receipt_for(&receipts, tid, id, None).is_some());
            if both || !wanted.contains(&target) {
                kept.push(target);
                continue;
            }
            let all = receipts.as_object_mut().context("receipts")?;
            for (key, mut receipt) in std::mem::take(all) {
                let key = if receipt["target_id"] == tid && receipt["plugin_id"] == old {
                    receipt["plugin_id"] = json!(pid);
                    receipt_key(tid, pid, receipt["component"].as_str())
                } else {
                    key
                };
                all.insert(key, receipt);
            }
            taken.push(target);
        }
        *targets = kept;
    }
    if !taken.is_empty() {
        // Ownership goes first. If the registry is not saved after it, opening again completes the change.
        write(&root.join("receipts.json"), &receipts)?;
    }
    Ok(reg["targets"]
        .as_array()
        .context("targets")?
        .iter()
        .filter(|target| taken.contains(&target["id"]))
        .map(|target| text(&target["name"]))
        .collect())
}

/// Commit the whole verified set and its workflow ownership in one registry write.
/// A subsequent host error leaves the enrolled rows available for ordinary sync/recovery.
pub fn save_native_project(
    root: &Path,
    file: &Path,
    revision: &Value,
    stage: &Path,
    doc: &Value,
    install: bool,
    render: impl Fn(&Path, &Path, &str) -> Result<()>,
) -> Result<Value> {
    let slug = str_field(doc, "slug")?;
    id(slug)?;
    let (_lock, mut reg) = locked_registry(root)?;
    ensure!(
        projects::listed_path(&reg, slug).map(Path::new) == Some(file)
            && doc["digest"] == revision["digest"]
            && projects::native_revision(file)? == *revision,
        "The native project changed. Open it again."
    );
    let mut warnings: Vec<String> = serde_json::from_value(doc["warnings"].clone())?;
    let previous = reg["native_projects"][slug].clone();
    let mut state =
        json!({"format":2, "revision":revision, "sources":{}, "bindings":previous["bindings"]});
    let mut ids = BTreeSet::new();
    let mut plugins = vec![];
    let mut skills = 0;
    for item in doc["plugins"].as_array().context("Native source list")? {
        let source = str_field(item, "id")?;
        id(source)?;
        let coordinator = source == "_coordinator";
        let label = if coordinator { slug } else { source };
        let pid = format!("native-{}", &hash(&json!([slug, source]))[..16]);
        let old = reg["plugins"]
            .as_array()
            .context("plugins")?
            .iter()
            .find(|p| p["id"] == pid);
        ensure!(
            old.is_none_or(|p| p["native_project"] == slug && p["native_source"] == source),
            "Plugin ID {pid} already in use"
        );
        if old.is_none() && previous["sources"].get(source).is_some() {
            state["sources"][source] = Value::Null; // Removed by the owner.
            continue;
        }
        // Workflow edits publish only the coordinator. Keep the existing source paths and bytes.
        let package = publish(root, &stage.join(source))?;
        let mut builds = vec![];
        let hosts = item["hosts"].as_array().context("Native hosts")?;
        for h in native::HARNESSES {
            if !hosts.iter().any(|entry| entry == h) {
                continue;
            }
            let path = package.join("adapters").join(h);
            let (name, version) = native::identity(h, &path)?;
            let base = if h == "deepseek" {
                label.to_ascii_lowercase()
            } else {
                label.to_owned()
            };
            let qualified = !coordinator
                && matches!(h, "hermes" | "antigravity" | "deepseek")
                && name == format!("{base}-{slug}");
            ensure!(
                (name == base || qualified) && item["version"] == version,
                "Wrong native package for {source}/{h}"
            );
            builds.push(json!({"harness":h, "name":name, "version":version, "path":path,
                "origin":"native", "source_digest":tree_hash(&path)?, "source_revision":hash(revision)}));
        }
        let mut known = Vec::new();
        let mut selected = Vec::new();
        for target in reg["targets"].as_array().context("targets")? {
            let tid = &target["id"];
            let seen = old.is_some_and(|p| {
                p["native_profiles"]
                    .as_array()
                    .is_some_and(|ts| ts.contains(tid))
            });
            let available = builds.iter().any(|d| d["harness"] == target["harness"]);
            let active = target["enabled"] == true && available;
            if seen || active {
                known.push(tid.clone());
            }
            if (old.is_some_and(|p| p["targets"].as_array().is_some_and(|ts| ts.contains(tid)))
                || active && !seen)
                && available
            {
                selected.push(tid.clone());
            }
        }
        let mut plugin = json!({"id":pid,"name":label,"source":file,"native_project":slug,
            "native_source":source,"native_profiles":known, "native_repository":item["repository"],
            "native_commit":item["commit"],"native_skills":item["skills"],"policy":"head","pinned_version":"",
            "targets":selected,"upstream_revision":hash(revision),"upstream_version":item["version"],
            "distributions":builds});
        if !coordinator {
            let original = package.join("original");
            plugin["native_original"] = json!({"path":original,"digest":tree_hash(&original)?});
        }
        validate_plugin(&plugin, &reg)?;
        ensure!(ids.insert(pid.clone()), "Duplicate native source {source}");
        if coordinator {
            state["coordinator"] = json!(pid);
        }
        skills += item["skills"].as_array().context("Native skills")?.len();
        state["sources"][source] = json!(pid);
        plugins.push(plugin);
    }
    for target in reg["targets"]
        .as_array_mut()
        .context("targets")?
        .iter_mut()
        .filter(|t| t["enabled"] == true)
    {
        let tid = str_field(target, "id")?.to_owned();
        let coordinator = plugins.iter().position(|p| {
            p["native_source"] == "_coordinator"
                && p["targets"]
                    .as_array()
                    .is_some_and(|ids| ids.contains(&target["id"]))
        });
        let inactive = json!({"intents":[]});
        state["bindings"][&tid] = bind_target(
            root,
            target,
            &plugins,
            if coordinator.is_some() {
                &doc["routes"]
            } else {
                &inactive
            },
            &previous["bindings"][&tid],
            &mut warnings,
        )?;
        if let Some(index) = coordinator {
            filter_coordinator(
                root,
                target,
                &mut plugins[index],
                doc,
                &state["bindings"][&tid],
                &render,
            )?;
        }
    }
    // A background refresh leaves the package where the person selected it.
    let replaced = match plugins
        .iter()
        .find(|p| p["native_source"] == "_coordinator")
    {
        Some(coordinator) if install => take_over_package(root, &mut reg, slug, file, coordinator)?,
        _ => vec![],
    };
    let mut changed = !replaced.is_empty();
    for plugin in plugins {
        if !reg["plugins"]
            .as_array()
            .context("plugins")?
            .contains(&plugin)
        {
            upsert(&mut reg["plugins"], plugin)?;
            changed = true;
        }
    }
    state["selection"] = json!(selection(&reg, slug));
    state["warnings"] = json!(warnings);
    if changed || previous != state {
        reg["native_projects"][slug] = state;
        sync_status::invalidate_plan(root, true)?;
        save_registry(root, &mut reg)?;
    }
    if !replaced.is_empty() {
        warnings.push(format!(
            "{slug} replaces its single package on {}.",
            name_list(&replaced)
        ));
    }
    let applied = if install
        && !ids.is_empty()
        && reg["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|t| t["enabled"] == true)
    {
        install_selected(root, &reg, &ids, &mut warnings)?
    } else {
        json!(0)
    };
    Ok(
        json!({"plugins":ids.len(), "skills":skills, "applied":applied, "warnings":warnings,
        "workflows":doc["routes"]["intents"].as_array().map_or(0, Vec::len)}),
    )
}
