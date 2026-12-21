//! Pure version metadata, verified pins, and offline feed parsers for `vago versions` and
//! `vago list --check-updates`.
//!
//! `vago-core` performs no network I/O itself: the CLI fetches raw JSON bytes from the
//! configured upstream source and hands them to the parsers here.

use crate::catalog;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Schema identifier of `vago versions <harness> --json`.
pub const VERSIONS_SCHEMA: &str = "vago.versions/1";

/// Upstream feed kind used by `vago versions` and `vago list --check-updates`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedKind {
    NpmRegistry,
    /// npm's `dist-tags` of a package: its latest version only, in a few bytes.
    NpmDistTags,
    GithubTags,
    AntigravityManifest,
}

/// Static upstream feed descriptor and last verified version from `docs/vago/superpowers/specs/2026-12-08-vago-harness-facts.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionSource {
    pub harness: &'static str,
    pub kind: FeedKind,
    pub url: String,
    pub verified_version: Option<&'static str>,
}

/// Machine-readable report returned by `vago versions <harness> --json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionsReport {
    pub schema: String,
    pub harness: String,
    pub display: String,
    pub source_url: String,
    pub verified_version: Option<String>,
    pub latest: Option<String>,
    pub versions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl VersionsReport {
    /// Serialize this report to formatted JSON.
    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}

/// Return the upstream version feed URL and last verified version for `harness` on `platform`.
#[must_use]
pub fn source_for(harness: &str, platform: &str) -> Option<VersionSource> {
    let entry = catalog::entry(harness)?;
    if let Some(pkg) = entry.npm_package.as_deref() {
        let verified = match harness {
            "claude_code" => Some("2.1.332"),
            "codex" => Some("0.172.0"),
            "opencode" => Some("2.4.2"),
            "pi" => Some("1.7.0"),
            "deepseek_harness" => Some("0.2.2-rc.5"),
            _ => None,
        };
        return Some(VersionSource {
            harness: static_harness_id(harness)?,
            kind: FeedKind::NpmRegistry,
            url: format!("https://registry.npmjs.org/{pkg}"),
            verified_version: verified,
        });
    }
    match harness {
        "hermes" => Some(VersionSource {
            harness: "hermes",
            kind: FeedKind::GithubTags,
            // Every tag starting with `v`: `/tags` gives one page in no useful order, and Hermes's
            // hundreds of rc, canary and date tags hid the releases from it.
            url: "https://api.github.com/repos/NousResearch/hermes-agent/git/matching-refs/tags/v?per_page=100"
                .to_string(),
            verified_version: Some("0.23.5"),
        }),
        "antigravity" => {
            let manifest_platform = match platform {
                "windows" => "windows_amd64",
                "macos" => "darwin_arm64",
                _ => "linux_amd64",
            };
            Some(VersionSource {
                harness: "antigravity",
                kind: FeedKind::AntigravityManifest,
                url: format!(
                    "https://antigravity-cli-auto-updater-974169037036.us-central1.run.app/manifests/{manifest_platform}.json"
                ),
                verified_version: Some("1.5.19"),
            })
        }
        _ => None,
    }
}

/// The feed that answers the latest version of `harness`, for `vago list --check-updates`: npm's
/// `dist-tags` (kilobytes, where a whole package document, Codex's, is megabytes), else the same
/// feed as [`source_for`].
#[must_use]
pub fn latest_source_for(harness: &str, platform: &str) -> Option<VersionSource> {
    let mut source = source_for(harness, platform)?;
    if source.kind == FeedKind::NpmRegistry {
        let pkg = catalog::entry(harness)?.npm_package.as_deref()?;
        source.kind = FeedKind::NpmDistTags;
        source.url = format!("https://registry.npmjs.org/-/package/{pkg}/dist-tags");
    }
    Some(source)
}

fn static_harness_id(id: &str) -> Option<&'static str> {
    catalog::HARNESS_IDS
        .iter()
        .copied()
        .find(|&known| known == id)
}

/// Parse an npm registry package document (`dist-tags.latest` and recent versions).
pub fn parse_npm_registry(
    json: &str,
    max_versions: usize,
) -> Result<(Option<String>, Vec<String>), String> {
    let doc: serde_json::Value =
        serde_json::from_str(json).map_err(|err| format!("invalid npm registry JSON: {err}"))?;
    let latest = doc
        .get("dist-tags")
        .and_then(|tags| tags.get("latest"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);

    let mut versions: Vec<String> = doc
        .get("versions")
        .and_then(serde_json::Value::as_object)
        .map(|map| {
            map.keys()
                .filter(|ver| !is_platform_build(ver))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    if versions.is_empty()
        && let Some(ref l) = latest
    {
        versions.push(l.clone());
    }
    // Order newest first by numeric semver components (with `dist-tags.latest` promoted to front).
    versions.sort_by(|a, b| compare_versions_desc(a, b, latest.as_deref()));
    versions.truncate(max_versions);
    Ok((latest, versions))
}

fn compare_versions_desc(a: &str, b: &str, latest: Option<&str>) -> std::cmp::Ordering {
    if latest == Some(a) && latest != Some(b) {
        return std::cmp::Ordering::Less;
    }
    if latest == Some(b) && latest != Some(a) {
        return std::cmp::Ordering::Greater;
    }
    let ka = semver_sort_key(a);
    let kb = semver_sort_key(b);
    kb.cmp(&ka).then_with(|| b.cmp(a))
}

/// A pre-release identifier, ordered as semver orders them: numbers by value, below words.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum PreId {
    Num(u64),
    Text(String),
}

fn semver_sort_key(ver: &str) -> (u64, u64, u64, bool, Vec<PreId>) {
    let trimmed = ver.strip_prefix('v').unwrap_or(ver);
    let (core, pre) = match trimmed.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (trimmed, None),
    };
    let mut parts = core.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let pre_ids = pre
        .unwrap_or("")
        .split('.')
        .filter(|id| !id.is_empty())
        .map(|id| {
            id.parse()
                .map_or_else(|_| PreId::Text(id.to_string()), PreId::Num)
        })
        .collect();
    // Stable releases (`pre.is_none()`) sort above pre-releases of the same core version.
    (major, minor, patch, pre.is_none(), pre_ids)
}

/// A build of one platform published as a version of the package (`0.180.0-alpha.2-win32-x64`,
/// Codex's): not a release of its own.
fn is_platform_build(ver: &str) -> bool {
    const SYSTEMS: [&str; 3] = ["win32", "linux", "darwin"];
    const ARCHES: [&str; 2] = ["x64", "arm64"];
    let mut tail = ver.rsplit('-');
    let (Some(arch), Some(system)) = (tail.next(), tail.next()) else {
        return false;
    };
    ARCHES.contains(&arch) && SYSTEMS.contains(&system) && tail.next().is_some()
}

/// Parse npm's `dist-tags` document (`{"latest": "…", …}`) into its latest version.
pub fn parse_npm_dist_tags(json: &str) -> Result<(Option<String>, Vec<String>), String> {
    let doc: serde_json::Value =
        serde_json::from_str(json).map_err(|err| format!("invalid npm dist-tags JSON: {err}"))?;
    let latest = doc
        .get("latest")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let versions = latest.iter().cloned().collect();
    Ok((latest, versions))
}

/// Parse a GitHub `/tags` (`name`) or `git/matching-refs` (`ref`) JSON array, filtering semver tags
/// `v<major>.<minor>.<patch>`, ignoring date tags such as `v2026.9.24`, newest first. A feed with no
/// such tag is an error: an empty answer must not read as "up to date".
pub fn parse_github_semver_tags(
    json: &str,
    max_versions: usize,
) -> Result<(Option<String>, Vec<String>), String> {
    let items: Vec<serde_json::Value> =
        serde_json::from_str(json).map_err(|err| format!("invalid GitHub tags JSON: {err}"))?;
    let mut unique = BTreeSet::new();
    let mut versions = Vec::new();
    for item in items {
        let name = item
            .get("name")
            .and_then(serde_json::Value::as_str)
            .or_else(|| {
                item.get("ref")
                    .and_then(serde_json::Value::as_str)
                    .and_then(|r| r.strip_prefix("refs/tags/"))
            });
        let Some(name) = name else {
            continue;
        };
        if let Some(ver) = strip_semver_tag(name)
            && unique.insert(ver.clone())
        {
            versions.push(ver);
        }
    }
    if versions.is_empty() {
        return Err("the feed holds no release tag (v<major>.<minor>.<patch>)".to_string());
    }
    versions.sort_by(|a, b| compare_versions_desc(a, b, None));
    versions.truncate(max_versions);
    let latest = versions.first().cloned();
    Ok((latest, versions))
}

/// Parse an Antigravity CLI updater manifest JSON (`{"version": "1.5.26", ...}`).
pub fn parse_antigravity_manifest(json: &str) -> Result<(Option<String>, Vec<String>), String> {
    let doc: serde_json::Value =
        serde_json::from_str(json).map_err(|err| format!("invalid manifest JSON: {err}"))?;
    let latest = doc
        .get("version")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let versions = latest.iter().cloned().collect();
    Ok((latest, versions))
}

/// Parse raw feed JSON according to `kind`.
pub fn parse_feed(
    kind: FeedKind,
    json: &str,
    max_versions: usize,
) -> Result<(Option<String>, Vec<String>), String> {
    match kind {
        FeedKind::NpmRegistry => parse_npm_registry(json, max_versions),
        FeedKind::NpmDistTags => parse_npm_dist_tags(json),
        FeedKind::GithubTags => parse_github_semver_tags(json, max_versions),
        FeedKind::AntigravityManifest => parse_antigravity_manifest(json),
    }
}

fn strip_semver_tag(tag: &str) -> Option<String> {
    let body = tag.strip_prefix('v')?;
    let mut parts = body.split('.');
    let major = parts.next()?;
    let minor = parts.next()?;
    let patch = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    // Exclude 4-digit calendar year tags such as `v2026.9.24`.
    if major.len() > 3 || major.is_empty() || minor.is_empty() || patch.is_empty() {
        return None;
    }
    if [major, minor, patch]
        .iter()
        .all(|p| p.bytes().all(|b| b.is_ascii_digit()))
    {
        Some(body.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_exists_for_all_seven_harnesses() {
        for id in catalog::HARNESS_IDS {
            let src = source_for(id, "windows").expect("feed for harness");
            assert_eq!(src.harness, *id);
            assert!(src.url.starts_with("https://"));
            assert!(src.verified_version.is_some());
        }
        assert!(source_for("unknown_harness", "linux").is_none());
    }

    #[test]
    fn parses_npm_github_and_antigravity_feeds_offline() {
        let npm = r#"{"dist-tags":{"latest":"2.1.10"},"versions":{"2.1.2":{},"2.1.9":{},"2.1.10":{},"2.1.10-rc.1":{}}}"#;
        let (latest, list) = parse_npm_registry(npm, 3).unwrap();
        assert_eq!(latest.as_deref(), Some("2.1.10"));
        assert_eq!(list, vec!["2.1.10", "2.1.10-rc.1", "2.1.9"]);

        // Pre-release numbers compare by value; platform builds are not versions of their own.
        let npm = r#"{"dist-tags":{"latest":"0.9.0"},"versions":{"1.0.0-rc.9":{},"1.0.0-rc.10":{},"1.0.0-rc.10-win32-x64":{},"1.0.0-rc.10-linux-arm64":{},"1.0.0-rc.beta":{}}}"#;
        let (_, list) = parse_npm_registry(npm, 10).unwrap();
        assert_eq!(list, vec!["1.0.0-rc.beta", "1.0.0-rc.10", "1.0.0-rc.9"]);
        let (latest, list) = parse_feed(
            FeedKind::NpmDistTags,
            r#"{"latest":"2.1.348","next":"2.1.349"}"#,
            1,
        )
        .unwrap();
        assert_eq!(latest.as_deref(), Some("2.1.348"));
        assert_eq!(list, vec!["2.1.348"]);
        let latest_feed = latest_source_for("codex", "linux").unwrap();
        assert_eq!(latest_feed.kind, FeedKind::NpmDistTags);
        assert_eq!(
            latest_feed.url,
            "https://registry.npmjs.org/-/package/@openai/codex/dist-tags"
        );
        assert_eq!(
            latest_source_for("hermes", "linux"),
            source_for("hermes", "linux")
        );

        let gh =
            r#"[{"name":"v2026.9.24"},{"name":"v0.23.5"},{"name":"v0.23.4"},{"name":"notes"}]"#;
        let (latest, list) = parse_github_semver_tags(gh, 10).unwrap();
        assert_eq!(latest.as_deref(), Some("0.23.5"));
        assert_eq!(list, vec!["0.23.5", "0.23.4"]);

        // matching-refs, in name order: the newest release is found, not the first one listed.
        let refs = r#"[{"ref":"refs/tags/v0.10.0"},{"ref":"refs/tags/v0.9.0"},{"ref":"refs/tags/v1.0.4"},{"ref":"refs/tags/v2026.9.7"}]"#;
        let (latest, list) = parse_github_semver_tags(refs, 2).unwrap();
        assert_eq!(latest.as_deref(), Some("1.0.4"));
        assert_eq!(list, vec!["1.0.4", "0.10.0"]);
        assert!(parse_github_semver_tags(r#"[{"ref":"refs/tags/v2026.9.7"}]"#, 10).is_err());

        let agy = r#"{"version":"1.5.26","url":"https://example.invalid/agy.exe"}"#;
        let (latest, list) = parse_antigravity_manifest(agy).unwrap();
        assert_eq!(latest.as_deref(), Some("1.5.26"));
        assert_eq!(list, vec!["1.5.26"]);
    }
}
