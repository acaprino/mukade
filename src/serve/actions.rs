//! What the window does with a session besides reading it: hop it, export it, import a document,
//! resume it in a terminal. Plain functions over [`AppState`], so the tests call them without a
//! window or a process; `serve` answers requests with them.
//!
//! Every per-harness answer comes from the library (`crate::harnesses::get(..)`, `crate::dest`,
//! `crate::catalog`); nothing here branches on a harness (`tests/architecture.rs`).

use crate::dest;
use crate::exe;
use crate::handoff;
use crate::hop::{
    Compaction, HopError, HopRequest, ImportOpts, KeepFrom, ResumePrompt, SessionRef, SourceFacts,
    SummarySource, WriteDetails,
};
use crate::model::{HarnessId, ParentKind};
use crate::native_compaction::NativeBudget;
use crate::policy::ReasoningPolicy;
use crate::reader::SessionInfo;
use crate::roots::StoreRoots;
use crate::serve::error::{CmdError, CmdResult};
use crate::serve::locations::{self, Location};
use crate::serve::receipt::{self, ReceiptView};
use crate::serve::state::AppState;
use crate::summary::SummarizeOpts;
use crate::tools::Shell;
use crate::work::{Work, work_in};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The listing's title, else the id.
fn label(info: &SessionInfo) -> String {
    info.title
        .clone()
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| info.id.clone())
}

/// A listed session that can be read: refused with the listing's reason otherwise.
fn readable(state: &AppState, key: &str, id: &str) -> CmdResult<(Location, SessionInfo)> {
    let location = state.location(key)?;
    let info = state.listed_session(key, id)?;
    check_readable(&info, id)?;
    Ok((location, info))
}

fn check_readable(info: &SessionInfo, id: &str) -> CmdResult<()> {
    if let Some(why) = &info.unreadable {
        return Err(CmdError::refused(format!("{id} cannot be read: {why}")));
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Destination {
    pub key: String,
    pub label: String,
    /// The shell the destination runs for this session's folder: `posix`, `powershell`, or none
    /// known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_shell: Option<&'static str>,
    /// The model the destination's own configuration names, when it names one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct HopOptions {
    pub source_label: String,
    pub title: String,
    pub destinations: Vec<Destination>,
    pub compactions: Vec<&'static str>,
    pub subagents: Vec<String>,
    pub forks: Vec<String>,
    pub all_branches_supported: bool,
    /// The intents a summary can be asked with (the prompt folder's names), the default first.
    pub intents: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live: Option<bool>,
}

fn shell_name(shell: Shell) -> &'static str {
    match shell {
        Shell::Posix => "posix",
        Shell::PowerShell => "powershell",
    }
}

/// The titles of the listed sessions that came from `id`, subagents and forks apart.
fn children_of(sessions: &[SessionInfo], id: &str) -> (Vec<String>, Vec<String>) {
    let mut subagents = Vec::new();
    let mut forks = Vec::new();
    for info in sessions
        .iter()
        .filter(|info| info.parent.as_deref() == Some(id) && info.id != id)
    {
        match info.parent_kind {
            Some(ParentKind::Spawn { .. }) => subagents.push(label(info)),
            Some(ParentKind::Fork { .. }) => forks.push(label(info)),
            _ => {}
        }
    }
    (subagents, forks)
}

pub fn hop_options(state: &AppState, key: &str, id: &str) -> CmdResult<HopOptions> {
    let (source, info) = readable(state, key, id)?;
    let cwd = info.cwd.as_deref().map(Path::new);
    let all = state.locations();
    let destinations = locations::destinations(&all, &source)
        .into_iter()
        .map(|location| Destination {
            key: location.key(),
            label: location.label.clone(),
            default_shell: dest::shell_in(location.harness, &location.roots, cwd).map(shell_name),
            model: dest::configured_model_in(location.harness, &location.roots)
                .and_then(|(_, model)| model),
        })
        .collect();
    let (subagents, forks) = children_of(&state.listed(key).unwrap_or_default(), id);
    // Whether the reader keeps branches at all, as the library answers without reading anything.
    let all_branches_supported = crate::hop::reads_all_branches(source.harness);
    Ok(HopOptions {
        source_label: source.label,
        title: label(&info),
        destinations,
        compactions: vec!["none", "portable", "summary", "native"],
        intents: intents(),
        subagents,
        forks,
        all_branches_supported,
        live: info.live,
    })
}

/// The names of the summary intents, the default one first; only the default when the prompt
/// folder cannot be listed.
fn intents() -> Vec<String> {
    let default = crate::intent::DEFAULT_INTENT.to_string();
    let mut names: Vec<String> = crate::intent::list()
        .unwrap_or_default()
        .into_iter()
        .map(|entry| entry.name)
        .filter(|name| *name != default)
        .collect();
    names.insert(0, default);
    names
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HopArgs {
    pub source: String,
    pub id: String,
    pub dest: String,
    pub compaction: String,
    #[serde(default)]
    pub children: bool,
    #[serde(default)]
    pub all_branches: bool,
    #[serde(default)]
    pub reasoning: Option<String>,
    /// `default` (or none): the destination's own; `none`; or a shell's name.
    #[serde(default)]
    pub dest_shell: Option<String>,
    #[serde(default)]
    pub prompt: Option<String>,
    /// Summary: the intent its prompt is taken from (none: the default one).
    #[serde(default)]
    pub intent: Option<String>,
    /// Summary: the model asked (none: the session's own last model).
    #[serde(default)]
    pub summary_model: Option<String>,
    /// Summary: the last user turns that travel whole after it.
    #[serde(default)]
    pub keep_turns: Option<usize>,
    /// Native: the destination model's context window, in tokens. Required with it.
    #[serde(default)]
    pub context_window: Option<u64>,
    /// Native: the destination model's output limit, in tokens.
    #[serde(default)]
    pub max_output_tokens: Option<u64>,
    /// The destination's model and provider, instead of the ones its configuration names.
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub model_provider: Option<String>,
    /// The destination's version, instead of the one its program reports.
    #[serde(default)]
    pub dest_version: Option<String>,
    /// The folder the session is written for, a full path, instead of the source's.
    #[serde(default)]
    pub cwd: Option<String>,
    /// Write the conversation without its tool calls and results.
    #[serde(default)]
    pub without_tools: bool,
    /// `keep` (or none) or `drop`: the work of the turns the source never finished.
    #[serde(default)]
    pub interrupted: Option<String>,
}

/// A text option that was filled in.
fn given(text: &Option<String>) -> Option<String> {
    text.as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// A folder given for the destination: a full path, since `serve` has no folder of its own to
/// resolve another against.
fn folder(text: &Option<String>) -> CmdResult<Option<String>> {
    match given(text) {
        Some(dir) if !Path::new(&dir).is_absolute() => Err(CmdError::refused(format!(
            "the folder {dir} is not a full path"
        ))),
        dir => Ok(dir),
    }
}

/// What the person states about the destination over what Mukade reads from it: its model, its
/// provider and its version (the command line's `--model`, `--model-provider`, `--dest-version`).
fn stated(
    write: &mut WriteDetails,
    model: &Option<String>,
    provider: &Option<String>,
    version: &Option<String>,
) {
    if let Some(model) = given(model) {
        write.model = Some(model);
    }
    if let Some(provider) = given(provider) {
        write.model_provider = Some(provider);
    }
    if let Some(version) = given(version) {
        write.dest_version = Some(version);
    }
}

fn compaction(args: &HopArgs) -> CmdResult<Compaction> {
    Ok(match args.compaction.as_str() {
        "none" => Compaction::None,
        "portable" => Compaction::Portable {
            summary: SummarySource::SourceRecord,
            keep_from: KeepFrom::SourceBoundary,
        },
        "summary" => {
            let prompt = crate::intent::resolve(given(&args.intent).as_deref())
                .map_err(CmdError::refused)?;
            Compaction::Portable {
                summary: SummarySource::SourceModel(SummarizeOpts {
                    model: given(&args.summary_model),
                    intent: Some(prompt.name),
                    prompt: Some(prompt.text),
                    ..SummarizeOpts::default()
                }),
                keep_from: KeepFrom::LastTurns(args.keep_turns.unwrap_or(0)),
            }
        }
        // The caller states the window: Mukade never reads another product's catalog.
        "native" => match args.context_window {
            Some(context) if context > 0 => Compaction::Native(NativeBudget {
                context,
                max_output_tokens: args.max_output_tokens,
                text_token_factor: None,
            }),
            _ => {
                return Err(CmdError::refused(
                    "native compaction needs the destination model's context window, in tokens",
                ));
            }
        },
        other => {
            return Err(CmdError::refused(format!(
                "unknown compaction {other} (none, portable, summary, native)"
            )));
        }
    })
}

fn interrupted(name: Option<&str>) -> CmdResult<crate::writer::Interrupted> {
    Ok(match name {
        None | Some("keep") => crate::writer::Interrupted::Keep,
        Some("drop") => crate::writer::Interrupted::Drop,
        Some(other) => {
            return Err(CmdError::refused(format!(
                "unknown interrupted {other} (keep, drop)"
            )));
        }
    })
}

fn reasoning(name: Option<&str>) -> CmdResult<ReasoningPolicy> {
    Ok(match name {
        None | Some("drop_foreign") => ReasoningPolicy::DropForeign,
        Some("as_text") => ReasoningPolicy::AsText,
        Some("drop") => ReasoningPolicy::Drop,
        Some(other) => {
            return Err(CmdError::refused(format!(
                "unknown reasoning {other} (drop_foreign, as_text, drop)"
            )));
        }
    })
}

/// What a write into `dest` needs from the destination itself: its executable and version, its
/// protocol, the model its own configuration names, the shell it runs and the tools it offers in
/// `cwd`, and the project of `cwd` where the destination keeps one.
fn write_details_for(dest: &Location, cwd: Option<&str>) -> WriteDetails {
    let exe = dest.engine();
    let configured = dest::configured_model_in(dest.harness, &dest.roots);
    let project = cwd.map(Path::new);
    let project_id = cwd.and_then(|cwd| {
        crate::harnesses::get(dest.harness)
            .destination()?
            .project_id(&exe, cwd, &dest.roots, crate::cache::dir().as_deref())
            .ok()
            .flatten()
    });
    WriteDetails {
        dest_version: exe::version_of(&exe),
        dest_protocol: crate::policy::destination_protocol(dest.harness),
        dest_shell: dest::shell_in(dest.harness, &dest.roots, project),
        offered: Some(crate::tools::offered_in(dest.harness, &dest.roots, project)),
        model_provider: configured.as_ref().map(|(provider, _)| provider.clone()),
        model: configured.and_then(|(_, model)| model),
        project_id,
        exe: Some(exe),
        ..Default::default()
    }
}

/// The `mukade-data` folder (`MUKADE_DATA_DIR`, else beside the executable).
fn data_dir() -> Option<PathBuf> {
    crate::portable::data_dir()
}

/// The manifest saved under `data/manifests`, or why it was not.
fn save_manifest(
    receipt: &crate::Receipt,
    dest: &Location,
    data: Option<&Path>,
) -> Result<String, String> {
    let dir = data
        .ok_or("no mukade-data folder beside the executable")?
        .join("manifests");
    let name = format!("{}-{}.json", dest.harness.as_str(), receipt.dest_id);
    let path = dir.join(name.replace(['/', '\\'], "_"));
    std::fs::create_dir_all(&dir)
        .map_err(|error| error.to_string())
        .and_then(|()| {
            crate::portable::atomic_replace(&path, |file| {
                Ok(serde_json::to_writer_pretty(file, &receipt.manifest)?)
            })
            .map_err(|error| format!("{error:#}"))
        })
        .map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(path.display().to_string())
}

/// A written session's receipt, or the error; a write that happened before something else broke
/// is still a receipt, with that as its warning.
fn deliver(result: Result<crate::Receipt, HopError>, dest: &Location) -> CmdResult<ReceiptView> {
    deliver_in(result, dest, data_dir().as_deref())
}

/// [`deliver`] with the data folder stated. What was written but not kept (the manifest, the
/// registry's record) is a warning of the receipt too: the window shows nothing else of it.
fn deliver_in(
    result: Result<crate::Receipt, HopError>,
    dest: &Location,
    data: Option<&Path>,
) -> CmdResult<ReceiptView> {
    let (receipt, warning) = match result {
        Ok(receipt) => (receipt, None),
        Err(HopError::ResumeFailed { reason, receipt }) => (
            *receipt,
            Some(format!("the resume prompt failed: {reason}")),
        ),
        Err(HopError::ChildWriteFailed {
            reason,
            receipt,
            uncertain,
        }) => (
            *receipt,
            Some(if uncertain {
                format!(
                    "the session was written; a subagent session may be too, check the destination for it: {reason}"
                )
            } else {
                format!("the session was written; a subagent session was not: {reason}")
            }),
        ),
        Err(error) => return Err(error.into()),
    };
    let mut warnings: Vec<String> = warning.into_iter().collect();
    let manifest = save_manifest(&receipt, dest, data)
        .map_err(|why| warnings.push(format!("the manifest was not saved: {why}")))
        .ok();
    if let Some(error) = receipt.manifest["registry"]["error"].as_str() {
        warnings.push(format!("the hop registry was not updated: {error}"));
    }
    let warning = (!warnings.is_empty()).then(|| warnings.join("; "));
    Ok(receipt::receipt(
        &receipt,
        &dest.key(),
        dest,
        manifest,
        warning,
    ))
}

fn prompt(text: Option<&str>) -> Option<ResumePrompt> {
    text.map(str::trim)
        .filter(|text| !text.is_empty())
        .map(|text| ResumePrompt::new(text.to_string()))
}

/// F6: read the source from its own installation, compact it there, write it into the
/// destination's stores (two installations of one harness keep theirs apart). The library's
/// `hop_into` does the hop, so its refusals and its registry hold here as in the CLI.
pub fn hop(state: &AppState, args: &HopArgs) -> CmdResult<ReceiptView> {
    let (source, info) = readable(state, &args.source, &args.id)?;
    let dest = state.location(&args.dest)?;
    let compaction = compaction(args)?;
    let interrupted = interrupted(args.interrupted.as_deref())?;
    let reasoning = reasoning(args.reasoning.as_deref())?;
    let reference = SessionRef::id(source.harness, info.id.clone());
    // The destination's facts depend on the folder: the one stated, else the listing's, else the
    // session's own, read only when the window holds no copy of it.
    let cwd = match folder(&args.cwd)?.or_else(|| info.cwd.clone()) {
        Some(cwd) => Some(cwd),
        None => match state.cached_session(&args.source, &info.id) {
            Some(session) => session.meta.cwd.clone(),
            None => crate::export(&reference, &source.roots)?.meta.cwd,
        },
    };
    let mut write = write_details_for(&dest, cwd.as_deref());
    match args.dest_shell.as_deref().map(str::trim) {
        None | Some("") | Some("default") => {}
        Some(name) if name.eq_ignore_ascii_case("none") => write.dest_shell = None,
        Some(name) => {
            write.dest_shell = Some(crate::writer::plan::shell_of(name).ok_or_else(|| {
                CmdError::refused(format!(
                    "unknown shell {name} (bash, sh, zsh, dash, ksh, posix, powershell, pwsh, none)"
                ))
            })?);
        }
    }
    stated(
        &mut write,
        &args.model,
        &args.model_provider,
        &args.dest_version,
    );
    write.without_tools = args.without_tools;
    write.interrupted = interrupted;
    let request = HopRequest {
        cwd,
        compaction,
        resume: prompt(args.prompt.as_deref()),
        reasoning,
        write,
        children: args.children,
        all_branches: args.all_branches,
        ..HopRequest::new(reference, dest.harness, source.roots.clone())
    };
    deliver(crate::hop_into(&request, &dest.roots), &dest)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Exported {
    pub path: String,
    pub messages: usize,
}

/// `<harness>-<id>.json`, the id made safe for a file name.
pub fn export_name(harness: &str, id: &str) -> String {
    let id: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{harness}-{id}.json")
}

/// F7: the session's interchange document, at `to` or in `mukade-data/exports/`.
pub fn export(state: &AppState, key: &str, id: &str, to: Option<&str>) -> CmdResult<Exported> {
    let (location, info) = readable(state, key, id)?;
    let path = match to.filter(|to| !to.trim().is_empty()) {
        Some(to) => PathBuf::from(to),
        None => data_dir()
            .ok_or_else(|| CmdError::failed("no mukade-data folder beside the executable"))?
            .join("exports")
            .join(export_name(location.harness.as_str(), id)),
    };
    let source = Path::new(&info.path);
    if !info.path.is_empty() {
        crate::portable::protect_export_source(&path, source)
            .map_err(|error| CmdError::refused(error.to_string()))?;
    }
    let session = crate::serve::sessions::read(&location, id)?;
    if let Some(actual) = session
        .meta
        .source_path
        .as_deref()
        .map(Path::new)
        .filter(|p| *p != source)
    {
        crate::portable::protect_export_source(&path, actual)
            .map_err(|error| CmdError::refused(error.to_string()))?;
    }
    let doc = crate::hop::document(&session, None);
    let messages = doc
        .get("messages")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)
            .map_err(|error| CmdError::failed(format!("{}: {error}", parent.display())))?;
    }
    crate::portable::atomic_replace(&path, |file| {
        serde_json::to_writer_pretty(file, &doc)?;
        Ok(())
    })?;
    Ok(Exported {
        path: path.display().to_string(),
        messages,
    })
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportArgs {
    /// The document file.
    pub document: String,
    /// The installation it becomes a session of.
    pub into: String,
    /// Run once in the destination after the write.
    #[serde(default)]
    pub prompt: Option<String>,
    /// The folder the session is written for, a full path, instead of the document's.
    #[serde(default)]
    pub cwd: Option<String>,
    /// The destination's model, provider and version, instead of the ones Mukade reads from it.
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub model_provider: Option<String>,
    #[serde(default)]
    pub dest_version: Option<String>,
}

/// F8: a document file written into an installation as a new session.
pub fn import(state: &AppState, args: &ImportArgs) -> CmdResult<ReceiptView> {
    let dest = state.location(&args.into)?;
    crate::harnesses::destination(dest.harness)?;
    let cwd = folder(&args.cwd)?;
    let path = Path::new(args.document.trim().trim_matches('"'));
    let text = std::fs::read_to_string(path)
        .map_err(|error| CmdError::not_found(format!("{}: {error}", path.display())))?;
    let doc: Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|error| {
            CmdError::refused(format!("{}: not a JSON document: {error}", path.display()))
        })?;
    crate::hop::validate_import_document(&doc)?;
    let session = crate::hop::read_document(&doc)?;
    let cwd = cwd.or_else(|| session.meta.cwd.clone());
    let mut write = write_details_for(&dest, cwd.as_deref());
    stated(
        &mut write,
        &args.model,
        &args.model_provider,
        &args.dest_version,
    );
    let opts = ImportOpts {
        cwd,
        roots: dest.roots.clone(),
        reasoning: ReasoningPolicy::default(),
        write,
        resume: prompt(args.prompt.as_deref()),
        source_facts: SourceFacts::of(&session),
        compaction: "none".to_string(),
        summary: None,
        native_budget: None,
    };
    deliver(
        crate::import_document(dest.harness, &doc, &session, &opts),
        &dest,
    )
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Resumed {
    pub launched: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    /// The interactive command, or a suggested alternative that must not be launched on refusal.
    pub command: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
}

/// What a resume would run: the refusal and the command that continues it instead, or the
/// interactive command and its folder.
pub fn resume_plan(state: &AppState, key: &str, id: &str) -> CmdResult<(Resumed, Location)> {
    let location = state.location(key)?;
    // The receipt can resume a newly written session before the next inventory refresh.
    let info = match state.listed_session(key, id) {
        Ok(info) => info,
        Err(_) => crate::reader::for_harness(location.harness)?
            .overview(id, &location.roots)
            .map_err(crate::hop::classify_read)?,
    };
    let plan = Resumed::plan(location.harness, &location.roots, info, &location.engine())?;
    Ok((plan, location))
}

impl Resumed {
    /// The CLI and the window open the same native session, in different terminals.
    pub(crate) fn plan(
        harness: HarnessId,
        roots: &StoreRoots,
        info: SessionInfo,
        exe: &str,
    ) -> CmdResult<Self> {
        check_readable(&info, &info.id)?;
        let adapter = crate::harnesses::get(harness);
        let (refusal, command) = if let Some(why) = adapter.foreign_store(roots) {
            (Some(why), Vec::new())
        } else if let Some(why) = adapter.resume_refusal(&info) {
            (Some(why), adapter.refused_resume_command(&info, exe))
        } else {
            let argv = crate::catalog::interactive_resume(
                harness,
                exe,
                &info.id,
                Some(Path::new(&info.path)),
            );
            (None, argv)
        };
        let mut cwd = info.cwd;
        // A folder lookup must not start a separate export with a different installation.
        if refusal.is_none() && cwd.is_none() && adapter.store_read_starts().is_none() {
            cwd = crate::export(&SessionRef::id(harness, &info.id), roots)
                .ok()
                .and_then(|session| session.meta.cwd);
        }
        Ok(Self {
            launched: false,
            refusal,
            command,
            cwd,
        })
    }

    pub(crate) fn folder(&self) -> Option<&Path> {
        self.cwd
            .as_deref()
            .map(Path::new)
            .filter(|cwd| cwd.is_dir())
    }
}

/// F9: open a new terminal window running the interactive resume.
pub fn resume(state: &AppState, key: &str, id: &str) -> CmdResult<Resumed> {
    let (mut plan, location) = resume_plan(state, key, id)?;
    if plan.refusal.is_some() {
        return Ok(plan);
    }
    let env = crate::serve::terminal::store_env(|command| {
        location.roots.apply_to(location.harness, command)
    });
    crate::serve::terminal::launch(&plan.command, plan.folder(), &env).map_err(CmdError::failed)?;
    plan.launched = true;
    Ok(plan)
}

/// The folder of a session that has one: refused with the library's reason otherwise.
fn folder_of(info: &SessionInfo) -> CmdResult<PathBuf> {
    match handoff::refusal(info) {
        Some(why) => Err(CmdError::refused(why)),
        None => Ok(PathBuf::from(info.cwd.as_deref().unwrap_or_default())),
    }
}

/// The git work in a listed session's folder, read-only. Unreadable sessions are the point of
/// this, so it does not ask for a readable one.
pub fn work(state: &AppState, key: &str, id: &str) -> CmdResult<Work> {
    state.location(key)?;
    let info = state.listed_session(key, id)?;
    Ok(work_in(&folder_of(&info)?))
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct HandoffOptions {
    /// Why this session cannot be handed off; the other fields are then empty.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    /// The locations of a harness a handoff can start.
    pub destinations: Vec<Destination>,
    /// The composed note, for the person to edit.
    pub note: String,
    pub cwd: Option<String>,
}

/// The folder of the editable template, beside the executable.
fn template_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join(handoff::FOLDER))
}

/// What a handoff offers for a listed session: its destinations and the note, or why not.
pub fn handoff_options(state: &AppState, key: &str, id: &str) -> CmdResult<HandoffOptions> {
    handoff_options_in(state, key, id, template_dir().as_deref())
}

/// [`handoff_options`] with the template folder stated.
fn handoff_options_in(
    state: &AppState,
    key: &str,
    id: &str,
    templates: Option<&Path>,
) -> CmdResult<HandoffOptions> {
    let location = state.location(key)?;
    let info = state.listed_session(key, id)?;
    if let Some(why) = handoff::refusal(&info) {
        return Ok(HandoffOptions {
            refusal: Some(why),
            destinations: Vec::new(),
            note: String::new(),
            cwd: None,
        });
    }
    let folder = folder_of(&info)?;
    let note = handoff::note(
        &handoff::template(templates),
        location.harness,
        &info,
        &work_in(&folder),
    );
    let starts = handoff::destinations();
    let destinations = state
        .locations()
        .into_iter()
        .filter(|candidate| starts.contains(&candidate.harness))
        .map(|candidate| Destination {
            key: candidate.key(),
            label: candidate.label.clone(),
            default_shell: None,
            model: None,
        })
        .collect();
    Ok(HandoffOptions {
        refusal: None,
        destinations,
        note,
        cwd: Some(folder.display().to_string()),
    })
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct HandedOff {
    pub launched: bool,
    /// The command the destination's harness runs, its first prompt pointing at the note.
    pub command: Vec<String>,
    pub note_path: String,
    pub cwd: String,
}

/// What a handoff would do, after saving the note under `data`: the command and the destination
/// it runs in.
fn handoff_plan(
    state: &AppState,
    key: &str,
    id: &str,
    dest: &str,
    note: &str,
    data: Option<&Path>,
) -> CmdResult<(HandedOff, Location)> {
    let source = state.location(key)?;
    let info = state.listed_session(key, id)?;
    let folder = folder_of(&info)?;
    if !folder.is_dir() {
        return Err(CmdError::refused(format!(
            "{} does not exist",
            folder.display()
        )));
    }
    let dest = state.location(dest)?;
    if !handoff::destinations().contains(&dest.harness) {
        return Err(CmdError::refused(format!(
            "{} cannot start from a handoff note",
            dest.label
        )));
    }
    let data =
        data.ok_or_else(|| CmdError::refused("no mukade-data folder beside the executable"))?;
    let path = handoff::note_path(data, source.harness, &info.id);
    handoff::save(note, &path)
        .map_err(|error| CmdError::failed(format!("{}: {error:#}", path.display())))?;
    let prompt = handoff::first_prompt(&path);
    let command = crate::catalog::interactive_start(dest.harness, &dest.engine(), &prompt)
        .ok_or_else(|| {
            CmdError::refused(format!("{} cannot start from a handoff note", dest.label))
        })?;
    Ok((
        HandedOff {
            launched: false,
            command,
            note_path: path.display().to_string(),
            cwd: folder.display().to_string(),
        },
        dest,
    ))
}

/// Saves `note` as edited, then opens `dest`'s harness on it in a terminal, in the session's
/// folder.
pub fn handoff(
    state: &AppState,
    key: &str,
    id: &str,
    dest: &str,
    note: &str,
) -> CmdResult<HandedOff> {
    let (mut handed, dest) = handoff_plan(state, key, id, dest, note, data_dir().as_deref())?;
    let env =
        crate::serve::terminal::store_env(|command| dest.roots.apply_to(dest.harness, command));
    crate::serve::terminal::launch(&handed.command, Some(Path::new(&handed.cwd)), &env)
        .map_err(CmdError::failed)?;
    handed.launched = true;
    Ok(handed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;
    use crate::serve::testing::{CLAUDE_FIXTURE, claude_store};

    /// The state over `roots`, listed as `installations` lists it.
    fn listed(roots: StoreRoots) -> AppState {
        let state = AppState::new(roots);
        crate::serve::installations_for(&state, &[]);
        state
    }

    #[test]
    fn an_export_name_is_safe_for_a_file() {
        assert_eq!(export_name("codex", "a/b:c"), "codex-a_b_c.json");
    }

    #[test]
    fn options_name_their_choices_and_refuse_others() {
        let named = |name: &str, context_window| HopArgs {
            compaction: name.into(),
            context_window,
            ..Default::default()
        };
        assert!(matches!(
            compaction(&named("none", None)),
            Ok(Compaction::None)
        ));
        assert_eq!(
            compaction(&named("portable", None)).unwrap().name(),
            "portable"
        );
        assert_eq!(
            compaction(&named("summary", None)).unwrap().name(),
            "summary"
        );
        // Native needs the destination model's window: nobody guesses it.
        assert_eq!(
            compaction(&named("native", None)).unwrap_err().kind,
            "refused"
        );
        assert_eq!(
            compaction(&named("native", Some(200_000))).unwrap().name(),
            "native"
        );
        assert_eq!(
            compaction(&named("other", None)).unwrap_err().kind,
            "refused"
        );
        assert_eq!(
            interrupted(Some("drop")).unwrap(),
            crate::writer::Interrupted::Drop
        );
        assert!(interrupted(Some("other")).is_err());
        assert_eq!(reasoning(None).unwrap(), ReasoningPolicy::DropForeign);
        assert_eq!(reasoning(Some("as_text")).unwrap(), ReasoningPolicy::AsText);
        assert!(reasoning(Some("keep")).is_err());
    }

    #[test]
    fn children_are_split_into_subagents_and_forks() {
        let session = |id: &str, parent: Option<&str>, kind: Option<ParentKind>| SessionInfo {
            id: id.into(),
            parent: parent.map(String::from),
            parent_kind: kind,
            ..Default::default()
        };
        let sessions = [
            session("main", None, None),
            session("a", Some("main"), Some(ParentKind::spawn())),
            session("f", Some("main"), Some(ParentKind::fork())),
            session("other", Some("elsewhere"), Some(ParentKind::spawn())),
        ];
        let (subagents, forks) = children_of(&sessions, "main");
        assert_eq!(
            (subagents, forks),
            (vec!["a".to_string()], vec!["f".to_string()])
        );
    }

    #[test]
    fn the_branch_probe_answers_without_a_session() {
        let answers: Vec<bool> = crate::harnesses::all()
            .into_iter()
            .map(|harness| crate::hop::reads_all_branches(harness.id()))
            .collect();
        assert!(
            answers.iter().any(|&kept| kept),
            "some reader keeps branches"
        );
        assert!(
            answers.iter().any(|&kept| !kept),
            "some reader keeps one branch"
        );
    }

    #[test]
    fn a_listed_session_is_exported_to_the_path_asked() {
        let scratch = Scratch::new("export");
        let state = listed(claude_store(&scratch));
        let to = scratch.join("out").join("doc.json");
        let exported = export(
            &state,
            "claude_code",
            CLAUDE_FIXTURE,
            Some(to.to_str().unwrap()),
        )
        .unwrap();
        assert!(exported.messages > 0);
        assert!(to.is_file());
        assert_eq!(
            export(&state, "claude_code", "missing", None)
                .unwrap_err()
                .kind,
            "not_found"
        );
    }

    /// What was written but not kept is said in the receipt: a manifest that could not be saved,
    /// a registry record that could not be written.
    #[test]
    fn a_manifest_or_registry_that_was_not_kept_is_a_warning_of_the_receipt() {
        let scratch = Scratch::new("deliver-warnings");
        let location = locations::standard_locations(&StoreRoots::default()).remove(0);
        let written = crate::Receipt {
            dest_id: "d1".into(),
            location: "d1.jsonl".into(),
            resume_command: Vec::new(),
            manifest: serde_json::json!({"registry": {"error": "cannot read r.json"}}),
            resume_output: None,
        };
        // A file where the data folder should be: no manifest can be saved in it.
        let data = scratch.join("data");
        std::fs::write(&data, "not a folder").unwrap();
        let view = deliver_in(Ok(written.clone()), &location, Some(&data)).unwrap();
        let warning = view.warning.expect("a warning");
        assert!(warning.contains("the manifest was not saved"), "{warning}");
        assert!(warning.contains("cannot read r.json"), "{warning}");
        assert!(view.manifest_path.is_none());
        let folder = scratch.join("folder");
        let view = deliver_in(Ok(written), &location, Some(&folder)).unwrap();
        assert!(
            view.manifest_path
                .is_some_and(|path| Path::new(&path).is_file())
        );
        assert!(view.warning.is_some_and(|w| !w.contains("manifest")));
    }

    /// agy cannot be pointed at a store other than its own: a session written there is not
    /// resumed, by the receipt or from the list, with a command that would look elsewhere.
    #[test]
    fn a_session_in_a_store_its_harness_cannot_reach_is_not_resumed() {
        let scratch = Scratch::new("agy-elsewhere");
        let roots = StoreRoots {
            agy_home: Some(scratch.join("agy")),
            ..StoreRoots::default()
        };
        let state = AppState::new(roots);
        state.set_listed(
            "antigravity",
            vec![SessionInfo {
                id: "c1".into(),
                path: "c1.db".into(),
                ..Default::default()
            }],
        );
        let (plan, location) = resume_plan(&state, "antigravity", "c1").unwrap();
        let refusal = plan.refusal.expect("a refusal");
        assert!(refusal.contains("no variable moves it"), "{refusal}");
        assert!(plan.command.is_empty(), "{:?}", plan.command);
        let written = crate::Receipt {
            dest_id: "c1".into(),
            location: "c1.db".into(),
            resume_command: Vec::new(),
            manifest: Value::Null,
            resume_output: None,
        };
        let view = receipt::receipt(&written, &location.key(), &location, None, None);
        assert!(
            view.refusal
                .is_some_and(|why| why.contains("no variable moves it"))
        );
        assert!(view.interactive.is_empty());
    }

    #[test]
    fn a_refused_resume_carries_the_command_that_continues_it() {
        let refusing = crate::harnesses::all().into_iter().find(|harness| {
            harness
                .resume_refusal(&SessionInfo {
                    id: "s".into(),
                    ..Default::default()
                })
                .is_some()
        });
        let Some(harness) = refusing else { return };
        let state = AppState::new(StoreRoots::default());
        let key = harness.id().as_str();
        state.set_listed(
            key,
            vec![SessionInfo {
                id: "s1".into(),
                path: "s1.log".into(),
                ..Default::default()
            }],
        );
        let (plan, _) = resume_plan(&state, key, "s1").unwrap();
        assert!(plan.refusal.is_some());
        assert!(
            plan.command.iter().any(|part| part.contains("s1")),
            "{:?}",
            plan.command
        );
    }

    /// `claude --resume` takes no `<parent>.<agentId>`: a subagent's Resume offers its parent's.
    #[test]
    fn a_claude_subagent_offers_the_resume_of_its_parent() {
        let state = AppState::new(StoreRoots::default());
        state.set_listed(
            "claude_code",
            vec![SessionInfo {
                id: "p1.zq7agent".into(),
                path: "p1/subagents/agent-zq7agent.jsonl".into(),
                parent: Some("p1".into()),
                parent_kind: Some(crate::model::ParentKind::Spawn {
                    call_id: None,
                    agent: None,
                    inherits_context: false,
                }),
                ..Default::default()
            }],
        );
        let (plan, _) = resume_plan(&state, "claude_code", "p1.zq7agent").unwrap();
        assert!(plan.refusal.is_some());
        assert!(plan.command.iter().any(|part| part == "p1"), "{plan:?}");
        assert!(
            !plan.command.iter().any(|part| part.contains("zq7agent")),
            "{plan:?}"
        );
        assert!(!plan.command.iter().any(|part| part == "-p"), "{plan:?}");
    }

    #[test]
    fn a_session_can_be_resumed_before_it_is_listed() {
        let scratch = Scratch::new("unlisted-resume");
        let state = AppState::new(claude_store(&scratch));
        state.set_listed("claude_code", Vec::new());
        let (plan, _) = resume_plan(&state, "claude_code", CLAUDE_FIXTURE).unwrap();
        assert!(
            plan.command.iter().any(|part| part == CLAUDE_FIXTURE),
            "{plan:?}"
        );
    }

    /// The library's refusal reaches the window: a summary from the source's model stands for the
    /// branch the source resumes, so it does not go with every branch.
    #[test]
    fn a_summary_with_every_branch_is_refused() {
        let scratch = Scratch::new("hop-branches");
        let state = listed(claude_store(&scratch));
        let args = HopArgs {
            source: "claude_code".into(),
            id: CLAUDE_FIXTURE.into(),
            dest: "claude_code".into(),
            compaction: "summary".into(),
            children: false,
            all_branches: true,
            ..Default::default()
        };
        let error = hop(&state, &args).unwrap_err();
        assert_eq!(error.kind, "refused", "{}", error.message);
        assert!(error.message.contains("every branch"), "{}", error.message);
    }

    /// A state whose Codex location lists one session that cannot be read (its conversation lives
    /// on a server), with `folder` as its project.
    fn hosted(folder: Option<&Path>) -> AppState {
        let state = AppState::new(StoreRoots::default());
        state.set_listed(
            "codex",
            vec![SessionInfo {
                id: "h1".into(),
                title: Some("Port the parser".into()),
                cwd: folder.map(|folder| folder.display().to_string()),
                updated: Some("2026-11-01T10:00:00Z".into()),
                unreadable: Some("its conversation lives on the ChatGPT servers".into()),
                ..Default::default()
            }],
        );
        state
    }

    /// A project folder in `scratch`, and the state that lists a hosted chat in it.
    fn project(scratch: &Scratch) -> (PathBuf, AppState) {
        let folder = scratch.join("project");
        std::fs::create_dir_all(&folder).unwrap();
        let state = hosted(Some(folder.as_path()));
        (folder, state)
    }

    #[test]
    fn the_work_of_an_unreadable_session_is_reported() {
        let scratch = Scratch::new("work-hosted");
        let (folder, state) = project(&scratch);
        let found = work(&state, "codex", "h1").unwrap();
        assert_eq!(found.folder, folder);
        // Not a repository: nothing to list, and the reason is said.
        assert!(found.repositories.is_empty());
        let note = found.note.expect("a note");
        assert!(note.contains("no git repository"), "{note}");
    }

    #[test]
    fn the_work_of_a_session_without_a_folder_is_refused_with_the_reason() {
        let state = hosted(None);
        let error = work(&state, "codex", "h1").unwrap_err();
        assert_eq!(error.kind, "refused");
        assert!(error.message.contains("no folder"), "{}", error.message);
        assert_eq!(work(&state, "codex", "nope").unwrap_err().kind, "not_found");
    }

    #[test]
    fn the_handoff_offers_the_locations_that_start_with_a_prompt() {
        let scratch = Scratch::new("handoff-options");
        let (folder, state) = project(&scratch);
        let options = handoff_options_in(&state, "codex", "h1", None).unwrap();
        assert_eq!(options.refusal, None);
        let keys: Vec<&str> = options
            .destinations
            .iter()
            .map(|destination| destination.key.as_str())
            .collect();
        assert_eq!(keys, ["claude_code", "codex", "antigravity"]);
        assert!(options.note.contains("Port the parser"), "{}", options.note);
        assert_eq!(options.cwd, Some(folder.display().to_string()));
    }

    #[test]
    fn a_session_without_a_folder_has_no_handoff_options_but_a_reason() {
        let state = hosted(None);
        let options = handoff_options_in(&state, "codex", "h1", None).unwrap();
        assert!(
            options
                .refusal
                .as_deref()
                .is_some_and(|why| why.contains("no folder")),
            "{options:?}"
        );
        assert!(options.destinations.is_empty());
        assert!(options.note.is_empty());
        assert_eq!(options.cwd, None);
    }

    #[test]
    fn a_handoff_toward_a_harness_without_a_start_command_is_refused() {
        let scratch = Scratch::new("handoff-pi");
        let (_, state) = project(&scratch);
        let data = scratch.join("data");
        let error =
            handoff_plan(&state, "codex", "h1", "pi", "note", Some(data.as_path())).unwrap_err();
        assert_eq!(error.kind, "refused", "{}", error.message);
        // Nothing was saved.
        assert!(!data.exists());
    }

    #[test]
    fn a_handoff_saves_the_edited_note_and_points_the_destination_at_it() {
        let scratch = Scratch::new("handoff-plan");
        let (folder, state) = project(&scratch);
        let data = scratch.join("data");
        let (handed, dest) = handoff_plan(
            &state,
            "codex",
            "h1",
            "claude_code",
            "my edited note",
            Some(data.as_path()),
        )
        .unwrap();
        assert_eq!(dest.key(), "claude_code");
        assert!(!handed.launched);
        let saved = PathBuf::from(&handed.note_path);
        assert_eq!(saved.parent(), Some(data.join("handoffs").as_path()));
        let name = saved.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with("codex-h1-"), "{name}");
        assert_eq!(std::fs::read_to_string(&saved).unwrap(), "my edited note");
        assert_eq!(handed.cwd, folder.display().to_string());
        assert_eq!(
            handed.command.last().map(String::as_str),
            Some(crate::handoff::first_prompt(&saved).as_str())
        );
    }

    #[test]
    fn a_handoff_needs_the_folder_and_a_data_folder() {
        let scratch = Scratch::new("handoff-needs");
        let (_, state) = project(&scratch);
        let data = scratch.join("data");
        let error = handoff_plan(&state, "codex", "h1", "claude_code", "n", None).unwrap_err();
        assert_eq!(error.kind, "refused", "{}", error.message);
        let gone = hosted(Some(scratch.join("gone").as_path()));
        let error = handoff_plan(
            &gone,
            "codex",
            "h1",
            "claude_code",
            "n",
            Some(data.as_path()),
        )
        .unwrap_err();
        assert_eq!(error.kind, "refused");
        assert!(
            error.message.contains("does not exist"),
            "{}",
            error.message
        );
        let none = hosted(None);
        let error = handoff_plan(
            &none,
            "codex",
            "h1",
            "claude_code",
            "n",
            Some(data.as_path()),
        )
        .unwrap_err();
        assert_eq!(error.kind, "refused");
        assert!(!data.exists());
    }
}
