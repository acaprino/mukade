use crate::{native, projects, storage::*};
pub(crate) mod pi;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
};

pub(crate) fn is_adapted(build: &Value) -> bool {
    matches!(build["origin"].as_str(), Some("mukade" | "muro"))
}

/// The private Windows tools shipped with the factory. A source build uses PATH.
fn source_tool(relative: &str, fallback: &str) -> String {
    if cfg!(windows)
        && let Ok(exe) = std::env::current_exe()
        && let Some(root) = exe.parent()
    {
        let path = root.join("resources/tools").join(relative);
        if path.is_file() {
            return path.to_string_lossy().into_owned();
        }
    }
    fallback.to_owned()
}

fn git(args: &[&str], cwd: Option<&Path>) -> Result<String> {
    native::command(
        &source_tool("git/cmd/git.exe", "git"),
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
        &source_tool("curl/bin/curl.exe", exe),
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
/// Resolve shorthand by syntax, never by the launch directory. Relative local
/// folders must be explicit, and become absolute on save.
pub(crate) fn normalized_source(input: &str) -> Result<String> {
    let source = input.trim();
    ensure!(!source.is_empty(), "Source is required");
    if pi::specifier(source)?.is_some() {
        return Ok(source.to_owned());
    }
    if is_local_path(source)
        || source.starts_with("./")
        || source.starts_with(".\\")
        || source.starts_with("../")
        || source.starts_with("..\\")
        || !source.contains(['/', '\\'])
    {
        let path = expand_home(source, home_dir().as_deref());
        ensure!(!path.starts_with("~"), "Cannot locate the home folder");
        let absolute = std::path::absolute(path)?;
        return Ok(absolute.to_string_lossy().into_owned());
    }
    let (mut url, _) = source_url(source)?;
    // Preserve the original URL encoding (including literal percent signs).
    url.set_fragment(source.split_once('#').map(|(_, f)| f));
    Ok(url.into())
}

fn is_mp(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("mp"))
}

/// Only the selected folder is inspected. In a store, its .mp owns the release even if a
/// previous release has left adapter folders beside it. Several files require an explicit choice.
fn plugin_source(path: &Path, source: &str) -> Result<PathBuf> {
    if !path.is_dir() {
        ensure!(is_mp(path), "Choose a plugin folder or a .mp project file");
        ensure!(
            !path.is_symlink(),
            "A .mp source must be a regular file: {}",
            path.display()
        );
        return Ok(path.canonicalize()?);
    }
    let folder = path.canonicalize()?;
    let mut files = vec![];
    for entry in fs::read_dir(&folder)? {
        let entry = entry?;
        if is_mp(&entry.path()) && !entry.file_type()?.is_dir() {
            files.push(entry.path());
        }
    }
    files.sort();
    match files.as_slice() {
        [] => Ok(folder),
        [file] => {
            ensure!(
                fs::symlink_metadata(file)?.is_file(),
                "A .mp source must be a regular file: {}",
                file.display()
            );
            Ok(file.clone())
        }
        _ => {
            let choices: Vec<_> = files
                .iter()
                .map(|p| {
                    if path == Path::new(source) || is_local_path(source) {
                        p.display().to_string()
                    } else {
                        narrowed(source, &p.file_name().unwrap_or_default().to_string_lossy())
                    }
                })
                .collect();
            bail!("Choose one .mp file: {}", choices.join(" or "))
        }
    }
}

/// `checkout` for a given home folder, which a test sets and the user's own never changes.
/// `source` narrowed to `folder`, a folder of what it resolves to.
fn narrowed(source: &str, folder: &str) -> String {
    if is_local_path(source) {
        return Path::new(source)
            .join(folder)
            .to_string_lossy()
            .into_owned();
    }
    match source.split_once('#') {
        Some((base, sub)) => format!("{base}#{}/{folder}", sub.trim_end_matches('/')),
        None => format!("{source}#{folder}"),
    }
}

#[derive(Eq, PartialEq, Ord, PartialOrd)]
struct RevisionKey {
    repo: PathBuf,
    policy: String,
    pin: Option<String>,
    locked: Option<String>,
}

type Checkout = (PathBuf, String, String);

/// A single check observes each upstream once, including stores with several #folders.
/// Never keep a Git result across requests. A fresh check must see newly published commits.
#[derive(Default)]
pub(crate) struct Checkouts {
    fetched: BTreeMap<PathBuf, Result<(), String>>,
    revisions: BTreeMap<RevisionKey, Result<Checkout, String>>,
}

fn checkout(
    checkouts: &mut Checkouts,
    root: &Path,
    plugin: &Value,
    source: &str,
    locked: Option<&str>,
) -> Result<Checkout> {
    let path = Path::new(source);
    if path.is_absolute() {
        ensure!(
            path.is_dir() || (is_mp(path) && path.is_file() && !path.is_symlink()),
            "Source folder or project not found: {source}"
        );
        let selected = path.canonicalize()?;
        ensure!(
            !root.canonicalize()?.starts_with(&selected),
            "Source cannot contain the plugin registry"
        );
        // A store may contain unrelated projects. Hash only selected builds below.
        return Ok((selected, String::new(), "local".into()));
    }
    let (url, sub) = source_url(source)?;
    let source_key = hash(&json!(url.as_str()));
    let repos = root.join("sources");
    fs::create_dir_all(&repos)?;
    let repo = repos.join(&source_key).join("repository");
    let key = RevisionKey {
        repo: repo.clone(),
        policy: str_field(plugin, "policy")?.to_owned(),
        pin: plugin["pinned_version"].as_str().map(str::to_owned),
        locked: locked.map(str::to_owned),
    };
    // Report a failed fetch to all affected rows. Retrying once per row can
    // stall an entire store while its remote is down.
    checkouts
        .fetched
        .entry(repo.clone())
        .or_insert_with(|| refresh_mirror(&repo, &url).map_err(|e| format!("{e:#}")))
        .as_ref()
        .map_err(|reason| anyhow::anyhow!("{reason}"))?;
    let (destination, revision, reference) = checkouts
        .revisions
        .entry(key)
        .or_insert_with(|| {
            checkout_revision(&repo, plugin, &url, locked).map_err(|e| format!("{e:#}"))
        })
        .clone()
        .map_err(anyhow::Error::msg)?;
    let source = if let Some(sub) = sub {
        ensure!(
            !destination.join(&sub).is_symlink(),
            "Source cannot be a symbolic link"
        );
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
    ensure!(
        source.is_dir() || (is_mp(&source) && source.is_file()),
        "Choose a plugin or store folder or a .mp file"
    );
    Ok((source, revision, reference))
}

fn refresh_mirror(repo: &Path, url: &url::Url) -> Result<()> {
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
        git(&["fetch", "--prune", "--tags", "origin"], Some(repo))?;
    }
    Ok(())
}

fn checkout_revision(
    repo: &Path,
    plugin: &Value,
    url: &url::Url,
    locked: Option<&str>,
) -> Result<Checkout> {
    let reference = select_ref(plugin, repo, url)?;
    ensure!(
        !reference.is_empty() && !reference.starts_with('-') && !reference.contains(['\n', '\r']),
        "Invalid source reference"
    );
    let commit = locked.unwrap_or(&reference);
    ensure!(locked.is_none_or(valid_commit), "Invalid locked revision");
    let revision = git(
        &["rev-parse", "--verify", &format!("{commit}^{{commit}}")],
        Some(repo),
    )?;
    ensure!(valid_commit(&revision), "Expected immutable Git commit");
    // A cached checkout might have been edited, even in an ignored file.
    // Leave it intact for existing readers and publish a fresh checkout beside it.
    let parent = repo.parent().unwrap();
    let mut destination = parent.join(&revision);
    let mut generation = 0;
    while destination.try_exists()? {
        if !destination.is_symlink()
            && destination.join(".git").is_dir()
            && git(&["rev-parse", "HEAD"], Some(&destination)).is_ok_and(|head| head == revision)
            && git(
                &[
                    "status",
                    "--porcelain",
                    "--untracked-files=all",
                    "--ignored",
                ],
                Some(&destination),
            )
            .is_ok_and(|changes| changes.is_empty())
        {
            break;
        }
        generation += 1;
        destination = parent.join(format!("{revision}-{generation}"));
    }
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
    Ok((destination, revision, reference))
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

fn variant(h: &str, base: &Path, excluded: &[&Path]) -> Result<Option<PathBuf>> {
    let allowed = |dir: &Path| !excluded.iter().any(|other| dir.starts_with(other));
    if let Some(adapter) = inside(base, &format!("adapters/{h}"))
        .filter(|dir| allowed(dir) && native::identity(h, dir).is_ok())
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
            .filter(|dir| allowed(dir) && native::identity(h, dir).is_ok())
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

/// Before the lock was recorded separately, distribution paths still
/// identified their checkout under sources/<repository key>/<commit>/...
/// Recover that pin without ever guessing a new upstream head.
fn previous_commit(address: &str, plugin: &Value) -> Result<String> {
    let (url, _) = source_url(address)?;
    let key = hash(&json!(url.as_str()));
    std::iter::once(&plugin["resolved_source"])
        .chain(
            plugin["distributions"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|d| &d["path"]),
        )
        .filter_map(Value::as_str)
        .find_map(|path| {
            Path::new(path).ancestors().find_map(|dir| {
                let parent = dir.parent()?;
                if parent.file_name()?.to_str()? != key || !parent.parent()?.ends_with("sources") {
                    return None;
                }
                let revision = dir.file_name()?.to_str()?.split('-').next()?;
                valid_commit(revision).then(|| revision.to_owned())
            })
        })
        .context("The existing pin could not be verified. Select a new pin.")
}

fn valid_commit(revision: &str) -> bool {
    revision.len() == 40 && revision.bytes().all(|c| c.is_ascii_hexdigit())
}

pub(crate) fn inspect(
    checkouts: &mut Checkouts,
    root: &Path,
    plugin: &Value,
    preview: bool,
    settings: &Value,
    reader: &projects::ProjectReader<'_>,
    writer: Option<&projects::NativeWriter<'_>>,
) -> Result<Value> {
    let address = normalized_source(str_field(plugin, "source")?)?;
    if let Some(spec) = pi::specifier(&address)? {
        return pi::inspect(checkouts, root, plugin, &address, spec, preview);
    }
    let pinned = plugin["policy"] == "pinned";
    let lock = &plugin["pin_lock"];
    let locked = pinned
        && lock["source"] == address
        && lock["version"] == plugin["pinned_version"]
        && lock["selection"] == plugin["store_plugin"];
    let legacy_pin = pinned
        && lock.is_null()
        && plugin["upstream_revision"].is_string()
        && plugin["upstream_version"] == plugin["pinned_version"];
    let parent = if locked {
        lock["commit"].as_str().map(str::to_owned)
    } else if legacy_pin && !Path::new(&address).is_absolute() {
        Some(previous_commit(&address, plugin)?)
    } else {
        None
    };
    let (source, revision, version) =
        checkout(checkouts, root, plugin, &address, parent.as_deref())?;
    let source = source.canonicalize()?;
    // A selected marketplace entry stays scoped to that entry. A project
    // store with no explicit selection owns the archive at the checked ref.
    if !plugin["store_plugin"].is_string() {
        let file = plugin_source(&source, &address)?;
        if file.is_file() {
            let build = reader(settings, &file).context("Cannot use the .mp plugin source")?;
            let slug = build
                .release
                .file_name()
                .and_then(|s| s.to_str())
                .context("Missing project slug")?;
            if let Some(id) = plugin["project"].as_str() {
                ensure!(
                    id == slug,
                    "The project file now holds {slug}, but this plugin belongs to {id}"
                );
            }
            if let Some(previous) = plugin["resolved_source"]
                .as_str()
                .filter(|_| plugin["resolved_project"].is_object())
            {
                ensure!(
                    Path::new(previous).file_name() == build.release.file_name(),
                    "The .mp source now holds another plugin. Choose it again."
                );
            }
            let local = revision.is_empty();
            if local && pinned {
                ensure!(
                    plugin["pinned_version"] == build.version,
                    "The local .mp has version {}, but this plugin is pinned to {}",
                    build.version,
                    str_field(plugin, "pinned_version")?
                );
            }
            let commit = if local { &build.digest } else { &revision };
            let mut builds = vec![];
            let mut offered = vec![];
            for h in native::HARNESSES {
                let dir = build.release.join("adapters").join(h);
                if !dir.join("INSTALL.md").is_file() {
                    continue;
                }
                let Ok((name, version)) = identity_in(h, &dir, None, commit) else {
                    continue;
                };
                if version.is_empty() {
                    continue;
                }
                let mut dist = json!({"harness":h,"path":dir.canonicalize()?,"name":name,"version":version,
                    "origin":"native","source_revision":commit,"project_digest":build.digest,"project_artifact_digest":tree_hash(&dir)?});
                let companion = build.release.join("adapters").join(native::HERMES_MCP);
                if h == "hermes" && companion.try_exists()? {
                    dist["project_companion_digest"] = json!(tree_hash(&companion)?);
                }
                offered.push(h);
                builds.push(dist);
            }
            ensure!(
                !offered.is_empty(),
                "The .mp contains no installable harness variants; build the project in Mukade first"
            );
            let mut metadata = json!({"resolved_source":build.release,"upstream_revision":commit,
                "upstream_version":if local {&build.version} else {&version},"selection":"direct",
                "last_checked":event("resolve","complete","")["time"],"distributions":builds,
                "resolved_project":{"path":file,"digest":build.digest,"version":build.version,"harnesses":offered}});
            if pinned && !local {
                metadata["pin_lock"] = json!({"source":address,"version":plugin["pinned_version"],"selection":null,"commit":revision});
            }
            if preview {
                return Ok(json!({"plugins":[],"harnesses":offered,"resolved":metadata}));
            }
            return resolved(plugin, &address, metadata);
        }
        ensure!(
            plugin["resolved_project"].is_null(),
            "The .mp source disappeared. Choose the plugin source again."
        );
    }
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
        // Earlier registries already recorded a successful direct resolution.
        None if plugin["selection"] == "direct" || plugin["resolved_source"].is_string() => None,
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

    let mut external = std::collections::BTreeMap::new();
    if let Some(name) = selected {
        for entry in entries
            .iter_mut()
            .filter(|e| e.name == name && e.folder.is_none())
        {
            if let Some(upstream) = github_entry(&entry.metadata["source"])? {
                let url = str_field(&upstream, "source")?;
                let key = format!("{}:{url}", entry.harness);
                let child = if locked {
                    Some(
                        lock["external"][&key]
                            .as_str()
                            .context("Pinned plugin source changed. Select a new pin.")?
                            .to_owned(),
                    )
                } else if legacy_pin {
                    Some(previous_commit(url, plugin)?)
                } else {
                    None
                };
                let (folder, commit, _) =
                    checkout(checkouts, root, &upstream, url, child.as_deref())?;
                entry.folder = Some(folder.canonicalize()?);
                external.insert(key, commit);
            }
        }
    }
    let mut pin_lock = json!({"source":address, "version":plugin["pinned_version"],
        "selection":selected, "external":external});
    if version != "local" {
        pin_lock["commit"] = json!(revision);
    }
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
    // A listing can own a parent folder of another listing. Never borrow a
    // nested package from the latter, even if it is the only adapter found.
    let excluded: Vec<&Path> = entries
        .iter()
        .filter(|entry| Some(entry.name.as_str()) != selected)
        .filter_map(|entry| entry.folder.as_deref())
        .filter(|other| !roots.iter().any(|base| base.starts_with(other)))
        .collect();
    let mut builds = vec![];
    let mut nested_package = None;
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
            variant(h, folder, &excluded)?.or_else(|| {
                (h == "claude-code" && !folder.join(".claude-plugin/plugin.json").exists())
                    .then(|| folder.clone())
            })
        } else {
            let mut candidates = BTreeSet::new();
            for folder in &roots {
                if let Some(dir) = variant(h, folder, &excluded)? {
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
                        !excluded.iter().any(|other| dir.starts_with(other))
                            && (dir != &source.as_path() || is_native_root(h, dir).unwrap_or(false))
                            && native::identity(h, dir)
                                .is_ok_and(|(name, _)| Some(name.as_str()) == selected)
                    })
                    .map(Path::to_path_buf)
            } else {
                found
            }
        };
        let Some(dir) = dir else { continue };
        // The same boundary applies to the actual files installed from a
        // parent package, including when a sibling contains unsupported links.
        let mut omitted: BTreeSet<PathBuf> = excluded
            .iter()
            .filter(|path| path.starts_with(&dir))
            .map(|path| path.to_path_buf())
            .collect();
        if dir == source {
            for harness in ["claude-code", "codex"] {
                omitted.insert(source.join(native::marketplace(harness).unwrap()));
            }
        }
        let omitted: Vec<_> = omitted.into_iter().collect();
        let digest = tree_hash_except(&dir, &omitted)?;
        let (name, build_version) = identity_in(
            h,
            &dir,
            entry.map(|e| &e.metadata),
            if version == "local" {
                &digest
            } else {
                &revision
            },
        )?;
        ensure!(
            !names.contains(&name)
                || selected == Some(name.as_str())
                || (selected.is_none() && dir == source),
            "The {h} build belongs to another listed plugin, {name}"
        );
        if let Some(previous) = plugin["distributions"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|d| d["origin"] == "native" && d["harness"] == h)
        {
            ensure!(
                previous["name"].as_str().is_none_or(|old| old == name),
                "The {h} build changed identity to {name}. Choose the plugin again."
            );
        }
        if selected.is_none() {
            // Different package names can be valid variants under one adapter
            // folder. Two different package folders require an explicit choice.
            let package = dir
                .parent()
                .filter(|p| p.ends_with("adapters"))
                .and_then(Path::parent)
                .filter(|p| p.starts_with(&source))
                .unwrap_or(&dir);
            ensure!(
                nested_package
                    .as_deref()
                    .is_none_or(|old: &Path| old == package),
                "Multiple plugin folders. Choose one plugin folder or append #folder to the repository URL."
            );
            nested_package = Some(package.to_owned());
        }
        builds.push(
            json!({"harness":h,"path":dir,"name":name,"version":build_version,
            "origin":"native","source_digest":digest,"excluded":omitted}),
        );
    }
    let portable = if let Some(writer) = writer
        && builds.len() < native::HARNESSES.len()
    {
        let fallback = if roots.len() == 1 {
            roots.first().map(|p| p.as_path())
        } else {
            None
        };
        crate::service::native_projects::complete_variants(
            root,
            settings,
            plugin,
            writer,
            fallback,
            &excluded,
            &mut builds,
        )?
    } else {
        Value::Null
    };
    ensure!(
        !builds.is_empty(),
        "No supported plugin manifest found in this source."
    );
    let revision = if version == "local" {
        hash(&json!([selected, builds, external]))
    } else if external.is_empty() {
        revision
    } else {
        hash(&json!([revision, external]))
    };
    for build in &mut builds {
        if build["origin"] == "native" {
            build["source_revision"] = json!(revision);
        }
    }
    let mut metadata = json!({
        "resolved_source":source, "upstream_revision":revision, "upstream_version":version,
        "last_checked":event("resolve", "complete", "")["time"], "distributions":builds
    });
    if !portable.is_null() || plugin.get("portable").is_some() {
        metadata["portable"] = portable;
    }
    metadata["selection"] = json!(if selected.is_some() {
        "store"
    } else {
        "direct"
    });
    if pinned {
        metadata["pin_lock"] = pin_lock;
    }
    if let Some(name) = selected {
        metadata["store_plugin"] = json!(name);
    }
    if preview {
        let harnesses: Vec<_> = builds.iter().map(|d| &d["harness"]).collect();
        return Ok(json!({"plugins":names,"harnesses":harnesses,"resolved":metadata}));
    }
    reuse_adaptations(root, plugin, &revision, &mut metadata, None)?;
    resolved(plugin, &address, metadata)
}

// Reuse an adaptation only for the exact revision and owner instructions.
fn reuse_adaptations(
    root: &Path,
    plugin: &Value,
    revision: &str,
    metadata: &mut Value,
    reserved: Option<&str>,
) -> Result<()> {
    if let Some(previous) = plugin["distributions"].as_array() {
        let custom = crate::instructions::read(root, plugin)?;
        let current = metadata["distributions"]
            .as_array_mut()
            .context("distributions")?;
        for d in previous.iter().filter(|d| {
            is_adapted(d)
                && reserved.is_none_or(|h| d["harness"] != h)
                && d["source_revision"] == revision
                && crate::instructions::distribution_matches(&custom, d)
        }) {
            current.retain(|other| other["harness"] != d["harness"]);
            current.push(d.clone());
        }
    }
    Ok(())
}
fn resolved(plugin: &Value, address: &str, metadata: Value) -> Result<Value> {
    let mut next = plugin.clone();
    let pinned = plugin["policy"] == "pinned";
    next.as_object_mut()
        .context("Expected plugin")?
        .remove("project_source_error");
    next["source"] = json!(address);
    if !pinned {
        next.as_object_mut()
            .context("Expected plugin")?
            .remove("pin_lock");
    }
    next.as_object_mut()
        .context("Expected plugin")?
        .extend(metadata.as_object().unwrap().clone());
    next.as_object_mut()
        .context("Expected plugin")?
        .remove("source_error");
    Ok(next)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_check_sees_one_store_revision_and_the_next_refreshes_it() -> Result<()> {
        let home = tempfile::tempdir()?;
        let source = home.path().join("store");
        let data = home.path().join("data");
        fs::create_dir_all(source.join("one"))?;
        fs::create_dir_all(source.join("two"))?;
        git(&["init", "-q"], Some(&source))?;
        let publish = |version: &str| -> Result<()> {
            for folder in ["one", "two"] {
                fs::write(source.join(folder).join("version"), version)?;
            }
            git(&["add", "."], Some(&source))?;
            git(
                &[
                    "-c",
                    "user.name=QA",
                    "-c",
                    "user.email=qa@localhost",
                    "-c",
                    "commit.gpgsign=false",
                    "commit",
                    "-qm",
                    version,
                ],
                Some(&source),
            )?;
            Ok(())
        };
        let base = url::Url::from_file_path(&source).unwrap();
        let one = format!("{base}#one");
        let two = format!("{base}#two");
        let head = json!({"policy":"head"});
        let mut scan = Checkouts::default();
        publish("1")?;
        let (_, first, _) = checkout(&mut scan, &data, &head, &one, None)?;
        publish("2")?;
        let (second_folder, same, _) = checkout(&mut scan, &data, &head, &two, None)?;
        assert_eq!(same, first);
        assert_eq!(fs::read_to_string(second_folder.join("version"))?, "1");
        assert!(checkout(&mut scan, &data, &head, &format!("{base}#missing"), None).is_err());
        let mut fresh = Checkouts::default();
        let (updated, latest, _) = checkout(&mut fresh, &data, &head, &two, None)?;
        assert_ne!(latest, first);
        assert_eq!(fs::read_to_string(updated.join("version"))?, "2");
        let pinned = json!({"policy":"pinned","pinned_version":first});
        let (_, old, _) = checkout(&mut fresh, &data, &pinned, &two, None)?;
        assert_eq!(old, first);
        assert_eq!(fresh.fetched.len(), 1);
        assert_eq!(fresh.revisions.len(), 2);
        Ok(())
    }
}
