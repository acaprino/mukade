//! One adapter per harness. Every decision that depends on which harness a session comes from or
//! goes to is a method of [`Harness`], or of [`Destination`] when only a destination answers it;
//! the adapter in `<harness>.rs` is the one place it is made.
//! The readers, writers and detectors stay in their own folders; the adapter refers to them.

mod antigravity;
mod claude_code;
mod codex;
mod deepseek_harness;
mod hermes;
mod opencode;
mod pi;
mod vscode_copilot;

pub(crate) use opencode::fork_of as opencode_fork;

use crate::ask::{Answer, AskCommand, AskError, AskOpts};
use crate::hop::HopError;
use crate::model::{CanonicalTool, HarnessId, Opaque, Protocol, Session};
use crate::models::{Listing, ModelInfo};
use crate::native_compaction::NativeCompaction;
use crate::policy::Clock;
use crate::reader::{Reader, SessionInfo};
use crate::roots::StoreRoots;
use crate::summary::{Reply, SummarizeOpts, SummaryCommand};
use crate::tools::{self, Shell, ToolSet, Translation};
use crate::writer::{WriteOpts, Writer, Written, media::Image, plan::Plan};
use anyhow::Context;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// What a harness's store holds, counted without opening a session.
#[derive(Debug)]
pub struct StoreStats {
    /// The number of sessions, or why they could not be counted.
    pub sessions: Result<usize, String>,
    /// The number of forks, or why they could not be counted. `None` is a store that does not
    /// record lineage.
    pub forks: Option<Result<usize, String>>,
}

/// What mukade knows about one harness: its store, how its sessions are read and summarized.
pub trait Harness: Send + Sync {
    fn id(&self) -> HarnessId;

    /// The reader of this harness's sessions.
    fn reader(&self) -> &'static dyn Reader;

    /// This harness as a destination. `None` is a harness mukade only reads (ADR-0002): it has
    /// no writer and answers nothing a destination answers.
    fn destination(&self) -> Option<&dyn Destination> {
        None
    }

    /// Read one session from its native file (or, for OpenCode, its interchange document).
    fn read_file(&self, path: &Path) -> anyhow::Result<Session>;

    /// Read the session `id` that a chat member bound, from the place its listing named.
    fn read_bound(&self, path: &Path, _id: &str) -> anyhow::Result<Session> {
        self.read_file(path)
    }

    /// Who produced a user entry, from its first native record (`None`: it has none). An
    /// unrecognized shape is `Unknown`, never `Typed`: the chat observer shows only what a
    /// person typed.
    fn user_origin(&self, _raw: Option<&serde_json::Value>) -> crate::reader::origin::Origin {
        crate::reader::origin::Origin::Unknown
    }

    /// What a chat hook prints for this harness: `delivery` in the harness's own hook output
    /// format for `event` (`None`: this harness has no chat adapter).
    #[cfg(feature = "chat")]
    fn chat_hook_output(
        &self,
        _event: crate::chat::adapter::Event,
        _delivery: &crate::chat::adapter::Delivery,
    ) -> Option<String> {
        None
    }

    /// The command that starts this harness as a member of a chat room, after writing the
    /// launch files `kit` names (`Ok(None)`: this harness has no chat adapter).
    #[cfg(feature = "chat")]
    fn chat_launch(
        &self,
        _kit: &crate::chat::adapter::Kit,
    ) -> Result<Option<std::process::Command>, crate::bus::ChatError> {
        Ok(None)
    }

    /// Record, in the harness's own trust store, that the chat hooks `kit` names may run, for a
    /// harness that runs a hook only once it is trusted. `dry_run` reports without writing.
    /// `Ok(None)`: this harness asks for no trust.
    #[cfg(feature = "chat")]
    fn chat_trust(
        &self,
        _kit: &crate::chat::adapter::Kit,
        _dry_run: bool,
    ) -> Result<Option<serde_json::Value>, crate::bus::ChatError> {
        Ok(None)
    }

    /// Where this harness keeps its user-scope MCP servers, and the entry that names the
    /// local chat service there (`None`: mukade writes no such configuration for it).
    #[cfg(feature = "chat")]
    fn chat_mcp_target(
        &self,
        _vars: &crate::catalog::Vars,
        _server: &crate::chat::connect::Server,
    ) -> Option<crate::chat::connect::Target> {
        None
    }

    /// The folder that holds the store, when the root names a file inside it.
    fn store_folder(&self, root: &Path) -> PathBuf {
        root.to_path_buf()
    }

    /// Whether `path`, a session's listed location, belongs to the store at `root`.
    fn store_holds(&self, root: &Path, path: &Path) -> bool {
        path.starts_with(root)
    }

    /// The harness detection (`mukade detect`, `scan`, a `--root` without a harness) names for a
    /// store of this harness: its own, unless it keeps another harness's layout and nothing on
    /// disk tells the two apart.
    fn detected_as(&self) -> HarnessId {
        self.id()
    }

    /// Whether this harness keeps its configuration in its home folder, so that a vago-core that
    /// names only the home still tells where the configuration is.
    fn config_in_home(&self) -> bool {
        false
    }

    /// This harness's store in `roots`.
    fn store_root<'a>(&self, roots: &'a StoreRoots) -> Option<&'a Path>;

    /// This harness's field of `roots`, set as it is: no path is read as anything else.
    fn store_root_mut<'a>(&self, roots: &'a mut StoreRoots) -> &'a mut Option<PathBuf>;

    /// Point this harness at an explicit store.
    fn set_store_root(&self, roots: &mut StoreRoots, root: &Path) {
        *self.store_root_mut(roots) = Some(root.to_path_buf());
    }

    /// The store `path` names, read the way this harness reads its store variable. `vars` are the
    /// variables the catalog's default locations are built from.
    fn resolve_store_path(&self, path: PathBuf, _vars: &crate::catalog::Vars) -> PathBuf {
        path
    }

    /// Whether `root` names a store that lives in memory only and keeps nothing.
    fn store_is_in_memory(&self, _root: &Path) -> bool {
        false
    }

    /// The shared native session database, if this harness keeps one. File-backed sessions have
    /// their own paths, obtained from the session or the write receipt.
    fn store_database(&self, _roots: &StoreRoots) -> Option<PathBuf> {
        None
    }

    /// The directory in which all writers to this store take the same reservation lock.
    fn reservation_directory(&self, root: &Path) -> anyhow::Result<PathBuf> {
        Ok(self.store_folder(root))
    }

    /// Point a process of this harness at its store in `roots`, through the variable it reads.
    fn apply_store_env(&self, roots: &StoreRoots, command: &mut std::process::Command);

    /// Count the sessions and forks of this harness's store in `roots`.
    fn store_stats(&self, roots: &StoreRoots) -> StoreStats;

    /// Read one session from its native file with every branch the harness keeps, abandoned ones
    /// included. `None` is a harness that keeps one branch only.
    fn read_all_branches(&self, path: &Path) -> Option<anyhow::Result<Session>> {
        self.reader().read_file_all_branches(path)
    }

    /// [`Harness::read_all_branches`] for a session named by its id, read from the store in
    /// `roots`.
    fn read_all_branches_by_id(
        &self,
        id: &str,
        roots: &StoreRoots,
    ) -> Option<anyhow::Result<Session>> {
        self.reader().read_all_branches(id, roots)
    }

    /// Whether this harness's sessions are read with every branch ([`Harness::read_all_branches`]
    /// answers `Some`), asked without reading a session. A caller offering `--all-branches` asks
    /// this instead of naming harnesses.
    fn reads_all_branches(&self) -> bool {
        self.reader().reads_all_branches()
    }

    /// The one model provider this harness talks to, which its records therefore never name
    /// (Claude Code: `anthropic`). `None`: its records name the provider, or it talks to many.
    fn sole_provider(&self) -> Option<&'static str> {
        None
    }

    /// Why this harness cannot resume `info` in its own interface, or `None` when it can. A
    /// session mukade lists is not always one the harness resumes by itself.
    fn resume_refusal(&self, info: &crate::reader::SessionInfo) -> Option<String> {
        let _ = info;
        None
    }

    /// The command offered beside `resume_refusal`: what continues `info` instead, run by `exe`.
    /// Empty when no command does.
    fn refused_resume_command(&self, info: &crate::reader::SessionInfo, exe: &str) -> Vec<String> {
        crate::catalog::resume(self.id(), exe, &info.id, Some(Path::new(&info.path)))
    }

    /// Why this harness's own program cannot be pointed at the store `roots` names, or `None` when
    /// it can (its store variable moves it, or `roots` names its own store, or none). A resume of a
    /// session written there would look for it in another store.
    fn foreign_store(&self, roots: &StoreRoots) -> Option<String> {
        let _ = roots;
        None
    }

    /// Whether a session is summarized from a file given on the command line. Otherwise it is
    /// summarized from this harness's own store, by id.
    fn summarizes_from_file(&self) -> bool {
        false
    }

    /// Which executable a read of this harness's store starts, when a read starts one: said to a
    /// caller whose `--<harness>-exe` names one that read does not use. `None`: a read of the
    /// store starts nothing.
    fn store_read_starts(&self) -> Option<&'static str> {
        None
    }

    /// The command that asks this harness's own binary for a summary of `session` and saves
    /// nothing in its store. `scratch` is the folder of this run, for what the harness has to
    /// write somewhere.
    fn summary_command(
        &self,
        session: &Session,
        opts: &SummarizeOpts,
        scratch: &Path,
    ) -> Result<SummaryCommand, HopError>;

    /// The summary as this harness's run printed it: `stdout`, and the content of the file the
    /// command was told to write (`output_file`). The caller trims it and refuses an empty one.
    fn parse_summary_reply(&self, stdout: &str, output_file: Option<&str>)
    -> Result<Reply, String>;

    /// What a summarizing run leaves in this harness's store, cleaned up once it has finished,
    /// whatever came of it. `stdout` is what the run printed. The command that removes what could
    /// not be cleaned up, if any.
    fn after_summary(
        &self,
        _command: &SummaryCommand,
        _roots: &StoreRoots,
        _stdout: &str,
    ) -> Option<String> {
        None
    }

    /// Whether this harness can be asked a prompt headless ([`crate::ask`]).
    fn can_ask(&self) -> bool {
        false
    }

    /// Whether a fresh headless run supports [`AskOpts::ephemeral`]. Tool access is independent.
    fn can_ask_ephemeral(&self) -> bool {
        false
    }

    /// Whether [`AskOpts::no_tools`] can be honoured: the switches of the harness's own that leave
    /// the model no tool at all, or why it cannot be asked without tools. Checked by
    /// [`crate::ask::ask_command`] before the adapter builds a command, and reported by
    /// `mukade harnesses --json`.
    fn no_tools(&self) -> NoTools {
        NoTools::Refused("it has no headless run mukade can start")
    }

    /// How [`crate::ask::AskOpts::system`] reaches the model: reported by
    /// `mukade harnesses --json`.
    fn system_prompt(&self) -> SystemPrompt {
        SystemPrompt::Prepended
    }

    /// The command that sends `prompt` to this harness's own binary, headless, with `opts`. The
    /// common checks of [`crate::ask::ask_command`] are made; an option this harness cannot honour
    /// is refused here, never dropped. `roots` are the stores the caller named (Pi looks up the
    /// session it forks there); `scratch` is the folder of this run, whose files the command lists
    /// rather than writes. A harness that cannot be asked says why.
    fn ask_command(
        &self,
        _prompt: &str,
        _opts: &AskOpts,
        _roots: &StoreRoots,
        _scratch: &Path,
    ) -> Result<AskCommand, AskError> {
        Err(AskError::unsupported(format!(
            "{} cannot be asked: it has no headless run mukade can start",
            self.id()
        )))
    }

    /// The answer as this harness's run printed it: `stdout`, and the content of the file the
    /// command was told to write; `opts` are what the run was asked with. An error the harness
    /// reported is an `Err` with its words.
    fn parse_ask_reply(
        &self,
        _stdout: &str,
        _output_file: Option<&str>,
        _opts: &AskOpts,
    ) -> Result<Answer, String> {
        Err(format!("{} cannot be asked", self.id()))
    }

    /// What an ask leaves in this harness's store that `opts` said to keep out of it, cleaned up
    /// once the run has finished, whatever came of it. `started` is when the harness was started:
    /// what the store held before is never the run's. The command that removes what could not be.
    fn after_ask(
        &self,
        _command: &AskCommand,
        _opts: &AskOpts,
        _roots: &StoreRoots,
        _stdout: &str,
        _started: std::time::SystemTime,
    ) -> Option<String> {
        None
    }

    /// How this harness's models are listed ([`crate::models`]).
    fn models(&self) -> Listing {
        Listing::Unsupported(format!(
            "{} has no command that lists its models",
            self.id()
        ))
    }

    /// The models as this harness's listing command printed them.
    fn parse_models(&self, _stdout: &str) -> Result<Vec<ModelInfo>, String> {
        Err(format!(
            "{} has no command that lists its models",
            self.id()
        ))
    }
}

/// What a harness answers as a destination: its writer, the protocol and formats it takes, the
/// tools it offers. A harness mukade only reads has none ([`Harness::destination`]).
pub trait Destination: Send + Sync {
    /// The writer of new sessions in this harness's store.
    fn writer(&self) -> &'static dyn Writer;

    /// The wire protocol this harness speaks as a destination. `None` is a harness that speaks
    /// whatever its configured provider speaks.
    fn protocol(&self) -> Option<Protocol>;

    /// Whether this harness's own format has a place for an opaque reasoning payload (A4).
    fn payload_has_place(&self, opaque: &Opaque) -> bool;

    /// Whether the destination's model `provider` reads the provider envelope an opaque payload
    /// carries. Only a harness that keeps the envelope has a provider to ask.
    fn provider_reads_envelope(&self, _opaque: &Opaque, _provider: Option<&str>) -> bool {
        true
    }

    /// Whether an opaque reasoning payload is replayed here: the format has a place for it, and the
    /// provider reads the envelope it keeps.
    fn payload_fits(&self, opaque: &Opaque, provider: Option<&str>) -> bool {
        self.payload_has_place(opaque) && self.provider_reads_envelope(opaque, provider)
    }

    /// Check what a write asks of this destination: a reserved id in its own format that its
    /// store does not hold yet, a reserved file inside its store, an agent and metadata. An option
    /// it does not take is refused, never silently ignored.
    fn validate_write(&self, opts: &WriteOpts) -> anyhow::Result<()>;

    /// Validate the selected store for an actual write, after option syntax or a preview can be
    /// checked on its own.
    fn validate_write_store(&self, _opts: &WriteOpts) -> anyhow::Result<()> {
        Ok(())
    }

    /// Whether a write can use the harness's configured store without selecting a root.
    fn allows_implicit_write_store(&self) -> bool {
        false
    }

    /// Whether a subagent session written here is linked to its parent by the harness itself
    /// (`hop --children`). A destination with no such link writes it as a session of its own.
    fn links_children(&self) -> bool {
        false
    }

    /// Whether a fork written here can name its origin's copy in this destination
    /// ([`crate::writer::WriteOpts::fork_of`]): Claude Code `forkedFrom`, Pi `parentSession`.
    fn links_forks(&self) -> bool {
        false
    }

    /// Whether `id` has this harness's own session id shape, so its verdict on the id is the one
    /// given before the destination is known.
    fn claims_id(&self, _id: &str) -> bool {
        false
    }

    /// The interchange document the `document` command prints, for a harness whose host imports
    /// one itself. `None` is a harness without one.
    fn interchange_document(&self) -> Option<&'static dyn InterchangeDocument>;

    /// The provider and model this harness's own configuration names as a destination, in
    /// `roots`. `None` is a configuration that names none.
    fn configured_model(&self, _roots: &StoreRoots) -> Option<(String, Option<String>)> {
        None
    }

    /// The project this harness already files sessions of `cwd` under, asked of its own binary
    /// `exe` from inside `cwd`. Only a harness that files sessions under a project has one; the
    /// others answer `Ok(None)`. `cache` is the caller's `mukade-data/cache` folder.
    fn project_id(
        &self,
        _exe: &str,
        _cwd: &str,
        _roots: &StoreRoots,
        _cache: Option<&Path>,
    ) -> anyhow::Result<Option<String>> {
        Ok(None)
    }

    /// The tools this harness offers as a destination, for the version the bench pinned (tables
    /// §2, L11).
    fn offered(&self) -> ToolSet;

    /// The tools this destination offers in the installation `roots` name, for the project `cwd`:
    /// [`Destination::offered`] plus the tools its configuration turns on.
    fn offered_in(&self, _roots: &StoreRoots, _cwd: Option<&Path>) -> ToolSet {
        self.offered()
    }

    /// The shell this destination runs a shell call with, in the installation `roots` name and the
    /// project `cwd`: what its configuration names, else its platform's default. `None` is no
    /// single dialect: a shell call is text form, unless the adapter picks its tool by the call's
    /// own dialect.
    fn default_shell(&self, _roots: &StoreRoots, _cwd: Option<&Path>) -> Option<Shell> {
        None
    }

    /// One canonical call in this destination's own tool shape, or its text form. `input` is the
    /// call's input (a Codex patch already read as the write or edit it makes), `source_name` the
    /// name the source harness gave it, `dest_shell` the shell this destination runs commands
    /// with, when known. A destination that runs one shell dialect answers a shell call through
    /// `tools::other_dialect` first: a command string is never rewritten (L13). The caller checks
    /// the keys against [`Destination::accepted_keys`] and the name against the offered set.
    fn translate(
        &self,
        canonical: &CanonicalTool,
        source_name: &str,
        input: &Value,
        dest_shell: Option<Shell>,
    ) -> Translation;

    /// The argument keys, in any harness's spelling, that a translation into this destination maps
    /// or may drop because they do not change the recorded result (tables §4).
    fn accepted_keys(&self, canonical: &CanonicalTool) -> &'static [&'static str] {
        tools::common_keys(canonical)
    }

    /// Whether a step that ended aborted or in error is written as an ordinary reply, because the
    /// format records no such end.
    fn failed_steps_are_replies(&self) -> bool {
        true
    }

    /// Whether this destination's writer flattens a result's structured blocks to text, so the
    /// plan keeps them as they are and counts what is not text.
    fn flattens_result_blocks(&self) -> bool {
        false
    }

    /// The reply of a resume prompt run in the session `id`, from what the run printed, once it
    /// shows it continued that session. By default the run's output is the reply.
    fn resume_reply(&self, output: String, _id: &str) -> Result<String, String> {
        Ok(output)
    }

    /// An image as a tool result of this destination carries it.
    fn image_in_result(&self, image: &Image) -> Value;

    /// An image as a user turn of this destination carries it.
    fn image_in_user_turn(&self, image: &Image) -> Value {
        self.image_in_result(image)
    }
}

/// A destination's interchange document: a session laid out as the harness's own import takes it.
pub trait InterchangeDocument: Send + Sync {
    /// The tool bindings a session from `source_harness` carries into the document: calls a
    /// session of this same harness made keep their own tool, when the destination offers it.
    fn source_tool_map(
        &self,
        source_harness: HarnessId,
        source: &Session,
    ) -> Vec<(String, String, Value, Value)>;

    /// The document of a planned session, and the native compaction boundary it appended, if any.
    /// The id is `opts.dest_id`, or a placeholder in the harness's own format.
    fn document(
        &self,
        session: &Session,
        plan: &Plan,
        cwd: &str,
        opts: &WriteOpts,
        clock: &mut Clock,
    ) -> anyhow::Result<(Value, Option<NativeCompaction>)>;
}

/// A harness as a destination. A harness mukade only reads is refused (exit 2), before anything
/// is planned or written.
pub fn destination(id: HarnessId) -> Result<&'static dyn Destination, HopError> {
    destination_of(get(id))
}

/// The writer of a destination, refused as [`destination`] refuses it.
pub fn require_writer(harness: &dyn Harness) -> Result<&'static dyn Writer, HopError> {
    destination_of(harness).map(|destination| destination.writer())
}

fn destination_of(harness: &dyn Harness) -> Result<&dyn Destination, HopError> {
    harness.destination().ok_or_else(|| {
        HopError::Unsupported(format!(
            "{} is a source only: mukade does not write its sessions",
            harness.id()
        ))
    })
}

/// How a harness takes the caller's system prompt ([`Harness::system_prompt`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemPrompt {
    /// The harness's own switch adds it to the harness's system prompt.
    Native {
        /// The switch, in the harness's words.
        how: &'static str,
    },
    /// The harness has no such switch: the system prompt goes ahead of the prompt.
    Prepended,
}

/// Whether a harness can be asked with no tool ([`Harness::no_tools`]). A harness that would
/// still offer the model a tool is refused, never run with it, unless it is marked
/// [`NoTools::Partial`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoTools {
    /// The harness's own switches take every tool away.
    Supported {
        /// The switches, in the harness's words: what `mukade harnesses --json` reports.
        how: &'static str,
        /// The caller's harness arguments (after `--`) that `--no-tools` takes: options known to
        /// give the model no tool. Any other argument is refused, a positional one too.
        allowed_args: &'static [AllowedArg],
    },
    /// The harness's own switches take away every tool they can, and some still reach the
    /// model: the owner's choice for Codex, whose model catalog gives tools no switch removes.
    /// `mukade harnesses --json` reports it as `partial`, with what remains.
    Partial {
        /// As in [`NoTools::Supported`].
        how: &'static str,
        /// As in [`NoTools::Supported`].
        allowed_args: &'static [AllowedArg],
        /// The tools that still reach the model, in words.
        remaining: &'static str,
    },
    /// Why the harness cannot be asked without tools.
    Refused(&'static str),
}

/// A harness option that `--no-tools` lets the caller pass: one that gives the model no tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllowedArg {
    /// Its names, each written whole: `--model`, `-m`. A long one also takes its value after `=`
    /// (`--model=x`) where [`AllowedArg::equals`] says so; a short one takes it only as the next
    /// argument.
    pub names: &'static [&'static str],
    /// What it takes after it.
    pub value: ArgValue,
    /// Whether the harness reads a long name's value after `=`. Pi does not: its parser matches
    /// whole arguments, and hands `--model=x` to its extensions as a flag of theirs.
    pub equals: bool,
}

/// What an [`AllowedArg`] takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgValue {
    /// No value.
    None,
    /// One value, any. As the next argument it may not start with `-`: write it after `=`, where
    /// the harness reads it there.
    Any,
    /// One `key=value` setting whose key is one of these (Codex's `-c`).
    Keys(&'static [&'static str]),
}

impl AllowedArg {
    /// An option with no value.
    pub const fn flag(names: &'static [&'static str]) -> Self {
        Self {
            names,
            value: ArgValue::None,
            equals: true,
        }
    }

    /// An option with one value.
    pub const fn value(names: &'static [&'static str]) -> Self {
        Self {
            names,
            value: ArgValue::Any,
            equals: true,
        }
    }

    /// An option that sets one of `keys`.
    pub const fn keys(names: &'static [&'static str], keys: &'static [&'static str]) -> Self {
        Self {
            names,
            value: ArgValue::Keys(keys),
            equals: true,
        }
    }

    /// The same option, for a harness that reads its value only as the next argument.
    pub const fn without_equals(self) -> Self {
        Self {
            equals: false,
            ..self
        }
    }
}

/// An argument `--no-tools` refuses ([`NoTools::refused_arg`]), and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedArg {
    /// The argument, as the caller wrote it.
    pub arg: String,
    /// Why, in words that follow the argument.
    pub why: &'static str,
}

impl NoTools {
    /// The harness arguments `--no-tools` takes: none for a refused harness.
    pub fn allowed_args(&self) -> &'static [AllowedArg] {
        match self {
            NoTools::Supported { allowed_args, .. } | NoTools::Partial { allowed_args, .. } => {
                allowed_args
            }
            NoTools::Refused(_) => &[],
        }
    }

    /// The first of `args` that `--no-tools` refuses: one that is not an option of
    /// [`NoTools::allowed_args`] with the value it takes. A harness reads options its own way (a
    /// cluster of short ones, an abbreviation, a positional subcommand), so only what is known to
    /// give no tool goes through.
    pub fn refused_arg(&self, args: &[String]) -> Option<RefusedArg> {
        let allowed = self.allowed_args();
        let refused = |arg: &str, why| {
            Some(RefusedArg {
                arg: arg.to_string(),
                why,
            })
        };
        let mut i = 0;
        while i < args.len() {
            let arg = args[i].as_str();
            let (name, attached) = match arg.strip_prefix("--").and_then(|_| arg.split_once('=')) {
                Some((name, value)) => (name, Some(value)),
                None => (arg, None),
            };
            let Some(option) = allowed.iter().find(|option| option.names.contains(&name)) else {
                return refused(
                    arg,
                    if arg.starts_with('-') && arg.len() > 1 && arg != "--" {
                        "is not an option mukade knows to leave the model without tools"
                    } else {
                        "is not an option: a positional argument can name a subcommand or a session"
                    },
                );
            };
            // The value, and the argument that holds it, as the caller wrote it.
            let value = match (option.value, attached) {
                (ArgValue::None, None) => None,
                (ArgValue::None, Some(_)) => return refused(arg, "takes no value"),
                (_, Some(_)) if !option.equals => {
                    return refused(
                        arg,
                        "takes its value only as the next argument: the harness does not read it \
                         after '='",
                    );
                }
                (_, Some(value)) => Some((value, arg)),
                (_, None) => match args.get(i + 1) {
                    Some(value) if !value.starts_with('-') => {
                        i += 1;
                        Some((value.as_str(), value.as_str()))
                    }
                    _ if option.equals => {
                        return refused(
                            arg,
                            "needs its value after it, one that does not start with '-' (else \
                             write it after '=')",
                        );
                    }
                    _ => {
                        return refused(
                            arg,
                            "needs its value after it, one that does not start with '-'",
                        );
                    }
                },
            };
            if let (ArgValue::Keys(keys), Some((value, written))) = (option.value, value) {
                let key = value.split_once('=').map(|(key, _)| key.trim());
                if !key.is_some_and(|key| keys.contains(&key)) {
                    return refused(
                        written,
                        "sets a key mukade does not know to leave the model without tools",
                    );
                }
            }
            i += 1;
        }
        None
    }
}

/// The most of a harness's setup file that `--no-tools` reads before the run.
const MAX_SETUP_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// A setup file a `--no-tools` check reads before the run (a harness's settings, its models, a
/// session it continues): `None` where there is no such file. Anything but a regular file (a FIFO
/// would hold mukade in `open` forever, past its deadline and its stop) and a file larger than
/// [`MAX_SETUP_FILE_BYTES`] are errors, as is one that is not UTF-8.
fn read_setup_file(file: &Path) -> std::io::Result<Option<String>> {
    use std::io::Read;
    let Some(handle) = open_setup_file(file)? else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    handle
        .take(MAX_SETUP_FILE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_SETUP_FILE_BYTES {
        return Err(std::io::Error::other(format!(
            "it is larger than {} MiB",
            MAX_SETUP_FILE_BYTES / 1024 / 1024
        )));
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| std::io::Error::other("it is not UTF-8"))
}

/// [`read_setup_file`]'s file, open and not read: `None` where there is none, an error where it
/// is not a regular file.
fn open_setup_file(file: &Path) -> std::io::Result<Option<std::fs::File>> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    // Opening a FIFO without a writer blocks; with O_NONBLOCK it returns at once, and the
    // check below refuses it. A regular file reads the same either way.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, libc::O_NONBLOCK);
    let handle = match options.open(file) {
        Ok(handle) => handle,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if !handle.metadata()?.is_file() {
        return Err(std::io::Error::other("it is not a regular file"));
    }
    Ok(Some(handle))
}

/// The adapter of a harness.
pub fn get(id: HarnessId) -> &'static dyn Harness {
    match id {
        HarnessId::ClaudeCode => &claude_code::ClaudeCode,
        HarnessId::Codex => &codex::Codex,
        HarnessId::OpenCode => &opencode::OpenCode,
        HarnessId::Pi => &pi::Pi,
        HarnessId::Hermes => &hermes::Hermes,
        HarnessId::DeepSeekHarness => &deepseek_harness::DeepSeekHarness,
        HarnessId::Antigravity => &antigravity::Antigravity,
        HarnessId::AntigravityIde => &antigravity::AntigravityIde,
        HarnessId::VsCodeCopilot => &vscode_copilot::VsCodeCopilot,
    }
}

/// Every adapter, in [`HarnessId::ALL`] order.
pub fn all() -> [&'static dyn Harness; 9] {
    HarnessId::ALL.map(get)
}

/// The counts of a harness whose sessions are listed by its reader: how many, and how many of
/// them name a session they were forked from (a spawned subagent is not one).
fn listed_stats(harness: &dyn Harness, roots: &StoreRoots) -> StoreStats {
    match harness.reader().list(roots) {
        Ok(sessions) => StoreStats {
            forks: Some(Ok(sessions
                .iter()
                .filter(|info| {
                    matches!(
                        info.parent_kind,
                        Some(crate::model::ParentKind::Fork { .. })
                    )
                })
                .count())),
            sessions: Ok(sessions.len()),
        },
        Err(error) => {
            let error = error.to_string();
            StoreStats {
                sessions: Err(error.clone()),
                forks: Some(Err(error)),
            }
        }
    }
}

/// The folder a destination reads its project's configuration in: `cwd` when it is an absolute
/// path to an existing folder. A relative one would be read against mukade's own working folder,
/// and a missing one (a path from another machine) would lead a walk up to files above any project.
fn project_dir(cwd: Option<&Path>) -> Option<&Path> {
    cwd.filter(|cwd| cwd.is_absolute() && cwd.is_dir())
}

/// Set `variable` to the store root, when there is one; otherwise the process inherits it.
fn set_store_env(command: &mut std::process::Command, variable: &str, root: Option<&Path>) {
    if let Some(root) = root {
        command.env(variable, root);
    }
}

/// The write rules of a harness that keeps one file per session under its store, named by a UUID:
/// no agent or metadata, a reserved file inside the store, a reserved id that is a UUID.
fn validate_file_write(harness: &dyn Harness, opts: &WriteOpts) -> anyhow::Result<()> {
    if opts.dest_agent.is_some() || opts.metadata.is_some() {
        anyhow::bail!(
            "--dest-agent and --metadata-file are supported only for an OpenCode destination"
        );
    }
    if let Some(path) = &opts.dest_path {
        let root = harness
            .store_root(&opts.roots)
            .ok_or_else(|| anyhow::anyhow!("a destination root is required with --dest-path"))?;
        anyhow::ensure!(
            path.is_absolute() && path.starts_with(root),
            "--dest-path must stay inside the destination root"
        );
        anyhow::ensure!(
            !path
                .components()
                .any(|component| matches!(component, std::path::Component::ParentDir)),
            "--dest-path must not contain parent traversal"
        );
    }
    if let Some(id) = opts.dest_id.as_deref() {
        uuid::Uuid::parse_str(id).map_err(|_| anyhow::anyhow!("invalid destination session ID"))?;
    }
    Ok(())
}

/// A reserved id (`--dest-id`) the destination's store already holds is refused before anything
/// is written: the store would hold two sessions with one id. `held` says where the store keeps
/// session `id`, `None` where it keeps none; `what` names the harness and its word for a session
/// (`Claude Code already has a session`). An id the hop gave a session of the tree it writes
/// ([`Subagents::assigned_id`](crate::writer::Subagents::assigned_id)) is new and not looked up,
/// and a store that is not named (the id's shape checked before the destination is known) holds
/// nothing.
fn refuse_held_id(
    opts: &WriteOpts,
    what: &str,
    held: impl FnOnce(&str) -> anyhow::Result<Option<String>>,
) -> anyhow::Result<()> {
    let Some(id) = opts
        .dest_id
        .as_deref()
        .filter(|_| !opts.subagents.assigned_id)
    else {
        return Ok(());
    };
    let location =
        held(id).with_context(|| format!("could not check whether --dest-id {id} is available"))?;
    match location {
        Some(location) => anyhow::bail!(
            "{what} {id} ({location}): --dest-id must name an id its store does not hold"
        ),
        None => Ok(()),
    }
}

// The adapters hand out `&'static` readers and writers; `reader::for_harness` and
// `writer::for_harness` box them. A reference forwards every method, defaults included. A method
// added to `Reader` or `Writer` is forwarded here too, or a boxed reader or writer silently runs
// the trait's default.

impl<R: Reader + ?Sized> Reader for &R {
    fn harness(&self) -> HarnessId {
        (**self).harness()
    }

    fn list(&self, roots: &StoreRoots) -> anyhow::Result<Vec<SessionInfo>> {
        (**self).list(roots)
    }

    fn list_all(&self, roots: &StoreRoots) -> anyhow::Result<Vec<SessionInfo>> {
        (**self).list_all(roots)
    }

    fn read(&self, id: &str, roots: &StoreRoots) -> anyhow::Result<Session> {
        (**self).read(id, roots)
    }

    fn read_all_branches(&self, id: &str, roots: &StoreRoots) -> Option<anyhow::Result<Session>> {
        (**self).read_all_branches(id, roots)
    }

    fn read_file_all_branches(&self, path: &Path) -> Option<anyhow::Result<Session>> {
        (**self).read_file_all_branches(path)
    }

    fn reads_all_branches(&self) -> bool {
        (**self).reads_all_branches()
    }

    fn overview(&self, id: &str, roots: &StoreRoots) -> anyhow::Result<SessionInfo> {
        (**self).overview(id, roots)
    }

    fn read_clipped(
        &self,
        id: &str,
        roots: &StoreRoots,
        max_string_bytes: usize,
    ) -> anyhow::Result<crate::reader::Clipped> {
        (**self).read_clipped(id, roots, max_string_bytes)
    }

    fn read_streamed(
        &self,
        id: &str,
        roots: &StoreRoots,
        on_entry: &mut dyn FnMut(crate::model::Entry) -> anyhow::Result<()>,
    ) -> anyhow::Result<crate::model::Meta> {
        (**self).read_streamed(id, roots, on_entry)
    }

    fn read_streamed_with_meta(
        &self,
        id: &str,
        roots: &StoreRoots,
        on_meta: &mut dyn FnMut(&crate::model::Meta) -> anyhow::Result<()>,
        on_entry: &mut dyn FnMut(crate::model::Entry) -> anyhow::Result<()>,
    ) -> anyhow::Result<crate::model::Meta> {
        (**self).read_streamed_with_meta(id, roots, on_meta, on_entry)
    }
}

impl<W: Writer + ?Sized> Writer for &W {
    fn harness(&self) -> HarnessId {
        (**self).harness()
    }

    fn offered(&self) -> crate::tools::ToolSet {
        (**self).offered()
    }

    fn new_id(&self) -> String {
        (**self).new_id()
    }

    fn child_id(&self, root_id: &str) -> String {
        (**self).child_id(root_id)
    }

    fn child_ids_hold_root(&self) -> bool {
        (**self).child_ids_hold_root()
    }

    fn keeps_branches(&self) -> crate::writer::plan::BranchKeeping {
        (**self).keeps_branches()
    }

    fn write(&self, session: &Session, opts: &WriteOpts) -> anyhow::Result<Written> {
        (**self).write(session, opts)
    }

    fn write_planned(
        &self,
        session: &Session,
        plan: &Plan,
        opts: &WriteOpts,
    ) -> anyhow::Result<Written> {
        (**self).write_planned(session, plan, opts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hop::HopError;

    /// A harness mukade only reads, as ADR-0002 makes Hermes: it has no [`Destination`].
    struct SourceOnly;

    impl Harness for SourceOnly {
        fn id(&self) -> HarnessId {
            HarnessId::Pi
        }

        fn reader(&self) -> &'static dyn Reader {
            &crate::reader::pi::Pi
        }

        fn read_file(&self, path: &Path) -> anyhow::Result<Session> {
            anyhow::bail!("not read in this test: {}", path.display())
        }

        fn store_root<'a>(&self, roots: &'a StoreRoots) -> Option<&'a Path> {
            roots.pi_agent_dir.as_deref()
        }

        fn store_root_mut<'a>(&self, roots: &'a mut StoreRoots) -> &'a mut Option<PathBuf> {
            &mut roots.pi_agent_dir
        }

        fn apply_store_env(&self, _roots: &StoreRoots, _command: &mut std::process::Command) {}

        fn store_stats(&self, _roots: &StoreRoots) -> StoreStats {
            StoreStats {
                sessions: Err("not counted in this test".into()),
                forks: None,
            }
        }

        fn summary_command(
            &self,
            _session: &Session,
            _opts: &SummarizeOpts,
            _scratch: &Path,
        ) -> Result<SummaryCommand, HopError> {
            Err(HopError::Unsupported("not summarized in this test".into()))
        }

        fn parse_summary_reply(
            &self,
            _stdout: &str,
            _output_file: Option<&str>,
        ) -> Result<Reply, String> {
            Err("not summarized in this test".into())
        }
    }

    /// A destination reads project files only in an absolute folder that exists.
    #[test]
    fn only_an_existing_absolute_folder_is_a_project() {
        let dir = crate::scratch::Scratch::new("project-dir");
        let file = dir.join("file.txt");
        std::fs::write(&file, "x").unwrap();
        assert_eq!(project_dir(Some(&dir)), Some(&*dir));
        assert_eq!(project_dir(Some(&dir.join("missing"))), None);
        assert_eq!(project_dir(Some(&file)), None);
        assert_eq!(project_dir(Some(Path::new("src"))), None, "relative");
        assert_eq!(project_dir(None), None);
    }

    #[test]
    fn a_destination_without_a_writer_is_refused_before_planning() {
        assert!(
            SourceOnly.destination().is_none(),
            "a source-only harness is no destination"
        );
        let Err(refusal) = require_writer(&SourceOnly) else {
            panic!("a harness without a writer is not a destination");
        };
        assert!(matches!(refusal, HopError::Unsupported(_)), "{refusal}");
        assert_eq!(refusal.exit_code(), 2, "refused with a reason");
        for adapter in all() {
            let writes = adapter.destination().is_some();
            assert_eq!(
                destination(adapter.id()).is_ok(),
                writes,
                "{}",
                adapter.id()
            );
            assert_eq!(require_writer(adapter).is_ok(), writes, "{}", adapter.id());
        }
    }
}
