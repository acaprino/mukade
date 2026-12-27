//! Ask a harness: one prompt sent to a harness's own binary, headless, and its answer read back
//! (see `docs/usage/ask-and-models.md`).
//!
//! mukade holds no API key and calls no provider: the harness answers with its own credentials,
//! configuration and tools, as its print mode would. The prompt goes in on stdin wherever the
//! harness reads it there, so it is never cut, quoted or shown in a process list, and a Windows
//! `.cmd` launcher passes it through untouched. What comes back is the text of the harness's final
//! answer, the session it was kept in (none for an ephemeral run), the model it reports, and the
//! tokens and cost it counted.
//!
//! The adapter of each harness builds the command and reads its output
//! ([`crate::harnesses::Harness::ask_command`], [`crate::harnesses::Harness::parse_ask_reply`]);
//! this module checks what the caller asked for, runs the command and shapes the result.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use crate::model::HarnessId;
use crate::roots::StoreRoots;

/// How long an answer may take by default: an agent may read files and run commands first.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(600);

/// What the caller asks for besides the prompt. Every option is the harness's own, spelled by its
/// adapter; one the harness has no way to honour is refused, never dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskOpts {
    /// The model to answer with, as the harness names it (`sonnet`, `gpt-6.2-sol`,
    /// `openrouter/anthropic/claude-haiku-5.5`). `None`: the harness's own default.
    pub model: Option<String>,
    /// The provider the model is served by, for a harness that takes one apart from the model.
    pub provider: Option<String>,
    /// The reasoning effort or thinking level, in the harness's own words (`high`, `xhigh`).
    pub effort: Option<String>,
    /// Continue this session of the harness instead of starting a new one.
    pub session: Option<String>,
    /// Keep nothing in the harness's store: no new session, and a continued one left as it was.
    pub ephemeral: bool,
    /// Offer the model no tools: it can only answer.
    pub no_tools: bool,
    /// Instructions for the model's system prompt, beside the harness's own: with the harness's
    /// switch where it has one ([`crate::harnesses::SystemPrompt`]), else ahead of the prompt.
    pub system: Option<String>,
    /// The folder the harness runs in. `None`: the caller's.
    pub cwd: Option<PathBuf>,
    /// Arguments handed to the harness as they are, before the prompt: whatever setting mukade
    /// has no option for.
    pub extra_args: Vec<String>,
    /// The deadline of the run. [`Duration::MAX`] sets none.
    pub timeout: Duration,
    /// The harness's executable (`crate::exe` resolves the default).
    pub exe: Option<String>,
}

impl Default for AskOpts {
    fn default() -> Self {
        AskOpts {
            model: None,
            provider: None,
            effort: None,
            session: None,
            ephemeral: false,
            no_tools: false,
            system: None,
            cwd: None,
            extra_args: Vec::new(),
            timeout: DEFAULT_TIMEOUT,
            exe: None,
        }
    }
}

/// One run of a harness: what to start, what it reads on stdin, and where its answer lands.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AskCommand {
    pub program: String,
    pub args: Vec<String>,
    /// What the harness reads on stdin: the prompt, for every harness that reads it there.
    pub stdin: Option<String>,
    /// Variables the run needs set (OpenCode's inline configuration).
    pub env: Vec<(String, String)>,
    /// A file the harness writes its last message to (Codex's `-o`).
    pub output_file: Option<PathBuf>,
    /// Files written into the run's folder before the harness starts, with their content
    /// (DeepSeek Harness's model patch).
    pub files: Vec<(PathBuf, String)>,
    /// What the tokens the harness reports count: [`parse_answer`] turns them into the run's own.
    pub counted: Counted,
}

/// What the tokens a harness reports count.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Counted {
    /// The run's own model calls.
    #[default]
    Run,
    /// The running total of the session the run continues, which stood at this before the run:
    /// the difference is the run's (Codex, Hermes).
    Since(Usage),
    /// The running total of the session the run continues, whose count before the run could not
    /// be read: the run's own is not known, and none is reported.
    Unknown,
}

/// What a harness's output says about its answer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Answer {
    /// The text of the final answer.
    pub text: String,
    /// The session the run was kept in, as the harness names it.
    pub session_id: Option<String>,
    /// The model the harness reports answering with.
    pub model: Option<String>,
    /// The provider the harness reports.
    pub provider: Option<String>,
    /// The tokens and cost the harness counted.
    pub usage: Usage,
}

/// Tokens and cost, summed over the run's model calls, in the same words for every harness. A
/// count the harness does not report is absent, never zero. `input_tokens` leaves out the input
/// the prompt cache served (`cache_read_tokens`) and the input written to it
/// (`cache_write_tokens`): the prompt is the three together.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Usage {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_tokens: Option<u64>,
    /// Input tokens served from the provider's prompt cache.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_read_tokens: Option<u64>,
    /// Input tokens written to the provider's prompt cache.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_write_tokens: Option<u64>,
    /// Output tokens spent on reasoning, where the harness counts them apart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_tokens: Option<u64>,
    /// The cost the harness computed, in US dollars.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
}

impl Usage {
    /// Whether the harness reported nothing at all.
    pub fn is_empty(&self) -> bool {
        *self == Usage::default()
    }

    /// Add one model call's counts: a count either side reports is summed, one neither reports
    /// stays absent.
    pub fn add(&mut self, other: &Usage) {
        fn sum<T: std::ops::Add<Output = T> + Copy>(a: Option<T>, b: Option<T>) -> Option<T> {
            match (a, b) {
                (Some(a), Some(b)) => Some(a + b),
                (a, b) => a.or(b),
            }
        }
        self.input_tokens = sum(self.input_tokens, other.input_tokens);
        self.output_tokens = sum(self.output_tokens, other.output_tokens);
        self.cache_read_tokens = sum(self.cache_read_tokens, other.cache_read_tokens);
        self.cache_write_tokens = sum(self.cache_write_tokens, other.cache_write_tokens);
        self.reasoning_tokens = sum(self.reasoning_tokens, other.reasoning_tokens);
        self.cost_usd = sum(self.cost_usd, other.cost_usd);
    }

    /// What was counted after `before`: each count less the one before it (a count `before` does
    /// not report is taken as zero), never below zero; one this side does not report stays absent.
    pub fn since(&self, before: &Usage) -> Usage {
        let less = |now: Option<u64>, then: Option<u64>| {
            now.map(|now| now.saturating_sub(then.unwrap_or(0)))
        };
        Usage {
            input_tokens: less(self.input_tokens, before.input_tokens),
            output_tokens: less(self.output_tokens, before.output_tokens),
            cache_read_tokens: less(self.cache_read_tokens, before.cache_read_tokens),
            cache_write_tokens: less(self.cache_write_tokens, before.cache_write_tokens),
            reasoning_tokens: less(self.reasoning_tokens, before.reasoning_tokens),
            cost_usd: self
                .cost_usd
                .map(|now| (now - before.cost_usd.unwrap_or(0.0)).max(0.0)),
        }
    }
}

/// A count read from a JSON field: a whole, non-negative number.
pub(crate) fn count(value: Option<&Value>) -> Option<u64> {
    value.and_then(Value::as_u64)
}

/// A cost read from a JSON field: a finite, non-negative number.
pub(crate) fn cost(value: Option<&Value>) -> Option<f64> {
    value
        .and_then(Value::as_f64)
        .filter(|cost| cost.is_finite() && *cost >= 0.0)
}

/// The JSON objects a harness printed one per line, in order; any other line (a banner, a
/// warning) is skipped.
pub(crate) fn json_lines(stdout: &str) -> impl Iterator<Item = Value> + '_ {
    stdout
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('{'))
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
}

/// A string field, when it is a non-empty string.
pub(crate) fn text_of<'a>(value: &'a Value, pointer: &str) -> Option<&'a str> {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
}

/// What a harness answered, and what is known about the run.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AskReply {
    pub harness: HarnessId,
    pub harness_version: Option<String>,
    /// The text of the final answer.
    pub text: String,
    /// The session the answer was kept in, to continue with [`AskOpts::session`]. `None` for an
    /// ephemeral run, or when the harness did not name it.
    pub session_id: Option<String>,
    pub ephemeral: bool,
    /// The model the run was asked to use (`None`: the harness's default).
    pub model: Option<String>,
    /// The provider the run was asked to use.
    pub provider: Option<String>,
    /// The model the harness reports answering with, when it reports one.
    pub reported_model: Option<String>,
    /// The provider the harness reports, when it reports one.
    pub reported_provider: Option<String>,
    /// The tokens and cost the harness reported, when it reported any.
    pub usage: Option<Usage>,
    /// How long the run took, cleanup included.
    pub duration_ms: u64,
    /// The command that removes what the run could not clean up from the harness's store.
    pub leftover: Option<String>,
}

/// Why an ask failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    /// The harness has no way to do what was asked: nothing was started.
    Unsupported,
    /// A value given is not one the harness can be passed: nothing was started.
    Invalid,
    /// The harness could not be started, or mukade could not prepare its run.
    Spawn,
    /// The run did not finish within the deadline, and was stopped.
    Timeout,
    /// mukade was asked to stop (SIGINT, SIGTERM, SIGHUP) while the harness ran: the harness was
    /// stopped with everything it started, and the run cleaned up after.
    Interrupted,
    /// The harness exited with an error.
    Failed,
    /// The harness finished, but its output holds an error or no answer.
    Answer,
}

impl ErrorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorKind::Unsupported => "unsupported",
            ErrorKind::Invalid => "invalid",
            ErrorKind::Spawn => "spawn",
            ErrorKind::Timeout => "timeout",
            ErrorKind::Interrupted => "interrupted",
            ErrorKind::Failed => "failed",
            ErrorKind::Answer => "answer",
        }
    }
}

/// A failed ask: why, in words, and what it left behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskError {
    pub kind: ErrorKind,
    pub message: String,
    /// The command that removes what the failed run left in the harness's store.
    pub leftover: Option<String>,
    /// What a remote run with `--mcp` did before it failed (`usage`, `tool_rounds`,
    /// `tool_calls`, `duration_ms`), as fields of the `mukade.ask/1` failure object.
    pub partial: Option<Box<serde_json::Map<String, Value>>>,
}

impl AskError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        AskError {
            kind,
            message: message.into(),
            leftover: None,
            partial: None,
        }
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        AskError::new(ErrorKind::Unsupported, message)
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        AskError::new(ErrorKind::Invalid, message)
    }

    /// The process exit code, as `mukade`'s other commands use them: 2 refused before anything was
    /// started, 4 failed and nothing is left to clean up, 5 failed and something is.
    pub fn exit_code(&self) -> i32 {
        match (self.kind, &self.leftover) {
            (ErrorKind::Unsupported | ErrorKind::Invalid, _) => 2,
            (_, Some(_)) => 5,
            (_, None) => 4,
        }
    }
}

impl std::fmt::Display for AskError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)?;
        if let Some(leftover) = &self.leftover {
            write!(f, " (the run left a session in the store: run {leftover})")?;
        }
        Ok(())
    }
}

impl std::error::Error for AskError {}

/// Refuse a value that cannot travel as one argument of the harness: empty, holding a control
/// character (a line break would split it in a `.cmd` launcher, and in a configuration line), or
/// starting with `-`, which every harness would read as an option.
pub(crate) fn check_value(what: &str, value: &str) -> Result<(), AskError> {
    if value.trim().is_empty() {
        return Err(AskError::invalid(format!("{what} is empty")));
    }
    if value.chars().any(char::is_control) {
        return Err(AskError::invalid(format!(
            "{what} holds a control character: {value:?}"
        )));
    }
    if value.starts_with('-') {
        return Err(AskError::invalid(format!(
            "{what} starts with '-', which the harness would read as an option: {value:?}"
        )));
    }
    Ok(())
}

/// Check what every harness takes alike, before an adapter spells it.
fn check(prompt: &str, opts: &AskOpts) -> Result<(), AskError> {
    if prompt.trim().is_empty() {
        return Err(AskError::invalid("the prompt is empty"));
    }
    if prompt.contains('\0') {
        return Err(AskError::invalid("the prompt holds a NUL character"));
    }
    for (what, value) in [
        ("the model", &opts.model),
        ("the provider", &opts.provider),
        ("the session", &opts.session),
    ] {
        if let Some(value) = value {
            check_value(what, value)?;
        }
    }
    // An effort is one word in every harness: it can go into a configuration value unquoted.
    if let Some(effort) = &opts.effort {
        check_value("the effort", effort)?;
        if !effort
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(AskError::invalid(format!(
                "the effort is one word of letters, digits, '-' and '_': {effort:?}"
            )));
        }
    }
    if opts
        .system
        .as_deref()
        .is_some_and(|system| system.contains('\0'))
    {
        return Err(AskError::invalid("the system prompt holds a NUL character"));
    }
    if let Some(arg) = opts.extra_args.iter().find(|arg| arg.contains('\0')) {
        return Err(AskError::invalid(format!(
            "an argument for the harness holds a NUL character: {arg:?}"
        )));
    }
    if let Some(cwd) = &opts.cwd
        && !cwd.is_dir()
    {
        return Err(AskError::invalid(format!(
            "the folder to run in is not a folder: {}",
            cwd.display()
        )));
    }
    if opts.timeout.is_zero() {
        return Err(AskError::invalid("the deadline is zero"));
    }
    Ok(())
}

/// The command that sends `prompt` to `harness` with `opts`, without running it. `scratch` is the
/// folder of this run, for what the harness has to write somewhere (Codex's last message, Pi's
/// fork, DeepSeek Harness's model patch). The checks of [`ask`] are made here too.
pub fn ask_command(
    harness: HarnessId,
    prompt: &str,
    opts: &AskOpts,
    roots: &StoreRoots,
    scratch: &Path,
) -> Result<AskCommand, AskError> {
    let (prompt, opts) = &with_system(harness, prompt, opts);
    checked(harness, prompt, opts)?.ask_command(prompt, opts, roots, scratch)
}

/// The prompt and options a harness's adapter is given: the system prompt stays an option where
/// the harness has a switch for it, else it goes ahead of the prompt and the option is dropped.
/// An empty system prompt is none.
fn with_system(harness: HarnessId, prompt: &str, opts: &AskOpts) -> (String, AskOpts) {
    let mut opts = opts.clone();
    let system = opts
        .system
        .take()
        .filter(|system| !system.trim().is_empty());
    match (system, crate::harnesses::get(harness).system_prompt()) {
        (None, _) => (prompt.to_string(), opts),
        (Some(system), crate::harnesses::SystemPrompt::Prepended) => {
            (prepend_system(&system, prompt), opts)
        }
        (Some(system), crate::harnesses::SystemPrompt::Native { .. }) => {
            opts.system = Some(system);
            (prompt.to_string(), opts)
        }
    }
}

/// `system` ahead of `prompt`, for a harness that has no system prompt of the caller's.
pub(crate) fn prepend_system(system: &str, prompt: &str) -> String {
    format!("{}\n\n{prompt}", system.trim_end())
}

/// The adapter of `harness`, once the common checks of what the caller asked for are made.
fn checked(
    harness: HarnessId,
    prompt: &str,
    opts: &AskOpts,
) -> Result<&'static dyn crate::harnesses::Harness, AskError> {
    check(prompt, opts)?;
    no_tools_guard(harness, opts)?;
    Ok(crate::harnesses::get(harness))
}

/// `--no-tools` for `harness`: refused where its switches would leave the model a tool, and where
/// the caller's own arguments are not ones it knows to give the model none. Only a harness marked
/// [`crate::harnesses::NoTools::Partial`] runs with tools its switches cannot remove. Every
/// adapter's [`crate::harnesses::Harness::ask_command`] makes this check too, so that no command
/// built for `--no-tools` leaves the model a tool, whoever builds it.
pub(crate) fn no_tools_guard(harness: HarnessId, opts: &AskOpts) -> Result<(), AskError> {
    if !opts.no_tools {
        return Ok(());
    }
    let no_tools = crate::harnesses::get(harness).no_tools();
    let name = &crate::catalog::entry(harness).display;
    if let crate::harnesses::NoTools::Refused(why) = no_tools {
        return Err(AskError::unsupported(format!(
            "--no-tools is refused for {name} ({harness}): {why}"
        )));
    }
    match no_tools.refused_arg(&opts.extra_args) {
        Some(refused) => {
            let taken: Vec<String> = no_tools
                .allowed_args()
                .iter()
                .map(|option| option.names.join("/"))
                .collect();
            Err(AskError::invalid(format!(
                "--no-tools is refused for {name} ({harness}): the harness argument {:?} {}; \
                 with --no-tools it takes {}",
                refused.arg,
                refused.why,
                if taken.is_empty() {
                    "no argument".to_string()
                } else {
                    format!("only {}", taken.join(", "))
                }
            )))
        }
        None => Ok(()),
    }
}

thread_local! {
    /// When the run [`ask_in`] is building on this thread must end: every [`preflight`] of its
    /// command takes its time from that one deadline, not from a deadline of its own. `None` while
    /// no run is built, or when the run's deadline is beyond what the clock can hold.
    static RUN_ENDS: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// What a harness's own command prints, run before the ask to read how the harness is set up
/// (`--no-tools` reads its MCP servers, its features, its plugins): in the folder and with the
/// stores of the run, stopped as the run would be, within `limit` and what is left of the run's
/// deadline. A preflight that would start after a stop or past the deadline is not started.
/// `what` says what it reads, for the error.
pub(crate) fn preflight(
    harness: HarnessId,
    opts: &AskOpts,
    roots: &StoreRoots,
    args: &[String],
    limit: Duration,
    what: &str,
) -> Result<Vec<u8>, AskError> {
    preflight_exit(harness, opts, roots, args, limit, what)?.map_err(|failed| *failed)
}

/// [`preflight`], with `env` set as the run will set it (OpenCode's inline configuration, which
/// mukade adds to): what the command reads is then the run's own setup, not the caller's.
pub(crate) fn preflight_env(
    harness: HarnessId,
    opts: &AskOpts,
    roots: &StoreRoots,
    args: &[String],
    env: &[(String, String)],
    limit: Duration,
    what: &str,
) -> Result<Vec<u8>, AskError> {
    preflight_command(harness, opts, roots, args, env, limit, what)?.map_err(|failed| *failed)
}

/// [`preflight`], for a command whose failure can be an answer (Hermes's `config get` of a key
/// that is not set): `Ok(Err(..))` is the error of a command that ran and exited with a failure,
/// with what it printed on its standard error, as [`preflight`] would give it.
pub(crate) fn preflight_exit(
    harness: HarnessId,
    opts: &AskOpts,
    roots: &StoreRoots,
    args: &[String],
    limit: Duration,
    what: &str,
) -> Result<Result<Vec<u8>, Box<AskError>>, AskError> {
    preflight_command(harness, opts, roots, args, &[], limit, what)
}

/// [`preflight_exit`], with `env` set on the command after the stores.
fn preflight_command(
    harness: HarnessId,
    opts: &AskOpts,
    roots: &StoreRoots,
    args: &[String],
    env: &[(String, String)],
    limit: Duration,
    what: &str,
) -> Result<Result<Vec<u8>, Box<AskError>>, AskError> {
    let program = program(harness, opts);
    let mut command = Command::new(crate::exe::absolute_program(&program));
    command.args(args);
    roots.apply_to(harness, &mut command);
    command.envs(env.iter().map(|(key, value)| (key, value)));
    if let Some(cwd) = &opts.cwd {
        command.current_dir(cwd);
    }
    let shown = format!("{program} {}", args.join(" "));
    let failed = |kind, why: String| {
        AskError::new(
            kind,
            format!("--no-tools could not {what} ({shown}): {why}"),
        )
    };
    // The run's deadline, shared by its preflights; an adapter's command built outside a run
    // counts it from here.
    let left = RUN_ENDS
        .get()
        .or_else(|| Instant::now().checked_add(opts.timeout))
        .map(|ends| ends.saturating_duration_since(Instant::now()));
    if crate::exe::stop_requested() {
        return Err(failed(
            ErrorKind::Interrupted,
            "it was not started: mukade was asked to stop".into(),
        ));
    }
    if left.is_some_and(|left| left.is_zero()) {
        return Err(failed(
            ErrorKind::Timeout,
            format!(
                "it was not started: the run's deadline of {} had passed",
                deadline(opts.timeout)
            ),
        ));
    }
    let bound = left.filter(|left| *left < limit);
    let finished = crate::exe::run_stoppable(&mut command, None, bound.unwrap_or(limit))
        .map_err(|error| failed(ErrorKind::Spawn, error.to_string()))?;
    match finished.status {
        Some(status) if status.success() => Ok(Ok(finished.stdout)),
        Some(status) => {
            let stderr = String::from_utf8_lossy(&finished.stderr);
            Ok(Err(Box::new(failed(
                ErrorKind::Failed,
                format!("exited with {status}: {}", tail(&stderr)),
            ))))
        }
        None if finished.stopped => Err(failed(
            ErrorKind::Interrupted,
            "mukade was asked to stop".into(),
        )),
        None if bound.is_some() => Err(failed(
            ErrorKind::Timeout,
            format!(
                "it did not finish within the run's deadline of {}",
                deadline(opts.timeout)
            ),
        )),
        None => Err(failed(
            ErrorKind::Timeout,
            format!("it did not finish within {}", deadline(limit)),
        )),
    }
}

/// The program an adapter starts: the caller's executable, else the one mukade finds.
pub(crate) fn program(harness: HarnessId, opts: &AskOpts) -> String {
    crate::exe::resolve(harness, opts.exe.as_deref())
}

/// The prompt as the last argument, for a harness that does not read it on stdin: refused when it
/// would be read as an option, or when a Windows batch launcher could not pass it intact.
pub(crate) fn prompt_argument(program: &str, prompt: &str) -> Result<String, AskError> {
    if prompt.starts_with('-') {
        return Err(AskError::invalid(
            "this harness takes the prompt as an argument, and one that starts with '-' would be \
             read as an option",
        ));
    }
    if crate::exe::is_batch(program) && !crate::summary::batch_safe(prompt) {
        return Err(AskError::unsupported(format!(
            "this harness takes the prompt as an argument, and the batch launcher {program} cannot \
             pass it intact: it must be one line of ASCII letters, digits, spaces and .,;:() ; name \
             the harness's native executable"
        )));
    }
    Ok(prompt.to_string())
}

/// Read the answer `harness` printed when it ran `command`: `stdout`, and the content of the file
/// the command was told to write. The tokens are the run's own ([`AskCommand::counted`]), and an
/// ephemeral run names no session: the one the harness printed was not kept.
pub fn parse_answer(
    harness: HarnessId,
    command: &AskCommand,
    stdout: &str,
    output_file: Option<&str>,
    opts: &AskOpts,
) -> Result<Answer, String> {
    let mut answer = crate::harnesses::get(harness).parse_ask_reply(stdout, output_file, opts)?;
    answer.usage = match &command.counted {
        Counted::Run => answer.usage,
        Counted::Since(before) => answer.usage.since(before),
        Counted::Unknown => Usage::default(),
    };
    if opts.ephemeral {
        answer.session_id = None;
    }
    Ok(answer)
}

/// Send `prompt` to `harness`'s own binary, headless, and read its answer. `roots` points the
/// harness at its store (the harness's own variable is set when a root is given). Nothing is
/// started when an option is refused; a run that fails says why, with what the harness printed.
pub fn ask(
    harness: HarnessId,
    prompt: &str,
    roots: &StoreRoots,
    opts: &AskOpts,
) -> Result<AskReply, AskError> {
    let (prompt, opts) = &with_system(harness, prompt, opts);
    let adapter = checked(harness, prompt, opts)?;
    // The harness may run in another folder (`opts.cwd`): a relative store is this process's.
    let roots = &roots.absolute();
    if !adapter.can_ask() {
        // The adapter's refusal says why; it touches no folder.
        return Err(adapter
            .ask_command(prompt, opts, roots, Path::new(""))
            .err()
            .unwrap_or_else(|| AskError::unsupported(format!("{harness} cannot be asked"))));
    }
    let base = crate::portable::temp_dir().map_err(|error| {
        AskError::new(
            ErrorKind::Spawn,
            format!("could not prepare the run: {error}"),
        )
    })?;
    crate::summary::sweep_stale_runs(&base, RUN_PREFIX);
    let scratch = base.join(run_folder_name());
    std::fs::create_dir_all(&scratch).map_err(|error| {
        AskError::new(
            ErrorKind::Spawn,
            format!("could not make {}: {error}", scratch.display()),
        )
    })?;
    let result = ask_in(harness, prompt, roots, opts, &scratch);
    let _ = std::fs::remove_dir_all(&scratch);
    result
}

/// The prefix of an ask's folder under `mukade-data/tmp`: `ask-<pid>-<nanos>-<n>`.
pub(crate) const RUN_PREFIX: &str = "ask-";

fn run_folder_name() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|age| age.as_nanos())
        .unwrap_or_default();
    // The pid names the run's owner for the sweep; the counter keeps two runs of one process
    // (two threads of a library caller) apart.
    static RUNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{RUN_PREFIX}{}-{nanos}-{run}", std::process::id())
}

fn ask_in(
    harness: HarnessId,
    prompt: &str,
    roots: &StoreRoots,
    opts: &AskOpts,
    scratch: &Path,
) -> Result<AskReply, AskError> {
    let adapter = crate::harnesses::get(harness);
    // Building the command may run the harness already (`--no-tools` reads how it is set up):
    // that time is the run's too.
    let begun = Instant::now();
    let outer = RUN_ENDS.replace(begun.checked_add(opts.timeout));
    let command = adapter.ask_command(prompt, opts, roots, scratch);
    RUN_ENDS.set(outer);
    let command = command?;
    let shown = shown(&command, prompt);
    if crate::exe::stop_requested() {
        return Err(AskError::new(
            ErrorKind::Interrupted,
            format!("{shown} was not started: mukade was asked to stop"),
        ));
    }
    let Some(left) = opts
        .timeout
        .checked_sub(begun.elapsed())
        .filter(|left| !left.is_zero())
    else {
        return Err(AskError::new(
            ErrorKind::Timeout,
            format!(
                "{shown} was not started: preparing it took the whole {}",
                deadline(opts.timeout)
            ),
        ));
    };
    for (file, content) in &command.files {
        std::fs::write(file, content).map_err(|error| {
            AskError::new(
                ErrorKind::Spawn,
                format!("could not write {}: {error}", file.display()),
            )
        })?;
    }
    let mut process = Command::new(crate::exe::absolute_program(&command.program));
    process.args(&command.args);
    if let Some(cwd) = &opts.cwd {
        process.current_dir(cwd);
    }
    roots.apply_to(harness, &mut process);
    process.envs(command.env.iter().map(|(key, value)| (key, value)));
    let started = Instant::now();
    let began = std::time::SystemTime::now();
    let finished = crate::exe::run_stoppable(
        &mut process,
        command.stdin.as_deref().map(str::as_bytes),
        left,
    )
    .map_err(|error| AskError::new(ErrorKind::Spawn, format!("{shown}: {error}")))?;
    let stdout = String::from_utf8_lossy(&finished.stdout);
    let stderr = String::from_utf8_lossy(&finished.stderr);
    let written = command
        .output_file
        .as_deref()
        .and_then(|file| std::fs::read(file).ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    let parsed = parse_answer(harness, &command, &stdout, written.as_deref(), opts);
    // What the run left in the store goes whatever came of it.
    let leftover = adapter.after_ask(&command, opts, roots, &stdout, began);
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let failed = |kind: ErrorKind, message: String| AskError {
        leftover: leftover.clone(),
        ..AskError::new(kind, message)
    };
    let answer = match (finished.status, parsed) {
        (None, _) if finished.stopped => {
            return Err(failed(
                ErrorKind::Interrupted,
                format!("{shown} was stopped: mukade was asked to stop"),
            ));
        }
        (None, _) => {
            return Err(failed(
                ErrorKind::Timeout,
                format!("{shown} did not finish within {}", deadline(opts.timeout)),
            ));
        }
        (Some(status), parsed) if !status.success() => {
            // What the harness printed about the failure, then its stderr.
            let stderr = tail(&stderr);
            let said = match parsed {
                Err(reason) if stderr.is_empty() => reason,
                Err(reason) => format!("{reason} ({stderr})"),
                Ok(_) => stderr,
            };
            return Err(failed(
                ErrorKind::Failed,
                format!("{shown} exited with {status}: {said}"),
            ));
        }
        (Some(_), Err(reason)) => {
            let said = tail(&stderr);
            return Err(failed(
                ErrorKind::Answer,
                if said.is_empty() {
                    format!("{shown}: {reason}")
                } else {
                    format!("{shown}: {reason} ({said})")
                },
            ));
        }
        (Some(_), Ok(answer)) => answer,
    };
    let text = answer.text.trim().to_string();
    if text.is_empty() {
        // A harness that gives up without an error event says why on stderr, if anywhere.
        let said = tail(&stderr);
        return Err(failed(
            ErrorKind::Answer,
            if said.is_empty() {
                format!("{shown}: the harness returned no answer")
            } else {
                format!("{shown}: the harness returned no answer ({said})")
            },
        ));
    }
    Ok(AskReply {
        harness,
        harness_version: crate::exe::version_of(&command.program),
        text,
        session_id: answer.session_id,
        ephemeral: opts.ephemeral,
        model: opts.model.clone(),
        provider: opts.provider.clone(),
        reported_model: answer.model,
        reported_provider: answer.provider,
        usage: (!answer.usage.is_empty()).then_some(answer.usage),
        duration_ms,
        leftover,
    })
}

/// The command as an error names it: the prompt is not repeated. A harness that takes the prompt
/// as an argument (no stdin) has it last among the arguments equal to it; that one is shown as
/// `<prompt>`.
fn shown(command: &AskCommand, prompt: &str) -> String {
    let hidden = command
        .stdin
        .is_none()
        .then(|| command.args.iter().rposition(|arg| arg == prompt))
        .flatten();
    let mut words = vec![command.program.clone()];
    words.extend(command.args.iter().enumerate().map(|(at, arg)| {
        if Some(at) == hidden {
            "<prompt>".to_string()
        } else if arg.is_empty() || arg.contains(char::is_whitespace) {
            format!("{arg:?}")
        } else {
            arg.clone()
        }
    }));
    words.join(" ")
}

/// The last lines of what a harness printed on stderr, enough to say why it failed.
pub(crate) fn tail(stderr: &str) -> String {
    const KEEP: usize = 2000;
    let text = stderr.trim();
    if text.len() <= KEEP {
        return text.to_string();
    }
    let mut start = text.len() - KEEP;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    format!("…{}", &text[start..])
}

pub(crate) fn deadline(timeout: Duration) -> String {
    if timeout.as_secs() > 0 && timeout.subsec_nanos() == 0 {
        format!("{} s", timeout.as_secs())
    } else {
        format!("{timeout:?}")
    }
}

// --------------------------------------------------------------------------------------- remote

/// Default ceiling on MCP tool-calling rounds for `mukade ask remote --mcp`.
pub const DEFAULT_MAX_TOOL_ROUNDS: u32 = 20;
/// Maximum allowed value for `--max-tool-rounds`.
pub const MAX_TOOL_ROUNDS_LIMIT: u32 = 200;
/// Maximum tool calls accepted from the model in a single provider round.
pub const MAX_TOOL_CALLS_PER_ROUND: usize = 64;
/// Maximum total tool calls executed across an entire `mukade ask remote --mcp` run.
pub const MAX_TOOL_CALLS_PER_RUN: usize = 512;
/// Maximum cumulative encoded-file bytes (before base64) in one Vision run.
pub const MAX_VISION_BYTES: usize = 128 * 1024 * 1024;
/// Maximum size of a `--schema` or `--mcp` JSON input/file (1 MiB).
const MAX_CONFIG_BYTES: usize = 1024 * 1024;

/// One MCP server configured for `mukade ask remote --mcp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerSpec {
    /// Optional server label (from `mcpServers` map key or `"name"`), used for diagnostics.
    pub name: Option<String>,
    pub transport: McpTransport,
}

impl McpServerSpec {
    /// Convenience constructor for a keyless Streamable HTTP MCP endpoint.
    pub fn http(url: impl Into<String>) -> Self {
        Self {
            name: None,
            transport: McpTransport::Http {
                url: url.into(),
                bearer_env: None,
                headers_env: BTreeMap::new(),
                headers: BTreeMap::new(),
            },
        }
    }

    /// Convenience constructor for a local stdio MCP server process.
    pub fn stdio(command: impl Into<String>, args: Vec<String>) -> Self {
        Self {
            name: None,
            transport: McpTransport::Stdio {
                command: command.into(),
                args,
                env: BTreeMap::new(),
                cwd: None,
            },
        }
    }
}

/// How mukade connects to an MCP server during `mukade ask remote --mcp`.
#[derive(Clone, PartialEq, Eq)]
pub enum McpTransport {
    /// Streamable HTTP MCP endpoint (`http://` or `https://`).
    Http {
        url: String,
        /// Environment variable holding a Bearer token (never the raw token).
        bearer_env: Option<String>,
        /// Custom HTTP headers whose values come from environment variables (`Header -> ENV`).
        headers_env: BTreeMap<String, String>,
        /// Static custom HTTP headers (`Header -> value`).
        headers: BTreeMap<String, String>,
    },
    /// Local stdio MCP server spawned for the duration of this `ask`.
    Stdio {
        command: String,
        args: Vec<String>,
        /// Extra environment variables passed to the child process.
        env: BTreeMap<String, String>,
        /// Optional working directory for the child process.
        cwd: Option<PathBuf>,
    },
}

impl std::fmt::Debug for McpTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        struct RedactedMap<'a>(&'a BTreeMap<String, String>);
        impl std::fmt::Debug for RedactedMap<'_> {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_map()
                    .entries(self.0.keys().map(|k| (k, "[redacted]")))
                    .finish()
            }
        }
        match self {
            McpTransport::Http {
                url,
                bearer_env,
                headers_env,
                headers,
            } => f
                .debug_struct("Http")
                .field("url", &crate::bus::secrets::mask(url))
                .field("bearer_env", bearer_env)
                .field("headers_env", headers_env)
                .field("headers", &RedactedMap(headers))
                .finish(),
            McpTransport::Stdio {
                command,
                args,
                env,
                cwd,
            } => f
                .debug_struct("Stdio")
                .field("command", command)
                .field("args", args)
                .field("env", &RedactedMap(env))
                .field("cwd", cwd)
                .finish(),
        }
    }
}

/// Summary of one MCP tool invocation performed during `mukade ask remote --mcp`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RemoteToolCall {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    pub is_error: bool,
    pub duration_ms: u64,
    /// What the tool or Mukade answered the model when the call failed (`is_error`), cut to
    /// [`TOOL_ERROR_BYTES`], credentials masked. The output of a call that worked is not kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// The longest `error` a [`RemoteToolCall`] carries, in bytes.
pub const TOOL_ERROR_BYTES: usize = 1024;

fn read_bounded_config_file(path: &Path, what: &str) -> Result<String, AskError> {
    let safe_path = || crate::bus::secrets::mask(&path.to_string_lossy());
    let file = std::fs::File::open(path).map_err(|error| {
        AskError::invalid(format!(
            "could not read {what} file {}: {error}",
            safe_path()
        ))
    })?;
    let mut bytes = Vec::new();
    file.take((MAX_CONFIG_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| {
            AskError::invalid(format!(
                "could not read {what} file {}: {error}",
                safe_path()
            ))
        })?;
    if bytes.len() > MAX_CONFIG_BYTES {
        return Err(AskError::invalid(format!(
            "{what} file exceeds {} KiB",
            MAX_CONFIG_BYTES / 1024
        )));
    }
    let text = String::from_utf8(bytes)
        .map_err(|_| AskError::invalid(format!("{what} file is not UTF-8 text")))?;
    Ok(text.strip_prefix('\u{FEFF}').unwrap_or(&text).to_string())
}

/// Parse a `--schema` CLI argument: inline JSON if it starts with `{` or `[`, otherwise a file path.
pub fn parse_schema_input(raw: &str) -> Result<Value, AskError> {
    if raw.contains('\0') {
        return Err(AskError::invalid("--schema holds a NUL character"));
    }
    let trimmed = raw.trim().trim_start_matches('\u{FEFF}').trim();
    if trimmed.is_empty() {
        return Err(AskError::invalid("--schema is empty"));
    }
    let text = if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if trimmed.len() > MAX_CONFIG_BYTES {
            return Err(AskError::invalid(format!(
                "--schema exceeds {} KiB",
                MAX_CONFIG_BYTES / 1024
            )));
        }
        trimmed.to_string()
    } else {
        read_bounded_config_file(Path::new(trimmed), "--schema")?
    };
    let parsed: Value = serde_json::from_str(&text)
        .map_err(|error| AskError::invalid(format!("--schema is not valid JSON: {error}")))?;
    if !parsed.is_object() {
        return Err(AskError::invalid("--schema must be a JSON object"));
    }
    Ok(parsed)
}

/// Parse a `--mcp` CLI argument: a direct `http(s)://` URL, inline JSON starting with `{`, or a
/// path to a JSON config file (either `{"mcpServers": {...}}` or a single server object).
pub fn parse_mcp_input(raw: &str) -> Result<Vec<McpServerSpec>, AskError> {
    if raw.contains('\0') {
        return Err(AskError::invalid("--mcp holds a NUL character"));
    }
    let trimmed = raw.trim().trim_start_matches('\u{FEFF}').trim();
    if trimmed.is_empty() {
        return Err(AskError::invalid("--mcp is empty"));
    }
    let is_http_url = trimmed
        .get(..7)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("http://"))
        || trimmed
            .get(..8)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("https://"));
    if is_http_url {
        return Ok(vec![McpServerSpec::http(trimmed)]);
    }
    let text = if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if trimmed.len() > MAX_CONFIG_BYTES {
            return Err(AskError::invalid(format!(
                "--mcp exceeds {} KiB",
                MAX_CONFIG_BYTES / 1024
            )));
        }
        trimmed.to_string()
    } else if let Some(scheme_end) = trimmed.find("://")
        && scheme_end > 0
        && trimmed.as_bytes()[0].is_ascii_alphabetic()
        && trimmed[..scheme_end]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    {
        return Err(AskError::invalid(
            "MCP URL must start with https:// or http://",
        ));
    } else {
        read_bounded_config_file(Path::new(trimmed), "--mcp")?
    };
    let parsed: Value = serde_json::from_str(&text)
        .map_err(|error| AskError::invalid(format!("--mcp config is not valid JSON: {error}")))?;
    parse_mcp_json(&parsed)
}

fn parse_string_map(value: &Value, field: &str) -> Result<BTreeMap<String, String>, AskError> {
    let obj = value
        .as_object()
        .ok_or_else(|| AskError::invalid(format!("MCP '{field}' must be a JSON object")))?;
    let mut map = BTreeMap::new();
    for (k, v) in obj {
        let s = v.as_str().ok_or_else(|| {
            AskError::invalid(format!(
                "MCP '{field}.{}' must be a JSON string",
                crate::bus::secrets::mask(k)
            ))
        })?;
        map.insert(k.clone(), s.to_string());
    }
    Ok(map)
}

fn parse_mcp_server_entry(
    map_name: Option<&str>,
    value: &Value,
) -> Result<McpServerSpec, AskError> {
    let obj = value
        .as_object()
        .ok_or_else(|| AskError::invalid("MCP server entry must be a JSON object"))?;

    const ALLOWED: &[&str] = &[
        "type",
        "name",
        "url",
        "bearer_env",
        "headers_env",
        "headers",
        "command",
        "args",
        "env",
        "cwd",
    ];
    for key in obj.keys() {
        if !ALLOWED.contains(&key.as_str()) {
            return Err(AskError::invalid(format!(
                "unknown MCP server field '{}'",
                crate::bus::secrets::mask(key)
            )));
        }
        if key == "name" && map_name.is_some() {
            return Err(AskError::invalid(
                "MCP server inside 'mcpServers' uses its map key as its name; omit 'name'",
            ));
        }
    }

    let name = match (map_name, obj.get("name")) {
        (Some(key), _) => Some(key.to_string()),
        (None, Some(v)) => Some(
            v.as_str()
                .ok_or_else(|| AskError::invalid("MCP 'name' must be a string"))?
                .to_string(),
        ),
        (None, None) => None,
    };

    let explicit_type = match obj.get("type") {
        Some(v) => {
            let kind = v
                .as_str()
                .ok_or_else(|| AskError::invalid("MCP 'type' must be a string"))?;
            match kind {
                "http" | "streamable-http" => Some("http"),
                "stdio" => Some("stdio"),
                "sse" => {
                    return Err(AskError::unsupported(
                        "MCP legacy SSE transport is not supported; use streamable HTTP or stdio",
                    ));
                }
                _ => {
                    return Err(AskError::invalid(
                        "MCP 'type' must be 'http', 'streamable-http', or 'stdio'",
                    ));
                }
            }
        }
        None => None,
    };

    let has_url = obj.contains_key("url");
    let has_command = obj.contains_key("command");
    let has_http_only = obj.contains_key("bearer_env")
        || obj.contains_key("headers_env")
        || obj.contains_key("headers");
    let has_stdio_only =
        obj.contains_key("args") || obj.contains_key("env") || obj.contains_key("cwd");

    if has_url && has_command {
        return Err(AskError::invalid(
            "MCP server cannot specify both 'url' and 'command'",
        ));
    }

    let is_http = match explicit_type {
        Some("http") => {
            if !has_url {
                return Err(AskError::invalid("HTTP MCP server requires a 'url' field"));
            }
            true
        }
        Some("stdio") => {
            if !has_command {
                return Err(AskError::invalid(
                    "stdio MCP server requires a 'command' field",
                ));
            }
            false
        }
        _ if has_url => true,
        _ if has_command => false,
        _ => {
            return Err(AskError::invalid(
                "MCP server must specify either 'url' (HTTP) or 'command' (stdio)",
            ));
        }
    };

    if is_http {
        if has_command || has_stdio_only {
            return Err(AskError::invalid(
                "HTTP MCP server cannot specify stdio fields ('command', 'args', 'env', 'cwd')",
            ));
        }
        let url = obj
            .get("url")
            .and_then(Value::as_str)
            .ok_or_else(|| AskError::invalid("MCP 'url' must be a string"))?
            .to_string();
        let bearer_env = match obj.get("bearer_env") {
            Some(v) => Some(
                v.as_str()
                    .ok_or_else(|| AskError::invalid("MCP 'bearer_env' must be a string"))?
                    .to_string(),
            ),
            None => None,
        };
        let headers_env = match obj.get("headers_env") {
            Some(v) => parse_string_map(v, "headers_env")?,
            None => BTreeMap::new(),
        };
        let headers = match obj.get("headers") {
            Some(v) => parse_string_map(v, "headers")?,
            None => BTreeMap::new(),
        };
        Ok(McpServerSpec {
            name,
            transport: McpTransport::Http {
                url,
                bearer_env,
                headers_env,
                headers,
            },
        })
    } else {
        if has_url || has_http_only {
            return Err(AskError::invalid(
                "stdio MCP server cannot specify HTTP fields ('url', 'bearer_env', 'headers_env', 'headers')",
            ));
        }
        let command = obj
            .get("command")
            .and_then(Value::as_str)
            .ok_or_else(|| AskError::invalid("MCP 'command' must be a string"))?
            .to_string();
        let args = match obj.get("args") {
            Some(v) => v
                .as_array()
                .ok_or_else(|| AskError::invalid("MCP 'args' must be an array of strings"))?
                .iter()
                .map(|item| {
                    item.as_str()
                        .map(str::to_string)
                        .ok_or_else(|| AskError::invalid("MCP 'args' entries must be strings"))
                })
                .collect::<Result<Vec<_>, _>>()?,
            None => Vec::new(),
        };
        let env = match obj.get("env") {
            Some(v) => parse_string_map(v, "env")?,
            None => BTreeMap::new(),
        };
        let cwd = match obj.get("cwd") {
            Some(v) => {
                let path = v
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| AskError::invalid("MCP 'cwd' must be a non-empty string"))?;
                Some(PathBuf::from(path))
            }
            None => None,
        };
        Ok(McpServerSpec {
            name,
            transport: McpTransport::Stdio {
                command,
                args,
                env,
                cwd,
            },
        })
    }
}

/// Parse an MCP server config JSON value (`{"mcpServers": {...}}` or a single server object).
pub fn parse_mcp_json(value: &Value) -> Result<Vec<McpServerSpec>, AskError> {
    let obj = value
        .as_object()
        .ok_or_else(|| AskError::invalid("--mcp config must be a JSON object"))?;
    if let Some(servers_val) = obj.get("mcpServers") {
        if obj.len() > 1 {
            return Err(AskError::invalid(
                "--mcp config with 'mcpServers' cannot carry other top-level fields",
            ));
        }
        let servers_map = servers_val
            .as_object()
            .ok_or_else(|| AskError::invalid("MCP 'mcpServers' must be a JSON object"))?;
        if servers_map.is_empty() {
            return Err(AskError::invalid("MCP 'mcpServers' contains no servers"));
        }
        let mut specs = Vec::with_capacity(servers_map.len());
        for (name, entry) in servers_map {
            specs.push(parse_mcp_server_entry(Some(name), entry)?);
        }
        Ok(specs)
    } else {
        Ok(vec![parse_mcp_server_entry(None, value)?])
    }
}

#[cfg(any(feature = "remote", test))]
fn json_matches_type(value: &Value, expected: &str) -> bool {
    match expected {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "number" => value.is_number(),
        "integer" => {
            value.as_i64().is_some()
                || value.as_u64().is_some()
                || value
                    .as_f64()
                    .is_some_and(|f| f.is_finite() && f.fract() == 0.0)
        }
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        _ => true,
    }
}

/// Verify that `text` returned under `--schema` is valid JSON and satisfies the root schema's
/// top-level `type` (string or type-list) and `required` keys (when the root does not delegate
/// through `$ref`, `anyOf`, or `oneOf`).
#[cfg(any(feature = "remote", test))]
pub(crate) fn validate_json_against_schema(
    text: &str,
    schema: &Value,
    truncated: bool,
) -> Result<(), AskError> {
    let parsed: Value = serde_json::from_str(text).map_err(|_| {
        if truncated {
            AskError::new(
                ErrorKind::Answer,
                "the model stopped at its output limit before finishing the JSON answer; raise --max-tokens",
            )
        } else {
            AskError::new(
                ErrorKind::Answer,
                "the provider's answer is not valid JSON matching --schema",
            )
        }
    })?;
    let Some(schema_obj) = schema.as_object() else {
        return Ok(());
    };
    let skips_root_checks = schema_obj.contains_key("$ref")
        || schema_obj.contains_key("anyOf")
        || schema_obj.contains_key("oneOf");
    if skips_root_checks {
        return Ok(());
    }
    if let Some(type_val) = schema_obj.get("type") {
        match type_val {
            Value::String(expected) => {
                if !json_matches_type(&parsed, expected) {
                    return Err(AskError::new(
                        ErrorKind::Answer,
                        format!(
                            "the provider's JSON answer does not match --schema root type \"{expected}\""
                        ),
                    ));
                }
            }
            Value::Array(types) => {
                let expected: Vec<&str> = types.iter().filter_map(Value::as_str).collect();
                if !expected.is_empty() && !expected.iter().any(|ty| json_matches_type(&parsed, ty))
                {
                    return Err(AskError::new(
                        ErrorKind::Answer,
                        format!(
                            "the provider's JSON answer does not match --schema root type [{}]",
                            expected.join(", ")
                        ),
                    ));
                }
            }
            _ => {}
        }
    }
    if let (Value::Object(obj), Some(required)) = (
        &parsed,
        schema_obj.get("required").and_then(Value::as_array),
    ) {
        for key in required.iter().filter_map(Value::as_str) {
            if !obj.contains_key(key) {
                return Err(AskError::new(
                    ErrorKind::Answer,
                    format!(
                        "the provider's JSON answer is missing required field \"{key}\" from --schema"
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// What the caller asks a remote API endpoint for (`mukade ask remote`).
///
/// Target an endpoint either by a saved profile name (`endpoint`, from `<data dir>/endpoints.json`),
/// or directly with `base_url` and `model` (ad-hoc, protocol defaulting to `openai-chat`).
/// When `endpoint` is set, `model`, `max_tokens` and `output_field` override the profile's values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteAskOpts {
    /// Saved endpoint profile name from `<data dir>/endpoints.json`.
    pub endpoint: Option<String>,
    /// Direct endpoint base URL (ad-hoc mode; mutually exclusive with `endpoint`).
    pub base_url: Option<String>,
    /// Wire protocol (see `mukade endpoints protocols`); defaults to `openai-chat`
    /// in ad-hoc mode, refused alongside `endpoint`.
    pub protocol: Option<String>,
    /// Model id (required in ad-hoc mode; overrides the profile's model when set with `endpoint`).
    pub model: Option<String>,
    /// Environment variable holding the API key (ad-hoc mode; refused alongside `endpoint`).
    pub key_env: Option<String>,
    /// Reasoning effort keyword (`zero`, `none`, `low`, `medium`, `high`, `xhigh`, `max`, `minimal`).
    pub effort: Option<String>,
    /// Optional system instruction sent ahead of the prompt.
    pub system: Option<String>,
    /// Output token limit (`None`: the profile's `max_output`, or the provider's default in ad-hoc
    /// mode).
    pub max_tokens: Option<u32>,
    /// Output limit field name for `openai-chat` (`max_tokens` or `max_completion_tokens`).
    pub output_field: Option<String>,
    /// Optional strict JSON Schema object for structured output (`--schema`).
    pub schema: Option<Value>,
    /// Optional schema name (`--schema-name`; defaults to `"response"` when `schema` is set).
    pub schema_name: Option<String>,
    /// Optional per-call choice of structured output mechanism.
    pub schema_mode: Option<String>,
    /// MCP servers whose tools are exposed to the model in a tool-calling loop (`--mcp`).
    pub mcp_servers: Vec<McpServerSpec>,
    /// Allow inline PNG/JPEG MCP results to reach this endpoint for this run only.
    pub vision: bool,
    /// Optional lower cumulative image budget, before base64 encoding.
    pub max_vision_bytes: Option<usize>,
    /// Ceiling on MCP tool-calling rounds (`None`: [`DEFAULT_MAX_TOOL_ROUNDS`]).
    pub max_tool_rounds: Option<u32>,
    /// The deadline of the request. [`Duration::MAX`] sets none.
    pub timeout: Duration,
}

impl Default for RemoteAskOpts {
    fn default() -> Self {
        Self {
            endpoint: None,
            base_url: None,
            protocol: None,
            model: None,
            key_env: None,
            effort: None,
            system: None,
            max_tokens: None,
            output_field: None,
            schema: None,
            schema_name: None,
            schema_mode: None,
            mcp_servers: Vec::new(),
            vision: false,
            max_vision_bytes: None,
            max_tool_rounds: None,
            timeout: DEFAULT_TIMEOUT,
        }
    }
}

/// What a remote API endpoint answered, in the `mukade.ask/1` shape.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RemoteAskReply {
    /// Always `"remote"`.
    pub harness: &'static str,
    pub harness_version: Option<String>,
    /// The text of the final answer.
    pub text: String,
    /// Always `None`: remote calls are stateless.
    pub session_id: Option<String>,
    /// Always `true`: nothing is kept in a local store.
    pub ephemeral: bool,
    /// The model id sent to the endpoint.
    pub model: Option<String>,
    /// The profile name when `--endpoint` was used, else the wire protocol.
    pub provider: Option<String>,
    /// The model the endpoint reports answering with, when it reports one.
    pub reported_model: Option<String>,
    pub reported_provider: Option<String>,
    /// The tokens the endpoint reported, when it reported any.
    pub usage: Option<Usage>,
    /// How long the request took.
    pub duration_ms: u64,
    /// Always `None`: remote calls leave no local session behind.
    pub leftover: Option<String>,
    /// The saved profile name when `--endpoint` was used.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    /// The wire protocol used (see `mukade endpoints protocols`).
    pub protocol: String,
    /// Whether the model stopped at its output token limit.
    pub truncated: bool,
    /// Number of MCP tool-calling rounds executed (present only when `--mcp` was used).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_rounds: Option<u32>,
    /// Summary of MCP tool calls executed (omitted when none were called).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<RemoteToolCall>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub structured_via: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

#[cfg(feature = "remote")]
pub(crate) fn map_provider_error(error: crate::chat::remote::ProviderError) -> AskError {
    use crate::chat::remote::ProviderError;
    let kind = match &error {
        ProviderError::Timeout => ErrorKind::Timeout,
        ProviderError::BadResponse(_) | ProviderError::Empty { .. } => ErrorKind::Answer,
        ProviderError::Http { .. } | ProviderError::Transport(_) | ProviderError::Other(_) => {
            ErrorKind::Failed
        }
    };
    AskError::new(kind, error.to_string())
}

#[cfg(feature = "remote")]
pub(crate) fn map_chat_error(error: crate::bus::ChatError) -> AskError {
    let kind = match error.code.as_str() {
        "unsupported" => ErrorKind::Unsupported,
        "invalid_endpoint"
        | "unknown_endpoint"
        | "endpoints_unreadable"
        | "data_folder_refused"
        | "key_missing"
        | "key_unusable"
        | "vault_locked"
        | "vault_unreadable"
        | "invalid_arguments" => ErrorKind::Invalid,
        _ => ErrorKind::Failed,
    };
    AskError::new(kind, error.message)
}

#[cfg(feature = "remote")]
pub(crate) struct ResolvedRemote {
    pub endpoint_name: Option<String>,
    pub variant: Option<crate::chat::remote::registry::Variant>,
    pub schema_mode: Option<crate::chat::remote::plan::SchemaMode>,
    pub protocol: crate::chat::remote::Protocol,
    pub base_url: String,
    pub model: Option<String>,
    pub key_env: Option<String>,
    /// The saved profile's key, when it lives in the vault.
    pub key: Option<crate::chat::remote::profile::Secret>,
    pub context_window: Option<u32>,
    pub max_output: Option<u32>,
    pub output_field: Option<crate::chat::remote::OutputField>,
    /// The saved profile's fields for every request body.
    pub extra_body: Option<crate::chat::remote::profile::ExtraBody>,
    /// Where the saved profile sends the system prompt.
    pub system_mode: Option<crate::chat::remote::plan::SystemMode>,
}

#[cfg(feature = "remote")]
impl ResolvedRemote {
    /// The key: the vault's, or the one read now from the variable the target names.
    pub(crate) fn read_key(&self) -> Result<Option<String>, AskError> {
        match &self.key {
            Some(key) => Ok(Some(key.expose().to_string())),
            None => crate::chat::remote::profile::read_key(self.key_env.as_deref(), |name| {
                std::env::var(name).ok()
            })
            .map_err(map_chat_error),
        }
    }
}

/// Resolve a remote target from either a saved profile (`endpoint`) or direct flags (`base_url`,
/// `protocol`, `key_env`). When `data_dir` is `None`, saved profiles load from
/// `crate::chat::lifecycle::Paths::from_env()`.
#[cfg(feature = "remote")]
pub(crate) fn resolve_remote_target(
    data_dir: Option<&Path>,
    endpoint: Option<&str>,
    base_url: Option<&str>,
    protocol: Option<&str>,
    key_env: Option<&str>,
) -> Result<ResolvedRemote, AskError> {
    use crate::chat::remote::{Endpoints, Protocol, profile};
    match (endpoint, base_url) {
        (Some(_), Some(_)) => Err(AskError::invalid("use --endpoint or --base-url, not both")),
        (None, None) => Err(AskError::invalid(
            "name a saved profile with --endpoint <name> or an endpoint address with --base-url <url>",
        )),
        (Some(name), None) => {
            if protocol.is_some() || key_env.is_some() {
                return Err(AskError::invalid(
                    "--protocol and --key-env belong to the saved profile; use --base-url for an \
                     ad-hoc call or update the profile with `mukade endpoints add --replace`",
                ));
            }
            if !profile::valid_name(name) {
                return Err(AskError::invalid(
                    "the endpoint name given is not one: a-z, 0-9, - and _, at most 32 characters, not all",
                ));
            }
            let dir = match data_dir {
                Some(dir) => dir.to_path_buf(),
                None => {
                    crate::chat::lifecycle::Paths::from_env()
                        .map_err(map_chat_error)?
                        .data_dir
                }
            };
            let profiles = Endpoints::load(&dir).map_err(map_chat_error)?;
            let profile = profiles.get(name).map_err(map_chat_error)?;
            profile.check_request_fields().map_err(map_chat_error)?;
            Ok(ResolvedRemote {
                endpoint_name: Some(name.to_string()),
                variant: profile
                    .registry
                    .as_ref()
                    .and_then(|id| crate::chat::remote::registry::local_variant(&dir, id)),
                schema_mode: profile.schema_mode,
                protocol: profile.protocol,
                base_url: profile.base_url.clone(),
                model: Some(profile.model.clone()),
                key_env: profile.key_env.clone(),
                key: profile.key.clone(),
                context_window: Some(profile.context_window),
                max_output: Some(profile.max_output),
                output_field: profile.output_field,
                extra_body: profile.extra_body.clone(),
                system_mode: profile.system_mode,
            })
        }
        (None, Some(url)) => {
            let protocol = match protocol {
                Some(text) => Protocol::parse(text).ok_or_else(|| {
                    AskError::invalid(format!(
                        "--protocol takes one of {}",
                        Protocol::ALL.map(Protocol::as_str).join(", ")
                    ))
                })?,
                None => Protocol::OpenaiChat,
            };
            profile::check_key_env(protocol, key_env).map_err(map_chat_error)?;
            let base_url = profile::check_base_url(protocol, url, key_env.is_some())
                .map_err(map_chat_error)?;
            Ok(ResolvedRemote {
                endpoint_name: None,
                variant: None,
                schema_mode: None,
                protocol,
                base_url,
                model: None,
                key_env: key_env.map(str::to_string),
                key: None,
                context_window: None,
                max_output: None,
                output_field: None,
                extra_body: None,
                system_mode: None,
            })
        }
    }
}

/// Async wrapper around [`resolve_remote_target`] that offloads saved-profile filesystem I/O onto
/// Tokio's blocking pool so async callers never block an executor worker thread.
#[cfg(feature = "remote")]
pub(crate) async fn resolve_remote_target_async(
    data_dir: Option<&Path>,
    endpoint: Option<&str>,
    base_url: Option<&str>,
    protocol: Option<&str>,
    key_env: Option<&str>,
) -> Result<ResolvedRemote, AskError> {
    if endpoint.is_some() && base_url.is_none() {
        let data_dir = data_dir.map(Path::to_path_buf);
        let endpoint = endpoint.map(str::to_string);
        let protocol = protocol.map(str::to_string);
        let key_env = key_env.map(str::to_string);
        return tokio::task::spawn_blocking(move || {
            resolve_remote_target(
                data_dir.as_deref(),
                endpoint.as_deref(),
                None,
                protocol.as_deref(),
                key_env.as_deref(),
            )
        })
        .await
        .map_err(|error| {
            AskError::new(
                ErrorKind::Spawn,
                format!("could not read endpoint profile: {error}"),
            )
        })?;
    }
    resolve_remote_target(data_dir, endpoint, base_url, protocol, key_env)
}

#[cfg(feature = "remote")]
fn provider_usage_to_ask(u: crate::chat::remote::Usage) -> Usage {
    let cache_read = u.cached_tokens;
    let cache_write = u.cache_creation_tokens;
    let input_tokens = u.prompt_tokens.map(|total| {
        total
            .saturating_sub(cache_read.unwrap_or(0))
            .saturating_sub(cache_write.unwrap_or(0))
    });
    Usage {
        input_tokens,
        output_tokens: u.completion_tokens,
        cache_read_tokens: cache_read,
        cache_write_tokens: cache_write,
        reasoning_tokens: u.reasoning_tokens,
        cost_usd: None,
    }
}

#[cfg(feature = "remote")]
fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// What a remote `--mcp` run has done so far: kept outside the loop so a run that fails (out of
/// rounds, past its deadline, a tool's server gone) still reports what it spent and called.
#[cfg(feature = "remote")]
#[derive(Default)]
struct LoopProgress {
    usage: Usage,
    rounds: u32,
    calls: Vec<RemoteToolCall>,
    reported_model: Option<String>,
}

#[cfg(feature = "remote")]
impl LoopProgress {
    /// The fields of the `mukade.ask/1` failure object that say what the run did.
    fn partial(&self, duration_ms: u64) -> serde_json::Map<String, Value> {
        let mut fields = serde_json::Map::new();
        if !self.usage.is_empty() {
            fields.insert("usage".into(), serde_json::json!(self.usage));
        }
        fields.insert("tool_rounds".into(), self.rounds.into());
        if !self.calls.is_empty() {
            fields.insert("tool_calls".into(), serde_json::json!(self.calls));
        }
        fields.insert("duration_ms".into(), duration_ms.into());
        fields
    }
}

/// Replace a tool's answer that takes more than the `room` left in the context window with a note
/// to the model, so that the next request still fits.
#[cfg(feature = "remote")]
fn keep_within(
    room: &mut u64,
    result: &mut crate::chat::remote::ToolResult,
    record: &mut RemoteToolCall,
) {
    use crate::chat::remote::context::estimate;
    let tokens = estimate(&result.content);
    let note = format!(
        "Error: the tool ran, but its answer takes about {tokens} tokens and this conversation has \
         room for {room}. Ask for less, or answer with what you have."
    );
    // Holding back an answer shorter than the note would save nothing.
    if tokens > *room && note.len() < result.content.len() {
        result.content = note;
        record.is_error = true;
        record.error = Some(result.content.clone());
    }
    *room = room.saturating_sub(estimate(&result.content));
}

#[cfg(feature = "remote")]
async fn run_mcp_loop(
    model: &crate::chat::remote::Model,
    pool: &crate::chat::remote::mcp::McpPool,
    conversation: &mut crate::chat::remote::Conversation,
    max_rounds: u32,
    deadline: Option<tokio::time::Instant>,
    cancel: Option<&tokio_util::sync::CancellationToken>,
    progress: &mut LoopProgress,
) -> Result<crate::chat::remote::Reply, AskError> {
    use crate::chat::remote::TurnOutcome;
    use crate::chat::remote::mcp::with_deadline_or_cancel;

    let mut told_full = false;
    loop {
        let outcome =
            with_deadline_or_cancel(deadline, cancel, "remote request", model.step(conversation))
                .await?
                .map_err(|error| {
                    if let Some(usage) = error.usage() {
                        progress.usage.add(&provider_usage_to_ask(usage));
                    }
                    map_provider_error(error)
                })?;
        match outcome {
            TurnOutcome::Final(mut reply) => {
                progress.usage.add(&provider_usage_to_ask(reply.usage));
                if reply.reported_model.is_none() {
                    reply.reported_model = progress.reported_model.take();
                }
                return Ok(reply);
            }
            TurnOutcome::ToolCalls {
                calls,
                reported_model,
                usage,
            } => {
                progress.usage.add(&provider_usage_to_ask(usage));
                if reported_model.is_some() {
                    progress.reported_model = reported_model;
                }
                if progress.rounds >= max_rounds {
                    return Err(AskError::new(
                        ErrorKind::Answer,
                        format!(
                            "the model did not finish after {max_rounds} tool round(s); raise --max-tool-rounds"
                        ),
                    ));
                }
                if calls.len() > MAX_TOOL_CALLS_PER_ROUND {
                    return Err(AskError::new(
                        ErrorKind::Answer,
                        format!(
                            "the model requested {} tool calls in one round (limit {MAX_TOOL_CALLS_PER_ROUND})",
                            calls.len()
                        ),
                    ));
                }
                if progress.calls.len().saturating_add(calls.len()) > MAX_TOOL_CALLS_PER_RUN {
                    return Err(AskError::new(
                        ErrorKind::Answer,
                        format!(
                            "the model exceeded {MAX_TOOL_CALLS_PER_RUN} total tool calls in one run"
                        ),
                    ));
                }
                // Validate the entire batch before a single tool can have side effects.
                let mut ids = std::collections::HashSet::with_capacity(calls.len());
                if calls.iter().any(|call| {
                    call.call_id.trim().is_empty() || !ids.insert(call.call_id.as_str())
                }) {
                    return Err(AskError::new(
                        ErrorKind::Answer,
                        "the model returned a blank or duplicate tool call ID in one round",
                    ));
                }
                let call_leaks_secret = calls.iter().any(|call| {
                    pool.contains_secret(&call.call_id)
                        || pool.contains_secret(&call.name)
                        || serde_json::to_string(&call.arguments)
                            .is_ok_and(|raw| pool.contains_secret(&raw))
                });
                if call_leaks_secret {
                    return Err(AskError::new(
                        ErrorKind::Answer,
                        "the model attempted to pass a configured credential in a tool call and the run was withheld",
                    ));
                }
                // The tokens the answers of this round may add. Unknown without a window or a count.
                let mut room =
                    conversation
                        .budget
                        .zip(usage.prompt_tokens)
                        .map(|(budget, read)| {
                            budget.saturating_sub(read + usage.completion_tokens.unwrap_or(0))
                        });
                let full = room == Some(0);
                if full && told_full {
                    return Err(AskError::new(
                        ErrorKind::Answer,
                        "the tool answers filled the model's context window and the model kept calling tools",
                    ));
                }
                told_full = full;
                progress.rounds += 1;
                let mut results = Vec::with_capacity(calls.len());
                for call in &calls {
                    let mut images = Vec::new();
                    let (mut result, mut record) = pool
                        .call_with_images(
                            call,
                            deadline,
                            cancel,
                            conversation.vision.as_ref().map(|_| &mut images),
                        )
                        .await?;
                    if let Some(room) = &mut room {
                        keep_within(room, &mut result, &mut record);
                    }
                    progress.calls.push(record);
                    if let Some(vision) = &mut conversation.vision {
                        with_deadline_or_cancel(
                            deadline,
                            cancel,
                            "MCP image validation",
                            vision.add(call, images),
                        )
                        .await??;
                    }
                    results.push(result);
                }
                conversation.push_tool_results(results);
            }
        }
    }
}

/// Ask the selected remote adapter for one answer. Structured output and
/// multi-round MCP tool calls depend on the protocol and model.
#[cfg(feature = "remote")]
pub async fn ask_remote_async(
    prompt: &str,
    data_dir: Option<&Path>,
    opts: &RemoteAskOpts,
) -> Result<RemoteAskReply, AskError> {
    ask_remote_cancellable(prompt, data_dir, opts, None).await
}

#[cfg(feature = "remote")]
pub(crate) async fn ask_remote_cancellable(
    prompt: &str,
    data_dir: Option<&Path>,
    opts: &RemoteAskOpts,
    cancel: Option<&tokio_util::sync::CancellationToken>,
) -> Result<RemoteAskReply, AskError> {
    use crate::chat::remote::{
        Context, DEFAULT_SCHEMA_NAME, Model, OutputField, ResponseSchema, Turn, TurnRole, mcp,
        profile, provider,
    };
    if prompt.trim().is_empty() {
        return Err(AskError::invalid("the prompt is empty"));
    }
    if prompt.contains('\0') {
        return Err(AskError::invalid("the prompt holds a NUL character"));
    }
    if opts
        .system
        .as_deref()
        .is_some_and(|text| text.contains('\0'))
    {
        return Err(AskError::invalid("the system prompt holds a NUL character"));
    }
    if opts.timeout.is_zero() {
        return Err(AskError::invalid("the deadline is zero"));
    }
    if opts.max_tokens == Some(0) {
        return Err(AskError::invalid("--max-tokens must be at least 1"));
    }
    if opts.schema_name.is_some() && opts.schema.is_none() {
        return Err(AskError::invalid("--schema-name requires --schema"));
    }
    let response_schema = match &opts.schema {
        Some(schema) => {
            if !schema.is_object() {
                return Err(AskError::invalid("--schema must be a JSON object"));
            }
            let name = opts.schema_name.as_deref().unwrap_or(DEFAULT_SCHEMA_NAME);
            if !provider::valid_schema_name(name) {
                return Err(AskError::invalid(
                    "--schema-name takes 1 to 64 ASCII letters, digits, '-' or '_'",
                ));
            }
            Some(ResponseSchema {
                name: name.to_string(),
                schema: schema.clone(),
            })
        }
        None => None,
    };
    if opts.vision && opts.mcp_servers.is_empty() {
        return Err(AskError::invalid("--vision requires --mcp"));
    }
    if let Some(bytes) = opts.max_vision_bytes {
        if !opts.vision {
            return Err(AskError::invalid("--max-vision-bytes requires --vision"));
        }
        if !(1..=MAX_VISION_BYTES).contains(&bytes) {
            return Err(AskError::invalid(format!(
                "--max-vision-bytes takes a whole number from 1 to {MAX_VISION_BYTES}"
            )));
        }
    }
    if opts.max_tool_rounds.is_some() && opts.mcp_servers.is_empty() {
        return Err(AskError::invalid("--max-tool-rounds requires --mcp"));
    }
    if let Some(rounds) = opts.max_tool_rounds
        && (rounds == 0 || rounds > MAX_TOOL_ROUNDS_LIMIT)
    {
        return Err(AskError::invalid(format!(
            "--max-tool-rounds takes a whole number from 1 to {MAX_TOOL_ROUNDS_LIMIT}"
        )));
    }
    if let Some(effort) = &opts.effort
        && !provider::valid_effort(effort)
    {
        // Never echo the raw value: a caller may have mistyped an API key here.
        return Err(AskError::invalid(format!(
            "unsupported --effort for remote (must be one of {})",
            provider::EFFORTS.join(", ")
        )));
    }
    let resolved = resolve_remote_target_async(
        data_dir,
        opts.endpoint.as_deref(),
        opts.base_url.as_deref(),
        opts.protocol.as_deref(),
        opts.key_env.as_deref(),
    )
    .await?;
    let model_id = match (&opts.model, resolved.model.clone()) {
        (Some(explicit), _) => {
            profile::check_target_model(resolved.protocol, explicit).map_err(map_chat_error)?
        }
        (None, Some(from_profile)) => from_profile,
        (None, None) => {
            return Err(AskError::invalid("an ad-hoc remote ask needs --model <id>"));
        }
    };
    let output_field = match &opts.output_field {
        Some(text) => Some(OutputField::parse(text).ok_or_else(|| {
            AskError::invalid("--output-field takes max_tokens or max_completion_tokens")
        })?),
        None => resolved.output_field,
    };
    profile::check_output_field(resolved.protocol, output_field).map_err(map_chat_error)?;
    let max_tokens = opts.max_tokens.or(resolved.max_output);
    use crate::chat::remote::plan;
    // A one-off model override must not inherit another model's capabilities.
    let variant = resolved
        .variant
        .as_ref()
        .filter(|v| v.reference.model == model_id);
    let context_window = resolved
        .context_window
        .filter(|_| resolved.model.as_deref() == Some(model_id.as_str()));
    let mode = plan::schema_mode(opts, resolved.protocol, resolved.schema_mode, variant)?;
    let warnings = variant
        .map(|v| plan::warnings(v, opts, max_tokens))
        .unwrap_or_default();
    if opts.output_field.is_some() && max_tokens.is_none() {
        return Err(AskError::invalid(
            "--output-field names the output limit field and requires --max-tokens (or a saved profile)",
        ));
    }
    let key = resolved.read_key()?;
    let llm_key_for_mcp = (!opts.mcp_servers.is_empty())
        .then(|| key.clone())
        .flatten();
    let model = Model::for_target(
        resolved.protocol,
        &resolved.base_url,
        &model_id,
        key,
        output_field,
        opts.timeout,
    )
    .map_err(map_provider_error)?
    .with_schema_mode(mode)
    .with_extra_body(resolved.extra_body.clone())
    .with_system_mode(resolved.system_mode);
    model
        .validate_options(
            !opts.mcp_servers.is_empty(),
            max_tokens,
            opts.effort.as_deref(),
            response_schema.is_some(),
        )
        .map_err(AskError::unsupported)?;
    let context = Context {
        system: opts.system.clone().unwrap_or_default(),
        turns: vec![Turn {
            role: TurnRole::User,
            text: prompt.to_string(),
        }],
        first_event: None,
        last_event: None,
        events: 1,
        estimated_tokens: 0,
    };
    let started = Instant::now();
    let deadline = (opts.timeout != Duration::MAX)
        .then(|| tokio::time::Instant::now().checked_add(opts.timeout))
        .flatten();
    let (reply, usage, progress) = if opts.mcp_servers.is_empty() {
        let reply = mcp::with_deadline_or_cancel(
            deadline,
            cancel,
            "remote request",
            model.ask_with_schema(
                &context,
                max_tokens,
                opts.effort.as_deref(),
                response_schema.as_ref(),
            ),
        )
        .await?
        .map_err(map_provider_error)?;
        let usage = provider_usage_to_ask(reply.usage);
        (reply, usage, None)
    } else {
        let max_rounds = opts.max_tool_rounds.unwrap_or(DEFAULT_MAX_TOOL_ROUNDS);
        let pool = mcp::McpPool::connect(
            &opts.mcp_servers,
            resolved.key_env.as_deref(),
            llm_key_for_mcp.as_deref(),
            deadline,
            cancel,
        )
        .await?;
        let mut progress = LoopProgress::default();
        let outcome = match model
            .start_conversation(
                &context,
                pool.tools(),
                max_tokens,
                opts.effort.as_deref(),
                response_schema.as_ref(),
            )
            .map_err(map_provider_error)
        {
            Ok(mut conversation) => {
                conversation.budget = context_window.map(|window| {
                    crate::chat::remote::context::history_budget(
                        "",
                        window,
                        max_tokens.unwrap_or(0),
                    )
                });
                if opts.vision {
                    conversation.vision = Some(crate::chat::remote::vision::Vision::new(
                        opts.max_vision_bytes.unwrap_or(MAX_VISION_BYTES),
                    ));
                }
                run_mcp_loop(
                    &model,
                    &pool,
                    &mut conversation,
                    max_rounds,
                    deadline,
                    cancel,
                    &mut progress,
                )
                .await
            }
            Err(error) => Err(error),
        };
        let leaked_mcp_secret = outcome
            .as_ref()
            .is_ok_and(|reply| pool.contains_secret(&reply.text));
        pool.close().await;
        let with_partial = |error: AskError| AskError {
            partial: Some(Box::new(progress.partial(elapsed_ms(started)))),
            ..error
        };
        let reply = outcome.map_err(with_partial)?;
        if leaked_mcp_secret && !reply.withheld {
            return Err(with_partial(AskError::new(
                ErrorKind::Answer,
                "the answer contained a configured MCP credential and was withheld",
            )));
        }
        let usage = progress.usage.clone();
        (reply, usage, Some(progress))
    };
    let duration_ms = elapsed_ms(started);
    // A run with `--mcp` that fails after its loop still says what it spent and called.
    let fail = |error: AskError| match &progress {
        Some(progress) => AskError {
            partial: Some(Box::new(progress.partial(duration_ms))),
            ..error
        },
        None => error,
    };
    if reply.withheld {
        return Err(fail(AskError::new(
            ErrorKind::Answer,
            if opts.vision {
                "the provider returned a credential or image data and the answer was withheld"
            } else {
                "the answer contained the configured API key and was withheld"
            },
        )));
    }
    let text = reply.text.trim().to_string();
    if text.is_empty() {
        return Err(fail(AskError::new(
            ErrorKind::Answer,
            "the provider returned no answer",
        )));
    }
    if let Some(schema) = &opts.schema {
        validate_json_against_schema(&text, schema, reply.truncated).map_err(fail)?;
    }
    let tool_rounds = progress.as_ref().map(|progress| progress.rounds);
    let tool_calls = progress.map(|progress| progress.calls).unwrap_or_default();
    let protocol = resolved.protocol.as_str().to_string();
    let provider = Some(
        resolved
            .endpoint_name
            .clone()
            .unwrap_or_else(|| protocol.clone()),
    );
    Ok(RemoteAskReply {
        harness: crate::chat::remote::HARNESS,
        harness_version: None,
        text,
        session_id: None,
        ephemeral: true,
        model: Some(model_id),
        provider,
        reported_model: reply.reported_model,
        reported_provider: reply.reported_provider,
        usage: (!usage.is_empty()).then_some(usage),
        duration_ms,
        leftover: None,
        endpoint: resolved.endpoint_name,
        structured_via: mode.map(|m| m.as_str()),
        warnings,
        protocol,
        truncated: reply.truncated,
        tool_rounds,
        tool_calls,
    })
}

/// Send one `prompt` to a remote API endpoint synchronously. For async callers already inside a
/// Tokio runtime, call [`ask_remote_async`].
#[cfg(feature = "remote")]
pub fn ask_remote(
    prompt: &str,
    data_dir: Option<&Path>,
    opts: &RemoteAskOpts,
) -> Result<RemoteAskReply, AskError> {
    block_on_remote_ask(ask_remote_async(prompt, data_dir, opts))
}

/// Run either the synchronous API or the CLI's cancellation-aware ask.
#[cfg(feature = "remote")]
pub(crate) fn block_on_remote_ask(
    ask: impl std::future::Future<Output = Result<RemoteAskReply, AskError>>,
) -> Result<RemoteAskReply, AskError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| {
            AskError::new(
                ErrorKind::Spawn,
                format!("could not start runtime: {error}"),
            )
        })?;
    let result = runtime.block_on(ask);
    if matches!(&result, Err(error) if matches!(error.kind, ErrorKind::Timeout | ErrorKind::Interrupted))
    {
        // The MCP pool has already closed. Dropping this runtime normally would
        // still wait for abandoned CPU work (caption masking or image decoding).
        // Such tasks own only bounded inputs and cannot issue another request.
        runtime.shutdown_background();
    }
    result
}

#[cfg(not(feature = "remote"))]
pub fn ask_remote(
    _prompt: &str,
    _data_dir: Option<&Path>,
    _opts: &RemoteAskOpts,
) -> Result<RemoteAskReply, AskError> {
    Err(AskError::unsupported(
        "this mukade was built without remote endpoints (the cargo feature remote)",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "remote")]
    #[test]
    fn stopping_a_remote_ask_does_not_wait_for_abandoned_blocking_work() {
        for kind in [ErrorKind::Interrupted, ErrorKind::Timeout] {
            let (release, wait) = std::sync::mpsc::channel();
            let (started, ready) = tokio::sync::oneshot::channel();
            let result = block_on_remote_ask(async move {
                tokio::task::spawn_blocking(move || {
                    started.send(()).unwrap();
                    let _ = wait.recv_timeout(Duration::from_secs(5));
                });
                ready.await.unwrap();
                Err(AskError::new(kind, "stopped"))
            });
            assert_eq!(result.unwrap_err().kind, kind);
            // The worker is still waiting for us when the caller regains control.
            release.send(()).unwrap();
        }
    }

    #[test]
    fn usage_sums_what_either_side_reports_and_keeps_absent_counts_absent() {
        let mut total = Usage::default();
        assert!(total.is_empty());
        total.add(&Usage {
            input_tokens: Some(10),
            output_tokens: Some(5),
            cost_usd: Some(0.25),
            ..Usage::default()
        });
        total.add(&Usage {
            input_tokens: Some(3),
            cache_read_tokens: Some(7),
            cost_usd: Some(0.5),
            ..Usage::default()
        });
        assert_eq!(
            total,
            Usage {
                input_tokens: Some(13),
                output_tokens: Some(5),
                cache_read_tokens: Some(7),
                cache_write_tokens: None,
                reasoning_tokens: None,
                cost_usd: Some(0.75),
            }
        );
    }

    #[test]
    fn usage_since_a_running_total_is_the_difference_never_below_zero() {
        let now = Usage {
            input_tokens: Some(30),
            output_tokens: Some(12),
            cache_read_tokens: Some(16),
            cache_write_tokens: None,
            reasoning_tokens: Some(4),
            cost_usd: Some(0.5),
        };
        let before = Usage {
            input_tokens: Some(20),
            output_tokens: Some(15),
            cache_read_tokens: None,
            cache_write_tokens: Some(9),
            reasoning_tokens: Some(1),
            cost_usd: Some(0.75),
        };
        assert_eq!(
            now.since(&before),
            Usage {
                input_tokens: Some(10),
                // More than now: a count is never negative.
                output_tokens: Some(0),
                // Not counted before: all of it is the run's.
                cache_read_tokens: Some(16),
                // Not counted now: still absent.
                cache_write_tokens: None,
                reasoning_tokens: Some(3),
                cost_usd: Some(0.0),
            }
        );
        assert_eq!(now.since(&Usage::default()), now);
    }

    #[test]
    fn parse_answer_counts_the_run_and_names_no_session_of_an_ephemeral_run() {
        let stdout = r#"{"type":"result","subtype":"success","is_error":false,"result":"hi","session_id":"s-1","usage":{"input_tokens":30,"output_tokens":12}}"#;
        let opts = AskOpts::default();
        let mut command = AskCommand::default();
        let read = |command: &AskCommand, opts: &AskOpts| {
            parse_answer(HarnessId::ClaudeCode, command, stdout, None, opts).unwrap()
        };
        let run = read(&command, &opts);
        assert_eq!(run.session_id.as_deref(), Some("s-1"));
        assert_eq!(run.usage.input_tokens, Some(30));
        command.counted = Counted::Since(Usage {
            input_tokens: Some(20),
            output_tokens: Some(10),
            ..Usage::default()
        });
        let since = read(&command, &opts);
        assert_eq!(
            (since.usage.input_tokens, since.usage.output_tokens),
            (Some(10), Some(2))
        );
        command.counted = Counted::Unknown;
        assert!(
            read(&command, &opts).usage.is_empty(),
            "an unknown base reports no count"
        );
        let ephemeral = AskOpts {
            ephemeral: true,
            ..AskOpts::default()
        };
        assert_eq!(read(&AskCommand::default(), &ephemeral).session_id, None);
    }

    #[test]
    fn a_value_that_would_split_or_read_as_an_option_is_refused() {
        assert!(check_value("the model", "sonnet").is_ok());
        assert!(check_value("the model", "openrouter/anthropic/claude-haiku-5.5").is_ok());
        assert!(check_value("the model", "sonnet[1m]").is_ok());
        for bad in ["", "  ", "-m", "--model", "a\nb", "a\rb", "a\u{0}b", "a\tb"] {
            let error = check_value("the model", bad).unwrap_err();
            assert_eq!(error.kind, ErrorKind::Invalid, "{bad:?}");
        }
    }

    #[test]
    fn the_common_checks_refuse_before_any_adapter_is_asked() {
        let ok = AskOpts::default();
        assert!(check("hello", &ok).is_ok());
        assert_eq!(check("", &ok).unwrap_err().kind, ErrorKind::Invalid);
        assert_eq!(check(" \n ", &ok).unwrap_err().kind, ErrorKind::Invalid);
        assert_eq!(check("a\0b", &ok).unwrap_err().kind, ErrorKind::Invalid);
        // A prompt may start with a dash or hold line breaks: it travels on stdin.
        assert!(check("- first\n- second", &ok).is_ok());
        let effort = |effort: &str| AskOpts {
            effort: Some(effort.into()),
            ..AskOpts::default()
        };
        assert!(check("x", &effort("xhigh")).is_ok());
        assert!(check("x", &effort("very_high-2")).is_ok());
        for bad in ["high\"", "a b", "x=1", "high'", "-high"] {
            assert_eq!(
                check("x", &effort(bad)).unwrap_err().kind,
                ErrorKind::Invalid,
                "{bad:?}"
            );
        }
        let zero = AskOpts {
            timeout: Duration::ZERO,
            ..AskOpts::default()
        };
        assert_eq!(check("x", &zero).unwrap_err().kind, ErrorKind::Invalid);
        let missing = AskOpts {
            cwd: Some(PathBuf::from("/no/such/folder/for/mukade")),
            ..AskOpts::default()
        };
        assert_eq!(check("x", &missing).unwrap_err().kind, ErrorKind::Invalid);
        let nul_arg = AskOpts {
            extra_args: vec!["a\0".into()],
            ..AskOpts::default()
        };
        assert_eq!(check("x", &nul_arg).unwrap_err().kind, ErrorKind::Invalid);
    }

    /// A preflight of a run whose deadline has passed is not started: the run fails as a timeout
    /// that names the deadline, not as a program that could not be started.
    #[test]
    fn a_preflight_past_the_runs_deadline_is_not_started() {
        let opts = AskOpts {
            exe: Some("/no/such/codex".into()),
            timeout: Duration::from_secs(7),
            ..AskOpts::default()
        };
        let args = ["features", "list"].map(String::from);
        let read = || {
            preflight(
                HarnessId::Codex,
                &opts,
                &StoreRoots::default(),
                &args,
                Duration::from_secs(60),
                "list Codex's features",
            )
        };
        let outer = RUN_ENDS.replace(Some(Instant::now()));
        let late = read().expect_err("past the deadline");
        RUN_ENDS.set(outer);
        assert_eq!(late.kind, ErrorKind::Timeout, "{late}");
        assert!(
            late.message.contains("was not started")
                && late.message.contains("the run's deadline of 7 s"),
            "{late}"
        );
        // Within it, the program is started (and here it is not there).
        assert_eq!(read().expect_err("no program").kind, ErrorKind::Spawn);
    }

    #[test]
    fn exit_codes_follow_the_other_commands() {
        assert_eq!(AskError::unsupported("x").exit_code(), 2);
        assert_eq!(AskError::invalid("x").exit_code(), 2);
        assert_eq!(AskError::new(ErrorKind::Failed, "x").exit_code(), 4);
        assert_eq!(AskError::new(ErrorKind::Timeout, "x").exit_code(), 4);
        let left = AskError {
            leftover: Some("opencode session delete ses_1 --standalone".into()),
            ..AskError::new(ErrorKind::Answer, "x")
        };
        assert_eq!(left.exit_code(), 5);
        assert!(left.to_string().contains("session delete ses_1"), "{left}");
    }

    #[test]
    fn the_command_shown_quotes_what_a_shell_would_split() {
        let command = AskCommand {
            program: "claude".into(),
            args: vec!["-p".into(), "--tools".into(), String::new(), "a b".into()],
            stdin: Some("secret prompt".into()),
            env: Vec::new(),
            output_file: None,
            ..AskCommand::default()
        };
        let shown = shown(&command, "secret prompt");
        assert_eq!(shown, r#"claude -p --tools "" "a b""#);
        assert!(!shown.contains("secret"), "the prompt is not repeated");
    }

    #[test]
    fn a_prompt_given_as_an_argument_is_not_shown() {
        let command = AskCommand {
            program: "agy".into(),
            args: ["--output-format", "json", "-p", "json"]
                .map(String::from)
                .to_vec(),
            stdin: None,
            env: Vec::new(),
            output_file: None,
            ..AskCommand::default()
        };
        assert_eq!(
            shown(&command, "json"),
            "agy --output-format json -p <prompt>"
        );
        let piped = AskCommand {
            stdin: Some("json".into()),
            ..command
        };
        assert_eq!(shown(&piped, "json"), "agy --output-format json -p json");
    }

    #[test]
    fn a_long_stderr_is_cut_at_a_character_boundary() {
        let text = "é".repeat(3000);
        let cut = tail(&text);
        assert!(cut.starts_with('…'));
        assert!(cut.len() <= 2000 + '…'.len_utf8() + 1);
        assert_eq!(tail("  short \n"), "short");
    }

    #[test]
    fn json_lines_skip_banners_and_broken_lines() {
        let out = "Session: x\n{\"a\":1}\n{broken\n  {\"b\":2}  \n";
        let values: Vec<Value> = json_lines(out).collect();
        assert_eq!(
            values,
            vec![serde_json::json!({"a":1}), serde_json::json!({"b":2})]
        );
    }

    #[test]
    fn parse_mcp_input_supports_url_single_object_and_mcp_servers_map() {
        let url = parse_mcp_input("http://127.0.0.1:8765/mcp").unwrap();
        assert_eq!(url, vec![McpServerSpec::http("http://127.0.0.1:8765/mcp")]);

        let single_stdio =
            parse_mcp_input(r#"{"command":"node","args":["server.js"],"env":{"A":"1"}}"#).unwrap();
        assert_eq!(single_stdio.len(), 1);
        assert_eq!(single_stdio[0].name, None);
        assert!(matches!(
            &single_stdio[0].transport,
            McpTransport::Stdio { command, args, env, cwd }
                if command == "node" && args == &["server.js"] && env.get("A").map(String::as_str) == Some("1") && cwd.is_none()
        ));

        let map = parse_mcp_input(
            r#"{"mcpServers":{"http_srv":{"type":"streamable-http","url":"https://mcp.example/mcp","bearer_env":"MCP_TOKEN"},"cli":{"type":"stdio","command":"tool","args":["--mcp"]}}}"#,
        )
        .unwrap();
        assert_eq!(map.len(), 2);
        assert_eq!(map[0].name.as_deref(), Some("http_srv"));
        assert_eq!(map[1].name.as_deref(), Some("cli"));
    }

    #[test]
    fn parse_mcp_input_refuses_invalid_shapes_and_legacy_sse() {
        for bad in [
            "",
            "  ",
            "a\0b",
            "{}",
            r#"{"mcpServers":{}}"#,
            r#"{"mcpServers":{"a":{"url":"http://127.0.0.1/mcp"}},"extra":1}"#,
            r#"{"url":"http://127.0.0.1/mcp","command":"node"}"#,
            r#"{"url":"http://127.0.0.1/mcp","args":["x"]}"#,
            r#"{"command":"node","bearer_env":"TOK"}"#,
            r#"{"url":"http://127.0.0.1/mcp","unknown":1}"#,
            r#"{"mcpServers":{"a":{"name":"dup","url":"http://127.0.0.1/mcp"}}}"#,
        ] {
            let err = parse_mcp_input(bad).unwrap_err();
            assert_eq!(err.kind, ErrorKind::Invalid, "{bad}");
        }
        let sse = parse_mcp_input(r#"{"type":"sse","url":"http://127.0.0.1/sse"}"#).unwrap_err();
        assert_eq!(sse.kind, ErrorKind::Unsupported);
    }

    #[test]
    fn validate_json_against_schema_enforces_valid_json_root_type_and_required_keys() {
        let schema = serde_json::json!({
            "type": "object",
            "properties": {"answer": {"type": "string"}, "note": {"type": ["string", "null"]}},
            "required": ["answer", "note"],
            "additionalProperties": false
        });
        assert!(
            validate_json_against_schema(r#"{"answer":"ok","note":null}"#, &schema, false).is_ok()
        );
        let not_json = validate_json_against_schema("plain text", &schema, false).unwrap_err();
        assert_eq!(not_json.kind, ErrorKind::Answer);
        let truncated =
            validate_json_against_schema(r#"{"answer":"cut"#, &schema, true).unwrap_err();
        assert_eq!(truncated.kind, ErrorKind::Answer);
        assert!(truncated.message.contains("--max-tokens"), "{truncated}");
        let wrong_type = validate_json_against_schema("[1,2]", &schema, false).unwrap_err();
        assert_eq!(wrong_type.kind, ErrorKind::Answer);
        assert!(wrong_type.message.contains("root type"), "{wrong_type}");
        let missing =
            validate_json_against_schema(r#"{"answer":"ok"}"#, &schema, false).unwrap_err();
        assert_eq!(missing.kind, ErrorKind::Answer);
        assert!(missing.message.contains("\"note\""), "{missing}");

        // Combinator root ($ref / anyOf / oneOf) skips top-level type/required check while still
        // requiring valid JSON.
        let union_schema = serde_json::json!({
            "anyOf": [{"type": "object"}, {"type": "array"}]
        });
        assert!(validate_json_against_schema("[1]", &union_schema, false).is_ok());
        assert!(validate_json_against_schema("not json", &union_schema, false).is_err());

        // `allOf` keeps explicit top-level `type` and `required` checks active.
        let all_of_schema = serde_json::json!({
            "type": "object",
            "required": ["id"],
            "allOf": [{"properties": {"id": {"type": "integer"}}}]
        });
        assert!(validate_json_against_schema(r#"{"id":1}"#, &all_of_schema, false).is_ok());
        assert!(validate_json_against_schema(r#"{}"#, &all_of_schema, false).is_err());

        // Array root `type` and whole-number floats for `integer` are accepted.
        let nullable_obj = serde_json::json!({"type": ["object", "null"]});
        assert!(validate_json_against_schema("null", &nullable_obj, false).is_ok());
        assert!(validate_json_against_schema("{}", &nullable_obj, false).is_ok());
        assert!(validate_json_against_schema("42", &nullable_obj, false).is_err());

        let int_schema = serde_json::json!({"type": "integer"});
        assert!(validate_json_against_schema("1.0", &int_schema, false).is_ok());
        assert!(validate_json_against_schema("1.5", &int_schema, false).is_err());
    }

    #[test]
    fn parse_schema_and_mcp_inputs_handle_bom_schemes_arrays_and_mask_secrets() {
        let secret = "sk-test-0123456789abcdefghijklmnop";

        // UTF-8 BOM stripped on inline JSON.
        let bom_schema = parse_schema_input("\u{FEFF}{\"type\":\"object\"}").unwrap();
        assert_eq!(bom_schema["type"], "object");
        let bom_mcp = parse_mcp_input("\u{FEFF}{\"url\":\"http://127.0.0.1:8080/mcp\"}").unwrap();
        assert_eq!(bom_mcp.len(), 1);

        // Inline JSON array refused as non-object, not missing file.
        let arr_schema = parse_schema_input("[1,2,3]").unwrap_err();
        assert!(arr_schema.message.contains("JSON object"), "{arr_schema}");
        let arr_mcp = parse_mcp_input("[1,2,3]").unwrap_err();
        assert!(arr_mcp.message.contains("JSON object"), "{arr_mcp}");

        // Uppercase HTTP(S) URL recognized as URL; non-HTTP scheme refused without echoing secret.
        let upper = parse_mcp_input("HTTPS://127.0.0.1:8080/mcp").unwrap();
        assert_eq!(
            upper,
            vec![McpServerSpec::http("HTTPS://127.0.0.1:8080/mcp")]
        );
        let ftp = parse_mcp_input(&format!("ftp://user:{secret}@mcp.example/mcp")).unwrap_err();
        assert_eq!(ftp.kind, ErrorKind::Invalid);
        assert!(!ftp.message.contains(secret), "{ftp}");

        // Mistyped secret as file path is masked in missing-file error.
        let missing_schema = parse_schema_input(secret).unwrap_err();
        assert_eq!(missing_schema.kind, ErrorKind::Invalid);
        assert!(!missing_schema.message.contains(secret), "{missing_schema}");
        let missing_mcp = parse_mcp_input(secret).unwrap_err();
        assert_eq!(missing_mcp.kind, ErrorKind::Invalid);
        assert!(!missing_mcp.message.contains(secret), "{missing_mcp}");

        // Manual Debug on McpTransport redacts header and env values.
        let http = McpTransport::Http {
            url: format!("https://user:{secret}@mcp.example/mcp"),
            bearer_env: Some("TOK".into()),
            headers_env: BTreeMap::new(),
            headers: BTreeMap::from([("Authorization".into(), format!("Bearer {secret}"))]),
        };
        let http_dbg = format!("{http:?}");
        assert!(!http_dbg.contains(secret), "{http_dbg}");
        assert!(http_dbg.contains("[redacted]"), "{http_dbg}");

        let stdio = McpTransport::Stdio {
            command: "node".into(),
            args: vec!["s.mjs".into()],
            env: BTreeMap::from([("MY_SECRET".into(), secret.into())]),
            cwd: None,
        };
        let stdio_dbg = format!("{stdio:?}");
        assert!(!stdio_dbg.contains(secret), "{stdio_dbg}");
        assert!(stdio_dbg.contains("[redacted]"), "{stdio_dbg}");
    }
}
