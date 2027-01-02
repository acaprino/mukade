//! Pinned Pi sources become one local build. Inspection never calls npm or loads the extension.
use super::{Checkouts, checkout, git, resolved, source_tool, valid_commit};
use crate::{native, storage::*};
use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha512};
use std::{
    collections::{HashMap, hash_map::Entry},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

#[cfg(test)]
mod tests;

pub(super) enum Spec<'a> {
    Npm(&'a str, &'a str),
    Git(&'a str, &'a str),
}

fn valid_part(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with(['.', '-'])
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}

fn valid_name(name: &str) -> bool {
    if let Some(scoped) = name.strip_prefix('@') {
        scoped
            .split_once('/')
            .is_some_and(|(scope, package)| valid_part(scope) && valid_part(package))
    } else {
        valid_part(name)
    }
}

pub(super) fn specifier(source: &str) -> Result<Option<Spec<'_>>> {
    if let Some(input) = source.strip_prefix("npm:") {
        let (name, version) = input
            .rsplit_once('@')
            .context("Pin the npm package to an exact version, e.g. npm:@team/package@1.2.3")?;
        ensure!(
            valid_name(name) && semver::Version::parse(version).is_ok(),
            "Expected npm:name@version or npm:@scope/name@version with an exact version"
        );
        return Ok(Some(Spec::Npm(name, version)));
    }
    if let Some(input) = source.strip_prefix("git:") {
        let (repo, commit) = input
            .rsplit_once('@')
            .context("Pin the Pi repository to a full commit")?;
        let parts: Vec<_> = repo.split('/').collect();
        ensure!(
            parts.len() == 3
                && parts[0].contains('.')
                && parts.iter().all(|p| valid_part(p))
                && valid_commit(commit),
            "Expected git:host/owner/repository@commit with a full 40-digit Git commit"
        );
        return Ok(Some(Spec::Git(repo, commit)));
    }
    Ok(None)
}

pub(crate) fn local_path(source: &str, root: &Path) -> Option<PathBuf> {
    let source = source.trim();
    if source.starts_with("npm:") || source.starts_with("git:") || source.contains("://") {
        return None;
    }
    Some(root.join(super::expand_home(source, super::home_dir().as_deref())))
}

// Pi identifies an existing Git registration by host and path across transports.
// Only specifier() decides what Mukade may download.
fn git_identity(source: &str) -> Option<(&str, &str)> {
    let source = source.trim();
    let repo = source.strip_prefix("git:").unwrap_or(source);
    let (host, path) = if let Some(scp) = repo.strip_prefix("git@") {
        scp.split_once(':')?
    } else {
        let address = match repo.split_once("://") {
            Some(("http" | "https" | "ssh" | "git", address)) => address,
            None if source.starts_with("git:") => repo.trim_start_matches('/'),
            _ => return None,
        };
        let (authority, path) = address.split_once('/')?;
        (authority.rsplit('@').next()?, path)
    };
    let path = path
        .split(['@', '#'])
        .next()?
        .trim_end_matches('/')
        .trim_end_matches(".git");
    Some((host, path))
}

pub(crate) fn matches_entry(source: &str, entry: &str) -> bool {
    fn npm_name(source: &str) -> Option<&str> {
        let spec = source.strip_prefix("npm:")?.trim();
        Some(
            spec.rsplit_once('@')
                .filter(|(name, _)| !name.is_empty())
                .map_or(spec, |(name, _)| name),
        )
    }
    if let Some(name) = npm_name(source) {
        return npm_name(entry) == Some(name);
    }
    matches!((git_identity(source), git_identity(entry)), (Some((host, path)), Some((other, repo)))
        if host.eq_ignore_ascii_case(other) && path == repo)
}

// Only an inspected distribution in the cache can carry a remote source into review.
pub(crate) fn binding(
    root: &Path,
    plugin: &Value,
    build: &Value,
    name: &str,
    digest: &str,
) -> Result<Option<Value>> {
    let address = str_field(plugin, "source")?;
    let Some(spec) = specifier(address)? else {
        return Ok(None);
    };
    ensure!(
        build["origin"] == "native"
            && build["name"] == name
            && build["source_digest"] == digest
            && build["source_revision"] == plugin["upstream_revision"]
            && plugin["resolved_source"] == build["path"],
        "Check the pinned Pi source before installing it"
    );
    let path = Path::new(str_field(build, "path")?).canonicalize()?;
    let cache = root.canonicalize()?.join("sources");
    let pin = match spec {
        Spec::Npm(package, version) => {
            ensure!(
                name == package
                    && build["version"] == version
                    && build["source_revision"] == digest
                    && path == cache.join("npm").join(digest),
                "The Pi build does not match the pinned npm release"
            );
            version
        }
        Spec::Git(repo, commit) => {
            let (url, _) = super::source_url(&format!("https://{repo}"))?;
            let parent = cache.join(hash(&json!(url.as_str())));
            ensure!(
                build["source_revision"] == commit
                    && path.parent() == Some(parent.as_path())
                    && path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .and_then(|name| name.split('-').next())
                        .is_some_and(|id| id.eq_ignore_ascii_case(commit)),
                "The Pi build does not match the pinned Git commit"
            );
            commit
        }
    };
    ensure!(
        plugin["upstream_version"] == pin,
        "Check the new Pi pin before installing it"
    );
    Ok(Some(json!({"source":address,"pin":pin,"digest":digest})))
}

pub(super) fn inspect(
    checkouts: &mut Checkouts,
    root: &Path,
    plugin: &Value,
    address: &str,
    spec: Spec<'_>,
    preview: bool,
) -> Result<Value> {
    ensure!(
        !plugin["store_plugin"].is_string(),
        "A Pi package cannot select a store entry"
    );
    let (path, reference) = match spec {
        Spec::Npm(name, version) => (npm(root, name, version, download)?, version),
        Spec::Git(repo, commit) => {
            let pinned = json!({"policy":"pinned","pinned_version":commit});
            let (path, revision, _) = checkout(
                checkouts,
                root,
                &pinned,
                &format!("https://{repo}"),
                Some(commit),
            )?;
            ensure!(
                revision.eq_ignore_ascii_case(commit),
                "Pi checkout does not match the requested commit"
            );
            // Git can materialize symlinks as plain files on Windows.
            let index = git(&["ls-files", "--stage"], Some(&path))?;
            ensure!(
                index
                    .lines()
                    .all(|line| line.starts_with("100644 ") || line.starts_with("100755 ")),
                "Pi Git packages cannot contain links or submodules"
            );
            (path, commit)
        }
    };
    ensure!(
        plugin["policy"] != "pinned" || plugin["pinned_version"] == reference,
        "The Pi source and update policy specify different pins"
    );
    let path = path.canonicalize()?;
    let digest = tree_hash(&path)?;
    let (name, version) = validate(&path)?;
    let revision = if address.starts_with("npm:") {
        digest.as_str()
    } else {
        reference
    };
    if let Some(old) = plugin["distributions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|d| d["harness"] == "pi" && d["origin"] == "native")
    {
        ensure!(
            old["name"] == name && old["source_digest"] == digest,
            "The files of a pinned Pi source changed. Review a new source."
        );
    }
    let mut metadata = json!({
        "selection":"direct","resolved_source":path,"upstream_revision":revision,"upstream_version":reference,
        "last_checked":event("resolve","complete","")["time"],
        "distributions":[{"harness":"pi","origin":"native","path":path,"name":name,"version":version,
            "source_digest":digest,"source_revision":revision}]
    });
    if preview {
        return Ok(json!({"plugins":[],"harnesses":["pi"],"resolved":metadata}));
    }
    super::reuse_adaptations(root, plugin, revision, &mut metadata, Some("pi"))?;
    resolved(plugin, address, metadata)
}

pub(crate) fn validate(path: &Path) -> Result<(String, String)> {
    let (name, version) = native::identity("pi", path)?;
    ensure!(
        valid_name(&name) && !version.is_empty(),
        "Missing Pi package name or version"
    );
    let manifest = read(&path.join("package.json"))?;
    let resources = ["extensions", "skills", "prompts", "themes"];
    ensure!(
        manifest["pi"].is_object() || resources.iter().any(|key| path.join(key).is_dir()),
        "No Pi resources in the package"
    );
    for key in resources {
        if let Some(paths) = manifest["pi"].get(key) {
            for item in paths.as_array().context("Expected Pi resource paths")? {
                let raw = item.as_str().context("Invalid Pi resource path")?;
                let item = raw.trim_start_matches(['!', '+', '-']);
                ensure!(
                    !item.is_empty()
                        && !item.contains(['\\', ':'])
                        && !item.starts_with('/')
                        && !item.split('/').any(|p| p == ".."),
                    "Pi resource paths must stay inside the package"
                );
                if !raw.starts_with(['!', '-']) && !item.contains(['*', '?', '[', '{']) {
                    ensure!(
                        path.join(item).try_exists()?,
                        "Missing Pi resource {item}. Supply a built Pi package."
                    );
                }
            }
        }
    }
    validate_dependencies(path, manifest)?;
    Ok((name, version))
}

fn validate_dependencies(path: &Path, manifest: Value) -> Result<()> {
    let mut pending = vec![(path.to_owned(), manifest)];
    let mut versions = HashMap::new();
    while let Some((folder, manifest)) = pending.pop() {
        let Some(deps) = manifest.get("dependencies") else {
            continue;
        };
        for (dep, spec) in deps.as_object().context("Invalid Pi dependencies")? {
            ensure!(valid_name(dep), "Invalid Pi dependency {dep}");
            let spec = spec
                .as_str()
                .context("Expected a dependency version")?
                .trim();
            // Node also looks for hoisted dependencies in parents, up to the package boundary.
            let found = folder
                .ancestors()
                .take_while(|dir| dir.starts_with(path))
                .filter(|dir| !dir.ends_with("node_modules"))
                .map(|dir| dir.join("node_modules").join(dep))
                .find(|dir| dir.join("package.json").is_file())
                .with_context(|| {
                    format!("Missing runtime dependency {dep}. Supply a self-contained Pi package.")
                })?;
            let actual = match versions.entry(found.clone()) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    let package = read(&found.join("package.json"))?;
                    let version = str_field(&package, "version")
                        .with_context(|| format!("Missing version for Pi dependency {dep}"))?;
                    validate_entry_points(dep, &found, &package)?;
                    let version = entry.insert(version.to_owned());
                    pending.push((found, package));
                    version
                }
            };
            // A hoisted dependency can satisfy one parent and violate another one's pin.
            let pin = spec.trim_start_matches(['=', 'v']).trim();
            if semver::Version::parse(pin).is_ok() {
                ensure!(
                    actual.as_str() == pin,
                    "Pi dependency {dep} requires {pin}, found {actual}"
                );
            }
        }
    }
    Ok(())
}

fn validate_entry_points(dep: &str, folder: &Path, package: &Value) -> Result<()> {
    if let Some(exports) = package.get("exports").filter(|v| !v.is_null()) {
        return validate_export(dep, folder, exports);
    }
    let main = match package.get("main").or_else(|| package.get("module")) {
        Some(entry) => entry.as_str().context("Expected a dependency entry path")?,
        None => "index",
    };
    let entry = dependency_path(folder, main)?;
    ensure!(
        entry.is_file()
            || ["js", "json", "node"].iter().any(|ext| {
                folder.join(format!("{main}.{ext}")).is_file()
                    || entry.join(format!("index.{ext}")).is_file()
            }),
        "Missing entry {main} for Pi dependency {dep}"
    );
    Ok(())
}

fn dependency_path(folder: &Path, target: &str) -> Result<PathBuf> {
    ensure!(
        !target.is_empty()
            && !target.contains(['\\', ':'])
            && !target.starts_with('/')
            && !target.split('/').any(|part| part == ".."),
        "Dependency entry must stay inside its package: {target}"
    );
    Ok(folder.join(target))
}

fn validate_export(dep: &str, folder: &Path, value: &Value) -> Result<()> {
    match value {
        Value::String(target) => {
            ensure!(
                target.starts_with("./") && dependency_path(folder, target)?.is_file(),
                "Missing export {target} for Pi dependency {dep}"
            );
        }
        Value::Object(entries) => {
            for (key, entry) in entries {
                if matches!(
                    key.as_str(),
                    "." | "node" | "import" | "require" | "default" | "module-sync"
                ) || (key.starts_with("./") && !key.contains('*'))
                {
                    validate_export(dep, folder, entry)?;
                }
            }
        }
        Value::Array(entries) => {
            for entry in entries {
                validate_export(dep, folder, entry)?;
            }
        }
        Value::Null => {}
        _ => anyhow::bail!("Invalid exports for Pi dependency {dep}"),
    }
    Ok(())
}

fn download(url: &str, out: &Path) -> Result<()> {
    let url = url::Url::parse(url)?;
    ensure!(
        url.scheme() == "https"
            && url.host_str() == Some("registry.npmjs.org")
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "Expected an HTTPS download from registry.npmjs.org"
    );
    let curl = source_tool(
        "curl/bin/curl.exe",
        if cfg!(windows) { "curl.exe" } else { "curl" },
    );
    let code = native::command(
        &curl,
        &[
            "-q".into(),
            "--silent".into(),
            "--show-error".into(),
            "--fail".into(),
            "--max-time".into(),
            "40".into(),
            "--max-filesize".into(),
            "33554432".into(),
            "--output".into(),
            out.to_str().context("Invalid npm download path")?.into(),
            "--write-out".into(),
            "%{http_code}".into(),
            url.into(),
        ],
        &[],
        None,
    )?;
    ensure!(code.trim() == "200", "Unexpected npm response: {code}");
    Ok(())
}

fn npm(
    root: &Path,
    name: &str,
    version: &str,
    fetch: impl Fn(&str, &Path) -> Result<()>,
) -> Result<PathBuf> {
    let cache = root.join("sources").join("npm");
    fs::create_dir_all(&cache)?;
    let staging = tempfile::tempdir_in(&cache)?;
    let info = staging.path().join("metadata.json");
    fetch(
        &format!(
            "https://registry.npmjs.org/{}/{version}",
            name.replace('/', "%2f")
        ),
        &info,
    )?;
    let metadata = read(&info)?;
    ensure!(
        metadata["name"] == name && metadata["version"] == version,
        "Registry returned a different npm package or version"
    );
    let dist = &metadata["dist"];
    let file = staging.path().join("package.tgz");
    fetch(str_field(dist, "tarball")?, &file)?;
    let mut compressed = fs::File::open(&file)?;
    let mut hash = Sha512::new();
    io::copy(&mut compressed, &mut hash)?;
    let sri = format!("sha512-{}", STANDARD.encode(hash.finalize()));
    ensure!(
        str_field(dist, "integrity")? == sri,
        "The npm archive failed its SHA-512 integrity check"
    );
    let package = staging.path().join("package");
    fs::create_dir(&package)?;
    unpack(&file, &package)?;
    let digest = tree_hash(&package)?;
    let (actual, declared) = validate(&package)?;
    ensure!(
        actual == name && declared == version,
        "The npm manifest does not match the requested name and version"
    );
    let path = cache.join(&digest);
    if path.try_exists()? {
        ensure!(
            tree_hash(&path)? == digest,
            "The cached npm package changed"
        );
    } else {
        fs::rename(package, &path)?;
    }
    Ok(path)
}

fn unpack(file: &Path, root: &Path) -> Result<()> {
    let stream = flate2::read::GzDecoder::new(fs::File::open(file)?);
    let mut archive = tar::Archive::new(stream.take(128 * 1024 * 1024));
    let mut total = 0_u64;
    for (index, entry) in archive.entries()?.enumerate() {
        let mut entry = entry?;
        let kind = entry.header().entry_type();
        ensure!(
            kind.is_file() || kind.is_dir(),
            "Links and special files are not allowed in Pi packages"
        );
        total = total
            .checked_add(entry.size())
            .context("Invalid Pi archive size")?;
        ensure!(
            index < 10000 && total <= 128 * 1024 * 1024,
            "Pi archive exceeds extraction limits"
        );
        let bytes = entry.path_bytes();
        let name = std::str::from_utf8(&bytes)?.trim_end_matches('/');
        if name == "package" && kind.is_dir() {
            continue;
        }
        let relative = name
            .strip_prefix("package/")
            .context("Expected npm package directory")?;
        ensure!(
            relative.split('/').all(|part| !part.is_empty()
                && !part.ends_with(['.', ' '])
                && !part.contains(['\\', ':'])
                && !part.eq_ignore_ascii_case(".git")),
            "Unsafe path in npm archive"
        );
        let path = root.join(relative);
        if kind.is_dir() {
            fs::create_dir_all(path)?;
        } else {
            fs::create_dir_all(path.parent().context("Invalid npm archive path")?)?;
            let mut out = fs::File::create_new(path)?;
            let written = io::copy(&mut entry, &mut out)?;
            ensure!(written == entry.size(), "Incomplete file in npm archive");
        }
    }
    Ok(())
}
