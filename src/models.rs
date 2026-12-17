//! The models a harness can answer with (design
//! `docs/superpowers/specs/2026-12-08-ask-and-models-design.md`).
//!
//! Asked of the harness's own binary wherever it has a command that prints them: Codex's
//! `debug models`, OpenCode's `models`, Pi's `--list-models`. Those list what the harness's own
//! catalog and credentials make usable, which is what [`crate::ask`] can be asked to use. A
//! harness with no such command but a documented set of names (Claude Code's aliases) answers from
//! mukade's catalog, and says so. The others are refused with the reason.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde::Serialize;

use crate::ask::{AskError, ErrorKind};
use crate::model::HarnessId;
use crate::roots::StoreRoots;

/// How long a harness may take to list its models: some refresh their catalog first.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);

/// One model a harness can be asked to use.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ModelInfo {
    /// The value to pass as `mukade ask --model`: `provider/id` where the harness names models
    /// with their provider (OpenCode, Pi), else the id.
    pub spec: String,
    /// The model's id within its provider.
    pub id: String,
    pub provider: Option<String>,
    /// The display name the harness gives it.
    pub name: Option<String>,
    pub description: Option<String>,
    /// The reasoning efforts or thinking levels the harness offers for it; empty when it names
    /// none (the key is always there, like every other field).
    pub efforts: Vec<String>,
    pub default_effort: Option<String>,
    pub context_window: Option<u64>,
    pub max_output_tokens: Option<u64>,
    /// Whether it reasons (thinks) before answering, when the harness says.
    pub reasoning: Option<bool>,
    /// Whether it takes images, when the harness says.
    pub images: Option<bool>,
    /// A name that stands for whichever model the harness maps it to (Claude Code's `sonnet`).
    pub alias: bool,
    /// Listed by the harness, but not offered in its own picker.
    pub hidden: bool,
}

impl ModelInfo {
    /// A model known by its id alone.
    pub fn named(id: &str) -> Self {
        ModelInfo {
            spec: id.into(),
            id: id.into(),
            ..ModelInfo::default()
        }
    }

    /// A model a harness names `provider/id`.
    pub fn of_provider(provider: &str, id: &str) -> Self {
        ModelInfo {
            spec: format!("{provider}/{id}"),
            id: id.into(),
            provider: Some(provider.into()),
            ..ModelInfo::default()
        }
    }
}

/// Where a list of models came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelSource {
    /// The harness's own command printed it.
    Harness,
    /// mukade's catalog: the harness has no command that lists models.
    Catalog,
    /// A remote API endpoint's model listing.
    Endpoint,
    /// A snapshot of the public chat catalog.
    ModelsDev,
}

impl ModelSource {
    pub fn as_str(self) -> &'static str {
        match self {
            ModelSource::Harness => "harness",
            ModelSource::Catalog => "catalog",
            ModelSource::Endpoint => "endpoint",
            ModelSource::ModelsDev => "models_dev",
        }
    }
}

/// How an adapter lists its harness's models.
pub enum Listing {
    /// Run the harness: these arguments after its program, and these with `offline`.
    Command {
        args: Vec<String>,
        /// Arguments added when the caller asks for no network.
        offline_args: Vec<String>,
        /// Variables set when the caller asks for no network.
        offline_env: Vec<(String, String)>,
        /// What a reader of the list should know.
        note: Option<String>,
    },
    /// The names mukade's catalog holds.
    Catalog {
        models: Vec<ModelInfo>,
        note: String,
    },
    /// The harness has no way to list them: why.
    Unsupported(String),
}

/// What the caller asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelsOpts {
    /// No network: the harness answers from the catalog it has (Codex's bundled one, Pi offline,
    /// OpenCode without fetching models.dev).
    pub offline: bool,
    pub timeout: Duration,
    /// The harness's executable (`crate::exe` resolves the default).
    pub exe: Option<String>,
}

impl Default for ModelsOpts {
    fn default() -> Self {
        ModelsOpts {
            offline: false,
            timeout: DEFAULT_TIMEOUT,
            exe: None,
        }
    }
}

/// The models of one harness.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModelList {
    pub harness: HarnessId,
    pub harness_version: Option<String>,
    pub source: ModelSource,
    /// The command that printed the list, for a list the harness printed.
    pub command: Option<Vec<String>>,
    pub models: Vec<ModelInfo>,
    pub note: Option<String>,
}

/// How `harness` lists its models, without running anything: `None` when it cannot.
pub fn source(harness: HarnessId) -> Option<ModelSource> {
    match crate::harnesses::get(harness).models() {
        Listing::Command { .. } => Some(ModelSource::Harness),
        Listing::Catalog { .. } => Some(ModelSource::Catalog),
        Listing::Unsupported(_) => None,
    }
}

/// The models `harness` can answer with: asked of its own binary, or from mukade's catalog when
/// it has no command for it. `roots` points the harness at its store and configuration.
pub fn list_models(
    harness: HarnessId,
    roots: &StoreRoots,
    opts: &ModelsOpts,
) -> Result<ModelList, AskError> {
    let adapter = crate::harnesses::get(harness);
    match adapter.models() {
        Listing::Unsupported(why) => Err(AskError::unsupported(why)),
        Listing::Catalog { models, note } => {
            let program = crate::exe::resolve(harness, opts.exe.as_deref());
            Ok(ModelList {
                harness,
                harness_version: found(&program)
                    .then(|| crate::exe::version_of(&program))
                    .flatten(),
                source: ModelSource::Catalog,
                command: None,
                models,
                note: Some(note),
            })
        }
        Listing::Command {
            mut args,
            offline_args,
            offline_env,
            note,
        } => {
            let program = crate::exe::resolve(harness, opts.exe.as_deref());
            if opts.offline {
                args.extend(offline_args);
            }
            let mut process = Command::new(crate::exe::spawnable(&program));
            process.args(&args);
            roots.apply_to(harness, &mut process);
            if opts.offline {
                process.envs(offline_env.iter().map(|(key, value)| (key, value)));
            }
            let shown = std::iter::once(program.clone())
                .chain(args.iter().cloned())
                .collect::<Vec<_>>();
            let finished = crate::exe::run_within(&mut process, opts.timeout).map_err(|error| {
                AskError::new(ErrorKind::Spawn, format!("{}: {error}", shown.join(" ")))
            })?;
            let stdout = String::from_utf8_lossy(&finished.stdout);
            let stderr = String::from_utf8_lossy(&finished.stderr);
            match finished.status {
                None => {
                    return Err(AskError::new(
                        ErrorKind::Timeout,
                        format!(
                            "{} did not finish within {}",
                            shown.join(" "),
                            crate::ask::deadline(opts.timeout)
                        ),
                    ));
                }
                Some(status) if !status.success() => {
                    return Err(AskError::new(
                        ErrorKind::Failed,
                        format!(
                            "{} exited with {status}: {}",
                            shown.join(" "),
                            crate::ask::tail(&stderr)
                        ),
                    ));
                }
                Some(_) => {}
            }
            let models = adapter.parse_models(&stdout).map_err(|reason| {
                AskError::new(ErrorKind::Answer, format!("{}: {reason}", shown.join(" ")))
            })?;
            Ok(ModelList {
                harness,
                harness_version: crate::exe::version_of(&program),
                source: ModelSource::Harness,
                command: Some(shown),
                models,
                note,
            })
        }
    }
}

/// Parse what `harness`'s model command printed, without running it.
pub fn parse_models(harness: HarnessId, stdout: &str) -> Result<Vec<ModelInfo>, String> {
    crate::harnesses::get(harness).parse_models(stdout)
}

/// What the caller asks a remote API endpoint for (`mukade models remote`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteModelsOpts {
    /// Saved endpoint profile name from `<data dir>/endpoints.json`.
    pub endpoint: Option<String>,
    /// Direct endpoint base URL (ad-hoc mode; mutually exclusive with `endpoint`).
    pub base_url: Option<String>,
    /// Wire protocol (see `mukade endpoints protocols`); defaults to `openai-chat`
    /// in ad-hoc mode, refused alongside `endpoint`.
    pub protocol: Option<String>,
    /// Environment variable holding the API key (ad-hoc mode; refused alongside `endpoint`).
    pub key_env: Option<String>,
    /// Remote endpoints require the network; `true` is refused.
    pub offline: bool,
    /// Request deadline. [`Duration::MAX`] sets none.
    pub timeout: Duration,
}

impl Default for RemoteModelsOpts {
    fn default() -> Self {
        Self {
            endpoint: None,
            base_url: None,
            protocol: None,
            key_env: None,
            offline: false,
            timeout: DEFAULT_TIMEOUT,
        }
    }
}

/// The models advertised by one remote API endpoint, in the `mukade.models/1` entry shape.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RemoteModelList {
    /// Always `"remote"`.
    pub harness: &'static str,
    pub harness_version: Option<String>,
    pub source: ModelSource,
    pub command: Option<Vec<String>>,
    /// The saved profile name when `--endpoint` was used.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    /// The wire protocol (see `mukade endpoints protocols`).
    pub protocol: String,
    /// The normalized endpoint base URL.
    pub base_url: String,
    pub models: Vec<ModelInfo>,
    pub note: Option<String>,
}

/// Query a remote API endpoint's model list asynchronously.
#[cfg(feature = "remote")]
pub async fn list_remote_models_async(
    data_dir: Option<&Path>,
    opts: &RemoteModelsOpts,
) -> Result<RemoteModelList, AskError> {
    use crate::ask::{map_chat_error, map_provider_error, resolve_remote_target_async};
    use crate::chat::remote::{profile, provider};
    if opts.offline {
        return Err(AskError::unsupported(
            "remote endpoints require the network; --offline is not supported",
        ));
    }
    if opts.timeout.is_zero() {
        return Err(AskError::invalid("the deadline is zero"));
    }
    let resolved = resolve_remote_target_async(
        data_dir,
        opts.endpoint.as_deref(),
        opts.base_url.as_deref(),
        opts.protocol.as_deref(),
        opts.key_env.as_deref(),
    )
    .await?;
    let key = profile::read_key(resolved.key_env.as_deref(), |name| std::env::var(name).ok())
        .map_err(map_chat_error)?;
    let url =
        provider::models_url(resolved.protocol, &resolved.base_url).map_err(map_provider_error)?;
    let listing = provider::list_models(
        resolved.protocol,
        &resolved.base_url,
        key.as_deref(),
        opts.timeout,
    )
    .await
    .map_err(map_provider_error)?;
    let models = listing
        .models
        .into_iter()
        .map(|entry| ModelInfo {
            spec: entry.id.clone(),
            id: entry.id,
            provider: entry.provider,
            name: entry.name,
            description: entry.description,
            context_window: entry.context_window,
            max_output_tokens: entry.max_output_tokens,
            ..ModelInfo::default()
        })
        .collect();
    let note = if listing.truncated {
        format!("models returned by {url} (list truncated by server pagination or item limit)")
    } else {
        format!("models returned by {url}")
    };
    Ok(RemoteModelList {
        harness: crate::chat::remote::HARNESS,
        harness_version: None,
        source: ModelSource::Endpoint,
        command: None,
        endpoint: resolved.endpoint_name,
        protocol: resolved.protocol.as_str().to_string(),
        base_url: resolved.base_url,
        models,
        note: Some(note),
    })
}

/// Query a remote API endpoint's model list synchronously. For async callers already
/// inside a Tokio runtime, call [`list_remote_models_async`].
#[cfg(feature = "remote")]
pub fn list_remote_models(
    data_dir: Option<&Path>,
    opts: &RemoteModelsOpts,
) -> Result<RemoteModelList, AskError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| {
            AskError::new(
                ErrorKind::Spawn,
                format!("could not start runtime: {error}"),
            )
        })?;
    runtime.block_on(list_remote_models_async(data_dir, opts))
}

#[cfg(not(feature = "remote"))]
pub fn list_remote_models(
    _data_dir: Option<&Path>,
    _opts: &RemoteModelsOpts,
) -> Result<RemoteModelList, AskError> {
    Err(AskError::unsupported(
        "this mukade was built without remote endpoints (the cargo feature remote)",
    ))
}

/// Whether `program` names an executable that exists: a path to a file, or a name on `PATH`.
fn found(program: &str) -> bool {
    let path = Path::new(program);
    if path.components().count() > 1 {
        return path.is_file();
    }
    let spawnable = crate::exe::spawnable(program);
    Path::new(&spawnable).is_file()
}

/// A size as a model table prints it (`400K`, `1.0M`, `32.8K`, `8192`), in tokens. The table
/// rounds, so the number is as exact as the table is.
pub(crate) fn table_size(text: &str) -> Option<u64> {
    let text = text.trim();
    let (number, scale) = match text.chars().last()? {
        'K' | 'k' => (&text[..text.len() - 1], 1_000.0),
        'M' | 'm' => (&text[..text.len() - 1], 1_000_000.0),
        _ => (text, 1.0),
    };
    let value: f64 = number.parse().ok()?;
    (value.is_finite() && value >= 0.0).then(|| (value * scale).round() as u64)
}

/// A yes/no column.
pub(crate) fn table_flag(text: &str) -> Option<bool> {
    match text.trim() {
        "yes" | "true" => Some(true),
        "no" | "false" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_sizes_read_as_tokens() {
        assert_eq!(table_size("400K"), Some(400_000));
        assert_eq!(table_size("1.0M"), Some(1_000_000));
        assert_eq!(table_size("32.8K"), Some(32_800));
        assert_eq!(table_size("16.4K"), Some(16_400));
        assert_eq!(table_size("8192"), Some(8192));
        assert_eq!(table_size("-"), None);
        assert_eq!(table_size(""), None);
        assert_eq!(table_size("-1K"), None);
        assert_eq!(table_size("K"), None);
    }

    #[test]
    fn table_flags_read_yes_and_no() {
        assert_eq!(table_flag("yes"), Some(true));
        assert_eq!(table_flag(" no "), Some(false));
        assert_eq!(table_flag("-"), None);
    }

    #[test]
    fn a_model_spec_carries_its_provider_where_the_harness_needs_it() {
        let named = ModelInfo::named("sonnet");
        assert_eq!((named.spec.as_str(), named.provider), ("sonnet", None));
        let routed = ModelInfo::of_provider("openrouter", "anthropic/claude-haiku-5.5");
        assert_eq!(routed.spec, "openrouter/anthropic/claude-haiku-5.5");
        assert_eq!(routed.id, "anthropic/claude-haiku-5.5");
        assert_eq!(routed.provider.as_deref(), Some("openrouter"));
    }
}
