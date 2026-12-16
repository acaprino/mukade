use crate::{native, storage::*};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path, PathBuf},
};

fn git(args: &[&str], cwd: Option<&Path>) -> Result<String> {
    native::command(
        "git",
        &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        &[("GIT_TERMINAL_PROMPT", "0")],
        cwd,
    )
    .map(|s| s.trim().to_owned())
}
/// A drive path, a UNC path or a path starting with `/` or `~`, on any platform: a folder on
/// this machine, never a Git URL or an owner/repository.
fn is_local_path(source: &str) -> bool {
    let b = source.as_bytes();
    source.starts_with(['/', '\\', '~'])
        || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
}
fn source_url(input: &str) -> Result<(url::Url, Option<String>)> {
    let raw = if !input.contains("://") && !input.starts_with("git@") {
        format!("https://github.com/{input}")
    } else {
        input.to_owned()
    };
    let mut url = url::Url::parse(&raw)
        .context("Source must be a local path, HTTPS Git URL or owner/repository")?;
    ensure!(
        matches!(url.scheme(), "https" | "file"),
        "Only HTTPS and local file Git sources are supported"
    );
    ensure!(
        url.username().is_empty() && url.password().is_none(),
        "Do not put credentials in source URLs; configure Git authentication"
    );
    let sub = url
        .fragment()
        .map(|fragment| {
            percent_encoding::percent_decode_str(fragment)
                .decode_utf8()
                .map(|s| s.into_owned())
        })
        .transpose()
        .context("The repository path must be UTF-8")?;
    url.set_fragment(None);
    if let Some(ref s) = sub {
        ensure!(
            Path::new(s)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_))),
            "Source subdirectory must stay inside the repository"
        );
    }
    Ok((url, sub))
}
fn latest_release(url: &url::Url) -> Result<Option<String>> {
    if url.host_str() != Some("github.com") {
        return Ok(None);
    }
    let parts: Vec<_> = url.path().trim_matches('/').split('/').collect();
    ensure!(
        parts.len() == 2,
        "Use a repository URL, with #subdirectory when needed"
    );
    let api = format!(
        "https://api.github.com/repos/{}/{}/releases/latest",
        parts[0],
        parts[1].trim_end_matches(".git")
    );
    let exe = if cfg!(windows) { "curl.exe" } else { "curl" };
    let output = native::command(
        exe,
        &[
            "--silent".into(),
            "--show-error".into(),
            "--location".into(),
            "--max-time".into(),
            "40".into(),
            "--header".into(),
            "Accept: application/vnd.github+json".into(),
            "--user-agent".into(),
            "mukade-registry".into(),
            "--write-out".into(),
            "\n%{http_code}".into(),
            api,
        ],
        &[],
        None,
    )?;
    let (body, status) = output.rsplit_once('\n').context("Missing HTTP status")?;
    if status == "404" {
        return Ok(None);
    }
    ensure!(
        status == "200",
        "GitHub release lookup failed (HTTP {status}); current installations were preserved"
    );
    let doc: Value = serde_json::from_str(body)?;
    ensure!(
        doc["draft"] == false && doc["prerelease"] == false,
        "GitHub returned a non-stable release"
    );
    Ok(Some(str_field(&doc, "tag_name")?.to_owned()))
}
fn select_ref(plugin: &Value, repo: &Path, url: &url::Url) -> Result<String> {
    match str_field(plugin, "policy")? {
        "pinned" => Ok(str_field(plugin, "pinned_version")?.to_owned()),
        "head" => Ok("HEAD".into()),
        "stable" => {
            if let Some(release) = latest_release(url)? {
                return Ok(release);
            }
            let tags = git(&["tag", "--sort=-version:refname"], Some(repo))?;
            let tags: Vec<_> = tags.lines().filter(|s| !s.trim().is_empty()).collect();
            if tags.is_empty() {
                Ok("HEAD".into())
            } else {
                bail!(
                    "This upstream has tags but no published stable release. Choose an explicit tag with pinned policy; no tag is silently selected."
                )
            }
        }
        _ => bail!("Invalid version policy"),
    }
}
/// The user's home folder: `USERPROFILE` on Windows, `HOME` elsewhere.
fn home_dir() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
}
/// A source that is `~`, or starts with `~/` or `~\`, names a place under `home`. Any other
/// source (`~user` is not the user's own home), or no known `home`, is the path as written.
fn expand_home(source: &str, home: Option<&Path>) -> PathBuf {
    let Some(home) = home else {
        return PathBuf::from(source);
    };
    match source.strip_prefix('~') {
        Some("") => home.to_path_buf(),
        // Every separator goes: a path that starts with one would replace the home on `join`.
        Some(rest) if rest.starts_with(['/', '\\']) => {
            home.join(rest.trim_start_matches(['/', '\\']))
        }
        _ => PathBuf::from(source),
    }
}
fn checkout(root: &Path, plugin: &Value) -> Result<(PathBuf, String, String)> {
    checkout_in(root, plugin, home_dir().as_deref())
}

fn checkout_in(
    root: &Path,
    plugin: &Value,
    home: Option<&Path>,
) -> Result<(PathBuf, String, String)> {
    let source = str_field(plugin, "source")?;
    let path = expand_home(source, home);
    if path.exists() {
        ensure!(path.is_dir(), "Choose a plugin or store folder");
        let selected = path.canonicalize()?;
        ensure!(
            !root.canonicalize()?.starts_with(&selected),
            "Source cannot contain the plugin registry"
        );
        let revision = tree_hash(&selected)?;
        return Ok((selected, revision, "local".into()));
    }
    let local_name = is_local_path(source)
        || !source.contains(['/', '\\'])
        || source.starts_with("./")
        || source.starts_with(".\\");
    ensure!(!local_name, "Source folder not found: {source}");
    let (url, sub) = source_url(source)?;
    let source_key = hash(&json!(url.as_str()));
    let repos = root.join("sources");
    fs::create_dir_all(&repos)?;
    let repo = repos.join(&source_key).join("repository");
    if !repo.exists() {
        fs::create_dir_all(repo.parent().unwrap())?;
        git(
            &[
                "clone",
                "--mirror",
                "--",
                url.as_str(),
                &repo.to_string_lossy(),
            ],
            None,
        )?;
    } else {
        git(&["fetch", "--prune", "--tags", "origin"], Some(&repo))?;
    }
    let reference = select_ref(plugin, &repo, &url)?;
    ensure!(
        !reference.is_empty() && !reference.starts_with('-') && !reference.contains(['\n', '\r']),
        "Invalid source reference"
    );
    let revision = git(
        &["rev-parse", "--verify", &format!("{reference}^{{commit}}")],
        Some(&repo),
    )?;
    ensure!(
        revision.len() == 40 && revision.chars().all(|c| c.is_ascii_hexdigit()),
        "Expected immutable Git commit"
    );
    let destination = repos.join(&source_key).join(&revision);
    if !destination.exists() {
        let temp = tempfile::tempdir_in(repo.parent().unwrap())?;
        let staged = temp.path().join("checkout");
        git(
            &[
                "clone",
                "--no-checkout",
                "--",
                &repo.to_string_lossy(),
                &staged.to_string_lossy(),
            ],
            None,
        )?;
        git(&["checkout", "--detach", &revision], Some(&staged))?;
        fs::rename(staged, &destination)?;
    }
    let source = if let Some(sub) = sub {
        let candidate = destination
            .join(&sub)
            .canonicalize()
            .with_context(|| format!("The selected repository revision does not contain {sub}"))?;
        ensure!(
            candidate.starts_with(destination.canonicalize()?),
            "Source subdirectory escapes checkout"
        );
        candidate
    } else {
        destination
    };
    ensure!(source.is_dir(), "Choose a plugin or store folder");
    Ok((source, revision, reference))
}
/// A store supplies choices, never extra entries in the user's list. Keep the
/// selected name even for a one-item store, so a later catalog change cannot
/// silently switch the plugin being followed.
struct Entry {
    harness: &'static str,
    name: String,
    folder: Option<PathBuf>,
    metadata: Value,
}

fn catalog(base: &Path) -> Result<Vec<Entry>> {
    let mut entries = vec![];
    for harness in ["claude-code", "codex"] {
        let path = base.join(native::marketplace(harness).unwrap());
        if !path.is_file() {
            continue;
        }
        let doc = read(&path).with_context(|| format!("Invalid store {}", path.display()))?;
        for entry in doc["plugins"]
            .as_array()
            .context("Expected a store plugin list")?
        {
            let name = str_field(entry, "name")?.to_owned();
            let folder = local_source(
                harness,
                &entry["source"],
                doc["metadata"]["pluginRoot"].as_str(),
            )
            .and_then(|relative| inside(base, &relative))
            .filter(|dir| dir.is_dir());
            entries.push(Entry {
                harness,
                name,
                folder,
                metadata: entry.clone(),
            });
        }
    }
    Ok(entries)
}

/// A store can also point to a GitHub repository. Never let a store direct
/// Git to a local path, a custom transport, credentials or an arbitrary host.
/// Only the selected entry is fetched, and only one hop is followed.
fn github_entry(source: &Value) -> Result<Option<Value>> {
    let url = match source["source"].as_str() {
        Some("github") => format!("https://github.com/{}", str_field(source, "repo")?),
        Some("url" | "git-subdir" | "git") => str_field(source, "url")?.to_owned(),
        _ => return Ok(None),
    };
    let (url, sub) = source_url(&url)?;
    let path: Vec<_> = url.path().trim_matches('/').split('/').collect();
    ensure!(
        url.scheme() == "https"
            && url.host_str() == Some("github.com")
            && url.port().is_none()
            && url.query().is_none()
            && sub.is_none()
            && path.len() == 2
            && path.iter().all(|part| !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))),
        "Use the external plugin's HTTPS Git URL directly"
    );
    let mut url = url;
    if let Some(path) = source["path"].as_str() {
        url.set_fragment(Some(path));
    }
    let pin = source["sha"].as_str().or_else(|| source["ref"].as_str());
    Ok(Some(
        json!({"source":url.as_str(), "policy":if pin.is_some() {"pinned"} else {"head"}, "pinned_version":pin}),
    ))
}

fn variant(h: &str, base: &Path) -> Result<Option<PathBuf>> {
    if let Some(adapter) =
        inside(base, &format!("adapters/{h}")).filter(|dir| native::identity(h, dir).is_ok())
    {
        return Ok(Some(adapter));
    }
    if is_native_root(h, base)? {
        return Ok(Some(base.to_path_buf()));
    }
    // Some releases place all adapters in a single subdirectory.
    let mut found = None;
    for entry in fs::read_dir(base)? {
        let Ok(name) = entry?.file_name().into_string() else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        if let Some(dir) = inside(base, &format!("{name}/adapters/{h}"))
            .filter(|dir| native::identity(h, dir).is_ok())
        {
            ensure!(
                found.is_none(),
                "Multiple {h} plugins. Choose a plugin folder or append #folder to the repository URL."
            );
            found = Some(dir);
        }
    }
    Ok(found)
}

fn inspect(root: &Path, plugin: &Value, preview: bool) -> Result<Value> {
    let (source, revision, version) = checkout(root, plugin)?;
    let source = source.canonicalize()?;
    let mut entries = catalog(&source)?;
    let names: BTreeSet<_> = entries.iter().map(|e| e.name.clone()).collect();
    let selected = match plugin["store_plugin"].as_str().filter(|s| !s.is_empty()) {
        Some(name) => {
            ensure!(
                names.contains(name),
                "This store no longer lists {name}. Choose a plugin again."
            );
            Some(name)
        }
        None if names.len() > 1 => {
            ensure!(
                preview,
                "Choose one plugin from this store: {}",
                names.iter().cloned().collect::<Vec<_>>().join(", ")
            );
            return Ok(json!({"plugins":names,"harnesses":[]}));
        }
        None => names.first().map(String::as_str),
    };

    let mut external = vec![];
    if let Some(name) = selected {
        for entry in entries
            .iter_mut()
            .filter(|e| e.name == name && e.folder.is_none())
        {
            if let Some(upstream) = github_entry(&entry.metadata["source"])? {
                let (folder, commit, _) = checkout(root, &upstream)?;
                entry.folder = Some(folder.canonicalize()?);
                external.push(commit);
            }
        }
    }
    let revision = if external.is_empty() {
        revision
    } else {
        hash(&json!([revision, external]))
    };
    let mut roots = BTreeSet::new();
    if let Some(name) = selected {
        for entry in entries.iter().filter(|e| e.name == name) {
            let Some(folder) = &entry.folder else {
                continue;
            };
            ensure!(
                !entries
                    .iter()
                    .any(|other| other.name != name && other.folder.as_ref() == Some(folder)),
                "Several plugins share the folder for {name}. Choose a separate plugin source."
            );
            roots.insert(folder);
        }
        ensure!(
            !roots.is_empty(),
            "No local folder for {name} in this store. Use its upstream Git URL or plugin folder directly."
        );
    } else {
        roots.insert(&source);
    }
    let mut builds = vec![];
    for h in native::HARNESSES {
        if let Some(manual) = plugin["distributions"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|d| d["harness"] == h && (d["origin"].is_null() || d["origin"] == "manual"))
        {
            builds.push(manual.clone());
            continue;
        }
        let mut matching = entries
            .iter()
            .filter(|e| e.harness == h && Some(e.name.as_str()) == selected);
        let entry = matching.next();
        ensure!(
            matching.next().is_none(),
            "Duplicate {h} store entry for the selected plugin"
        );
        let dir = if let Some(e) = entry {
            let Some(folder) = &e.folder else { continue };
            variant(h, folder)?.or_else(|| {
                (h == "claude-code" && !folder.join(".claude-plugin/plugin.json").exists())
                    .then(|| folder.clone())
            })
        } else {
            let mut candidates = BTreeSet::new();
            for folder in &roots {
                if let Some(dir) = variant(h, folder)? {
                    candidates.insert(dir);
                }
            }
            ensure!(
                candidates.len() <= 1,
                "Several {h} variants. Choose a specific plugin folder."
            );
            let found = candidates.pop_first();
            if found.is_none() && selected.is_some() {
                // A repository can put a native variant beside its store. It belongs
                // to this listing only if the manifest names the selected plugin.
                let adapter = inside(&source, &format!("adapters/{h}"));
                [adapter.as_deref(), Some(source.as_path())]
                    .into_iter()
                    .flatten()
                    .find(|dir| {
                        (dir != &source.as_path() || is_native_root(h, dir).unwrap_or(false))
                            && native::identity(h, dir)
                                .is_ok_and(|(name, _)| Some(name.as_str()) == selected)
                    })
                    .map(Path::to_path_buf)
            } else {
                found
            }
        };
        let Some(dir) = dir else { continue };
        let (name, version) = identity_in(h, &dir, entry.map(|e| &e.metadata), &revision)?;
        builds.push(json!({"harness":h,"path":dir,"name":name,"version":version,
            "origin":"native","source_revision":revision}));
    }
    ensure!(
        !builds.is_empty(),
        "No supported plugin manifest found in this source."
    );
    let mut metadata = json!({
        "resolved_source":source, "upstream_revision":revision, "upstream_version":version,
        "last_checked":event("resolve", "complete", "")["time"], "distributions":builds
    });
    if let Some(name) = selected {
        metadata["store_plugin"] = json!(name);
    }
    if preview {
        let harnesses: Vec<_> = builds.iter().map(|d| &d["harness"]).collect();
        return Ok(json!({"plugins":names,"harnesses":harnesses,"resolved":metadata}));
    }
    let mut next = plugin.clone();
    next.as_object_mut()
        .context("Expected plugin")?
        .extend(metadata.as_object().unwrap().clone());
    next.as_object_mut()
        .context("Expected plugin")?
        .remove("source_error");
    Ok(next)
}

pub fn resolve(root: &Path, plugin: &Value) -> Result<Value> {
    inspect(root, plugin, false)
}
pub fn preview(root: &Path, plugin: &Value) -> Result<Value> {
    inspect(root, plugin, true)
}

pub fn missing(plugin: &Value, h: &str) -> String {
    let name = native::harness_name(h);
    if !plugin["resolved_source"].is_string() {
        return format!("Check for updates to look for a {name} plugin in this source");
    }
    format!(
        "The selected plugin has no {name} variant. Choose a different source or supply a local build."
    )
}

fn is_native_root(h: &str, source: &Path) -> Result<bool> {
    let Ok((_, version)) = native::identity(h, source) else {
        return Ok(false);
    };
    Ok(match h {
        "pi" => read(&source.join("package.json"))?.get(h).is_some(),
        "opencode" => declares_opencode(source, &read(&source.join("package.json"))?),
        // `plugin.json` is shared with other hosts. Check for something agy loads as well.
        "antigravity" => {
            !version.is_empty()
                && ["skills", "rules", "hooks.json", "mcp_config.json"]
                    .iter()
                    .any(|part| source.join(part).exists())
        }
        _ => true,
    })
}

fn declares_opencode(source: &Path, package: &Value) -> bool {
    if package.get("opencode").is_some() {
        return true;
    }
    let exports = &package["exports"];
    let Some(entry) = exports["./server"]
        .as_str()
        .or_else(|| exports["."].as_str())
        .filter(|entry| entry.starts_with("./"))
    else {
        return false;
    };
    // Other packages also export servers. An OpenCode entry point or SDK identifies this host.
    let names_opencode = Path::new(entry).file_stem().and_then(|s| s.to_str()) == Some("opencode");
    let uses_sdk = ["dependencies", "peerDependencies", "devDependencies"]
        .iter()
        .any(|key| package[*key]["@opencode/plugin"].is_string());
    (names_opencode || uses_sdk)
        && source
            .canonicalize()
            .ok()
            .and_then(|base| inside(&base, entry))
            .is_some_and(|path| path.is_file())
}

fn identity_in(
    h: &str,
    dir: &Path,
    entry: Option<&Value>,
    revision: &str,
) -> Result<(String, String)> {
    let listed = |key: &str| {
        entry
            .and_then(|e| e[key].as_str())
            .filter(|v| !v.is_empty())
    };
    let (name, version) = match (native::identity(h, dir), listed("name")) {
        (Ok(found), _) => found,
        (Err(_), Some(name)) if h == "claude-code" => (name.to_owned(), String::new()),
        (Err(e), _) => return Err(e),
    };
    if !version.is_empty() || h != "claude-code" {
        return Ok((name, version));
    }
    let version = listed("version")
        .map(str::to_owned)
        .unwrap_or_else(|| revision.chars().take(12).collect());
    Ok((name, version))
}
/// The folder a marketplace entry's `source` names inside the marketplace, as the harness writes it:
/// Claude Code `./path`, or a bare name under `metadata.pluginRoot`; Codex `{"source":"local",
/// "path":...}`. Any other source (another repository, a package, an archive) is not in this one.
fn local_source(h: &str, source: &Value, plugin_root: Option<&str>) -> Option<String> {
    match (h, source) {
        ("claude-code", Value::String(s)) if s == "." || s.starts_with("./") => Some(s.clone()),
        ("claude-code", Value::String(s)) if !s.is_empty() && !s.contains(['/', '\\']) => {
            plugin_root.map(|r| format!("{}/{s}", r.trim_end_matches('/')))
        }
        ("codex", Value::Object(o)) if o.get("source").and_then(Value::as_str) == Some("local") => {
            o.get("path").and_then(Value::as_str).map(str::to_owned)
        }
        _ => None,
    }
}
/// The existing path `relative` names inside `base` (canonical).
fn inside(base: &Path, relative: &str) -> Option<PathBuf> {
    let path = Path::new(relative);
    if !path
        .components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return None;
    }
    let resolved = base.join(path).canonicalize().ok()?;
    resolved.starts_with(base).then_some(resolved)
}
