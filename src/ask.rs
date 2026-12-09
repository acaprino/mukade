//! Ask a harness: one prompt sent to a harness's own binary, headless, and its answer read back
//! (design `docs/superpowers/specs/2026-12-08-ask-and-models-design.md`).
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
}

impl AskError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        AskError {
            kind,
            message: message.into(),
            leftover: None,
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
    check(prompt, opts)?;
    crate::harnesses::get(harness).ask_command(prompt, opts, roots, scratch)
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
    check(prompt, opts)?;
    // The harness may run in another folder (`opts.cwd`): a relative store is this process's.
    let roots = &roots.absolute();
    let adapter = crate::harnesses::get(harness);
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
    let command = adapter.ask_command(prompt, opts, roots, scratch)?;
    let shown = shown(&command, prompt);
    for (file, content) in &command.files {
        std::fs::write(file, content).map_err(|error| {
            AskError::new(
                ErrorKind::Spawn,
                format!("could not write {}: {error}", file.display()),
            )
        })?;
    }
    // A relative path to the program is this process's too, not the folder the harness runs in.
    let program = crate::exe::spawnable(&command.program);
    let program = if Path::new(&program).components().count() > 1 {
        std::path::absolute(&program)
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or(program)
    } else {
        program
    };
    let mut process = Command::new(program);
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
        opts.timeout,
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
        kind,
        message,
        leftover: leftover.clone(),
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
    /// Wire protocol (`openai-chat`, `openai-responses`, `anthropic`); defaults to `openai-chat`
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
    /// The wire protocol used (`openai-chat`, `openai-responses`, `anthropic`).
    pub protocol: String,
    /// Whether the model stopped at its output token limit.
    pub truncated: bool,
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
        | "invalid_arguments" => ErrorKind::Invalid,
        _ => ErrorKind::Failed,
    };
    AskError::new(kind, error.message)
}

#[cfg(feature = "remote")]
pub(crate) struct ResolvedRemote {
    pub endpoint_name: Option<String>,
    pub protocol: crate::chat::remote::Protocol,
    pub base_url: String,
    pub model: Option<String>,
    pub key_env: Option<String>,
    pub max_output: Option<u32>,
    pub output_field: Option<crate::chat::remote::OutputField>,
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
            Ok(ResolvedRemote {
                endpoint_name: Some(name.to_string()),
                protocol: profile.protocol,
                base_url: profile.base_url.clone(),
                model: Some(profile.model.clone()),
                key_env: profile.key_env.clone(),
                max_output: Some(profile.max_output),
                output_field: profile.output_field,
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
                protocol,
                base_url,
                model: None,
                key_env: key_env.map(str::to_string),
                max_output: None,
                output_field: None,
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

/// Send one `prompt` to a remote API endpoint (OpenAI Chat Completions, OpenAI Responses, or
/// Anthropic Messages), asynchronously.
#[cfg(feature = "remote")]
pub async fn ask_remote_async(
    prompt: &str,
    data_dir: Option<&Path>,
    opts: &RemoteAskOpts,
) -> Result<RemoteAskReply, AskError> {
    use crate::chat::remote::{Context, Model, OutputField, Turn, TurnRole, profile, provider};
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
    let model_id = match (&opts.model, resolved.model) {
        (Some(explicit), _) => profile::check_model(explicit).map_err(map_chat_error)?,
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
    if opts.output_field.is_some() && max_tokens.is_none() {
        return Err(AskError::invalid(
            "--output-field names the output limit field and requires --max-tokens (or a saved profile)",
        ));
    }
    let key = profile::read_key(resolved.key_env.as_deref(), |name| std::env::var(name).ok())
        .map_err(map_chat_error)?;
    let model = Model::for_target(
        resolved.protocol,
        &resolved.base_url,
        &model_id,
        key,
        output_field,
        opts.timeout,
    )
    .map_err(map_provider_error)?;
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
    let reply = model
        .ask_with(&context, max_tokens, opts.effort.as_deref())
        .await
        .map_err(map_provider_error)?;
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    if reply.withheld {
        return Err(AskError::new(
            ErrorKind::Answer,
            "the answer contained the configured API key and was withheld",
        ));
    }
    let text = reply.text.trim().to_string();
    if text.is_empty() {
        return Err(AskError::new(
            ErrorKind::Answer,
            "the provider returned no answer",
        ));
    }
    let cache_read = reply.usage.cached_tokens;
    let cache_write = reply.usage.cache_creation_tokens;
    let input_tokens = reply.usage.prompt_tokens.map(|total| {
        total
            .saturating_sub(cache_read.unwrap_or(0))
            .saturating_sub(cache_write.unwrap_or(0))
    });
    let usage = Usage {
        input_tokens,
        output_tokens: reply.usage.completion_tokens,
        cache_read_tokens: cache_read,
        cache_write_tokens: cache_write,
        reasoning_tokens: reply.usage.reasoning_tokens,
        cost_usd: None,
    };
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
        reported_provider: None,
        usage: (!usage.is_empty()).then_some(usage),
        duration_ms,
        leftover: None,
        endpoint: resolved.endpoint_name,
        protocol,
        truncated: reply.truncated,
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
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| {
            AskError::new(
                ErrorKind::Spawn,
                format!("could not start runtime: {error}"),
            )
        })?;
    runtime.block_on(ask_remote_async(prompt, data_dir, opts))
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
}
