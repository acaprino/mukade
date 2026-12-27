//! The library's command line: `list`, `dump`, `write` and `hop` as a binary, for scripts, CI
//! and any caller that would rather not write Rust to move a session.
//!
//! ```text
//! mukade list  <harness>
//! mukade dump  <harness> <session-id>            → the document on stdout
//! mukade overview <harness> <session-id>         → one session's listing row, from its file's two ends
//! mukade resume <harness> <session-id>           → continue in the harness in this terminal
//! mukade write <harness> <document.json>         → {"id","location","resume"} on stdout
//! mukade detect <dir>                            → which harness stores the directory holds
//! ```
//!
//! `dump` and `write` are a pair: what `dump` prints is what `write` takes. Store roots come from
//! the harnesses' own variables (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `OPENCODE_DB`,
//! `PI_CODING_AGENT_DIR`, `HERMES_HOME`, `DSH_HOME`, and mukade's own `MUKADE_AGY_HOME` for
//! Antigravity CLI), so every run stays inside the scratch home the caller set.

use crate::hop::{
    Compaction, HopError, ImportOpts, KeepFrom, Receipt, SessionRef, SourceFacts, SummarySource,
    WriteDetails,
};
use crate::model::{HarnessId, ParentKind, Protocol};
use crate::native_compaction::NativeBudget;
use crate::output::{out, outln};
use crate::policy::ReasoningPolicy;
use crate::roots::StoreRoots;
use crate::summary::SummarizeOpts;
use crate::writer::WriteOpts;
use anyhow::{Context, Result};
use serde_json::json;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
mukade harnesses [[<harness>] --json]
mukade models [<harness>] [--json] [--offline]          (mukade models --help)
mukade models remote --endpoint <name> | --base-url <url>
mukade models sync | status | search <text> | inspect <provider>/<model>
mukade ask   <harness> [<prompt> | -] [options] [-- <harness args>]   (mukade ask --help)
mukade ask   remote [<prompt> | -] --endpoint <name> | --base-url <url> --model <id>
mukade endpoints [list | protocols | add | remove | passphrase]   (mukade endpoints --help)
mukade factory COMMAND [OPTIONS]                   (mukade factory --help)
mukade plugins [list | ACTION] [--input FILE]         (mukade plugins --help)
mukade list  <harness> [options]
mukade intents
mukade dump  <harness> <session-id> [options]
mukade dump  <harness> <session-id> --clip <bytes>      (a session of any size, long strings cut)
mukade dump  <harness> <session-id> --stream            (every entry in full, one JSON line each)
mukade overview <harness> <session-id>
mukade resume <harness> <session-id> [--root <dir>]
mukade work  <harness> <session-id> [--json]
mukade handoff <harness> <session-id> <dest-harness> [--run]
mukade document opencode <src-harness> <session-id> [options]
mukade write <harness> <document.json> [options]
mukade hop   <src-harness> <session-id> <dst-harness> [options]
mukade detect <dir>
mukade scan  <dir> [--depth <n>]
mukade chat  start|status|stop|<operation> [options]    (mukade chat --help)
mukade serve                                            (the desktop window's requests, JSON lines)

`harnesses` lists every supported harness with the executable and store mukade finds on this
machine, its version, session/fork counts and lineage support. Store reads are read-only; discovered
executables are asked for `--version`. A store's status says what is there: `recognized` (the
harness's own layout, or sessions read where its variable points), `empty` (no file in it),
`configured, layout not recognized` (its variable names something else), `present, layout not
recognized` (so does its standard place, which is then not read), `non-persistent (:memory:)`
(OPENCODE_DB=:memory:) or `not found`; `, read error: <why>` follows a store that could not be read.

`harnesses --json` is the form for a program: one JSON object with each harness's name, the
executable mukade finds (null when there is none), its version and its configuration folder, for
every harness or for the one named, and what `ask` and `models` can do with it. It opens no store;
a version is asked for once per executable file and kept in mukade's cache.

`models` lists the models a harness can be asked to use; `ask` sends it one prompt, headless, and
prints its answer (`--json`: one object with the session, the model and the tokens). Both have
their own `--help`.

`overview` prints the listing's row for one session (the keys of a `list` row) read from the two
ends of its file, never its conversation: its cost does not grow with the session. The id is the
whole id a listing shows. A session that is not there, or an id that names several, is refused.

`resume` opens that exact session in the harness's interactive interface in this terminal.
It uses the recorded project folder when available, otherwise the current folder. It exits with
the harness's status. As in the desktop app, the store defaults to the harness's standard location
when neither --root nor its store variable is set. If --root finds a bundled executable, it
takes precedence over MUKADE_*_EXE and PATH. Use --<harness>-exe to override it.

`work` prints what git knows about the folder of a session, read-only: the repositories in it, and
for each branch and worktree what exists nowhere else (commits on no remote, uncommitted paths).
`--json` prints the same as one JSON object. A session with no folder is refused.

`handoff` is for a session whose conversation cannot be read but whose folder holds its work. It
writes a note (from the template handoff-prompts/continue.md beside the executable) to
mukade-data/handoffs/, prints the note, a blank line, `note: <path>`, then the command that starts
<dest-harness> with a first prompt that points at the note, as one JSON array. With `--run` it runs
that command in the session's folder and exits with its status. Only a destination whose command is
verified can be started (claude_code, codex, antigravity).

`dump --clip <bytes>` never refuses a session for its size. Every string longer than <bytes> (a
number below 1024 is taken as 1024) is cut to a prefix, and the document is printed with a
`clipped` key that says what was cut: {max_string_bytes, strings, bytes_dropped, streamed}. A file
over 16 MiB is decoded one record at a time and never held whole. A clipped document is for showing
and searching: `write` refuses it.
`dump --stream` prints the session's entries in the order of a full read, one JSON object per line
(`id`, `kind`, `raw`), each with its full text, then a last line `{\"meta\": ...}`; the session is
not held whole. Both read a session of the store by id; they cannot go with --from-file, --children,
--all-branches or a compaction.

`serve` answers requests, one JSON object a line on stdin, with one JSON object a line on stdout: first
{\"schema\": \"mukade.serve/1\", \"version\"}, then for each {\"id\", \"op\", \"args\"} its
{\"id\", \"ok\": true, \"result\"} or {\"id\", \"ok\": false, \"error\": {\"kind\", \"message\", \"exit_code\"}},
in the order the work ends. It is how the desktop window does all its work (docs/usage/automation.md,
mukade serve, lists the operations). At the end of its input it finishes what it was asked and exits;
once its output is closed, it starts no request it reads after that and exits the same way.

A reader that closes the output early (`mukade list <harness> | head -1`) ends any command there,
quietly, with exit 0. A failure of the command itself is still reported with its code: a --manifest
that could not be saved after the session was written exits 5.

`intents` lists the editable summary prompts (name, path, builtin/custom) as JSON, without reading a
session or starting a harness.

harnesses: claude_code | codex | opencode | pi | hermes | deepseek_harness | antigravity | antigravity_ide | vscode_copilot

A `hop` reads the source and writes the destination in one process: set **both** harnesses' store
variables (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `OPENCODE_DB` with its `XDG_*`, `PI_CODING_AGENT_DIR`,
`HERMES_HOME`, `DSH_HOME`, `MUKADE_AGY_HOME`, `MUKADE_AGY_IDE_HOME`, `MUKADE_VSCODE_COPILOT_HOME`),
or name the source's store with --root and the destination's with --dest-root. Except for `resume`,
name the store for each harness. OpenCode can also read (dump, hop, document) and write in the
store its own configuration names when `OPENCODE_DB` is unset. Its list, overview, work and
handoff commands still need the store named.
`MUKADE_AGY_HOME` (`~/.gemini/antigravity-cli`), `MUKADE_AGY_IDE_HOME` (`~/.gemini/antigravity`)
and `MUKADE_VSCODE_COPILOT_HOME` (`%APPDATA%/Code/User` on Windows) are mukade's own. Tool calls
travel into Antigravity CLI as text; Antigravity IDE and VS Code Copilot are source-only.

`detect` prints which harness stores a directory holds, with the evidence: session records, Codex's
session_index.jsonl, Pi's models.json, Hermes's state.db, Antigravity's conversation databases and
conversation_summaries.db, VS Code's chatSessions or OpenCode's opencode.db (that file can be
passed directly; other SQLite files, e.g. Codex's state_*.sqlite, are not OpenCode). An empty
directory tree infers nothing. Antigravity IDE keeps Antigravity CLI's layout and nothing in its
store tells the two apart: its store is reported as `antigravity`, so name `antigravity_ide`
yourself. With `--root <dir>` (non-empty) the harness may be omitted from
`list`, `overview`, `resume`, `work`, `handoff`, `dump` and a `hop`'s source: it is inferred from the
directory's own layout when exactly one harness is recognized. `--root` names the store of the
session a command reads (a hop's or a document's source), and `write`'s destination; for OpenCode a
directory means its `opencode.db`.

`scan` walks a directory (default 8 folder levels, `--depth <n>` to change it) and prints every
harness installation below it as JSON, portable and custom ones included: the harness, the store as
its variable names it, the executable kept beside the store (or null) and the evidence. It never
follows links, skips the folders node_modules, .git, target, __pycache__, .venv, $RECYCLE.BIN and
System Volume Information (in any case), and sets `truncated` when the depth or its folder budget
stopped it. `--root` and `--dest-root` accept such a folder too: when the path is
not a store itself, it must hold exactly one installation (of the harness named, when one is).
`--dest-root` names a hop's destination installation; its executable writes the session unless
--<harness>-exe names another.

options: each goes with the commands it names; any other command refuses it (exit 1).
hop, write and document, for the destination:
  --cwd <dir>              the project the destination files the session under
  --dest-version <v>       hop and write: the destination's own version stamp
  --dest-protocol <p>      anthropic-messages | openai-responses | openai-chat, or a provider's
                           name for one, in any case (anthropic, claude; openai, responses, codex;
                           chat, chat-completions, openai-completions); any other is refused
  --dest-shell <s>         the shell the destination runs: bash, sh, zsh, dash, ksh, posix,
                           powershell, pwsh (a path to one too), or none: no dialect, so shell
                           calls into Codex, OpenCode, Pi and DeepSeek Harness stay text.
                           Default: the one its configuration or platform names
  --model-provider <id>    the destination's provider id
  --model <id>             the destination's model id
  --project-id <id>        the destination's project (OpenCode requires one)
  --dest-id <id>           a reserved destination session ID, one the destination's store does
                           not hold yet (an id it holds is refused, exit 2; DeepSeek Harness writes
                           a bare UUID as session-<uuid>)
  --dest-path <path>       hop and write: a reserved file for a file-based destination
  --dest-agent <name>      the destination's primary agent (OpenCode only)
  --metadata-file <path>   a JSON object to store as session metadata (OpenCode only)
  --tool-map <path>        explicit source tool bindings from the destination catalog
  --without-tools          omit historical tool calls and results
  --interrupted <mode>     keep (default) | drop: leave out what the agent did in the turns the
                           source never finished (killed or interrupted by the user), with the
                           tool calls and results of those turns; their prompts stay
  --reasoning <mode>       drop_foreign (default) | as_text | drop
the others:
  --expect-sha256 <hash>   hop: refuse a hop when the captured source fingerprint changed
  --compaction <mode>      dump and hop: none (default) | portable (the source's own summary, then
                           its tail) | summary (the source's model writes one now);
                           document and hop: native (whole history plus the destination's own
                           deterministic compaction record)
  --keep-turns <n>         summary: also keep the last n user turns verbatim (default 0)
  --context-window <n>     native: the destination model's context window, in tokens
  --max-output-tokens <n>  native: the destination model's output limit (default 16000)
  --text-token-factor <f>  native: the Gateway's text-token multiplier, at least 1 (default: none,
                           the estimate is chars/3)
  --intent <name>          summary: the prompt in intent-prompts/<name>.md (default: generic);
                           it implies --compaction summary
  --summary-model <id>     summary: the model to ask (default: the session's own)
  --summary-timeout <s>    summary: deadline of the summarizing run (default 300)
  --resume-prompt <text>   hop and write: resume in the destination and keep its reply in the
                           receipt
  --from-file <path>       dump, hop, document: read the source from a file instead of its store
  --all-branches           dump, hop, document: carry every branch the source keeps as a branch
                           (a Claude Code or Pi tree, a Codex thread's redone pages and rolled-back
                           turns); a destination that keeps one conversation leaves them out and
                           counts them; default: only the branch the harness resumes
  --archived <bool>        list: true (default) includes the sessions the harness marked archived,
                           false leaves them out; the same for every harness
  --children               list: also the subagent sessions (Claude Code, Codex, OpenCode, Hermes,
                           DeepSeek Harness, Antigravity CLI, Antigravity IDE); a row
                           with a parent names it and its kind, spawn or fork
                           dump: the subagent sessions too, in the document's `children`
                           hop: write them too, each as a session of its own after the session,
                           linked where the destination has a link (OpenCode, Claude Code)
                           write: write the document's `children` too, as hop does
  --manifest <path>        hop and write: also write the manifest there
  --output <path>          dump: write the document to this file (UTF-8) instead of stdout
  --clip <bytes>           dump: cut every string longer than this many bytes (a number below
                           1024 is taken as 1024); reads a session of any size
  --stream                 dump: one JSON line per entry, in full, then the meta; reads a session of
                           any size
  --timing                 print where the time went, phase by phase, on stderr
  --root <dir>             list, overview, resume, work, handoff, dump, hop, write, document:
                           the store directory to use, and to infer the harness from
  --dest-root <dir>        hop: the destination's store or installation folder
  --depth <n>              scan: how many folder levels to descend (default 8)
  --json                   work: print the work as one JSON object
                           harnesses: print the harnesses as one JSON object
  --run                    handoff: run the command in the session's folder
  --<harness>-exe <path>   the binary of a harness the command starts, and of no other: the
                           harness of resume, the destination of hop, write, document (OpenCode)
                           and handoff, and the source of dump and hop for --compaction summary
                           or --intent
  --claude-exe <path>      the claude binary to spawn
  --codex-exe <path>       the codex binary to spawn
  --opencode-exe <path>    the opencode binary to spawn
  --pi-exe <path>          the pi binary to spawn
  --hermes-exe <path>      the hermes binary to spawn
  --dsh-exe <path>         the dsh binary to spawn
  --agy-exe <path>         the agy binary (Antigravity CLI) to spawn
  --antigravity-ide-exe <path>
                           the antigravity-ide binary (Antigravity IDE, a source that no
                           command starts)
  --vscode-exe <path>      the code binary (VS Code Copilot, a source that no command starts)

Executable resolution: --<harness>-exe → MUKADE_CLAUDE_EXE / MUKADE_CODEX_EXE /
MUKADE_OPENCODE_EXE / MUKADE_PI_EXE / MUKADE_HERMES_EXE / MUKADE_DSH_EXE / MUKADE_AGY_EXE /
MUKADE_AGY_IDE_EXE / MUKADE_VSCODE_EXE → PATH → the
well-known install locations → the plain command name. --root selects the
source store of a hop or a document; a hop's destination is the store its variable names, or the
store or installation folder --dest-root names, whose executable writes the session unless
--<harness>-exe names another. A source OpenCode read spawns the binary its own resolution finds:
MUKADE_OPENCODE_EXE, then PATH and the install locations, never --opencode-exe.
";

/// Parse and run the command line. `args` excludes the program name.
#[cfg(feature = "chat")]
pub mod chat;

mod ask;

/// Run one of Mukade's command lines, `name` (`mukade`, `mukade-chat`), to its end: `args` exclude
/// the program name. A failure is said on standard error and ends the process with its code
/// ([`exit_code`]).
pub fn program(name: &str, args: &[String]) {
    let started = std::time::Instant::now();
    #[cfg(windows)]
    let result = match args {
        [mode, payload] if mode == "--internal-console" => crate::serve::run_console_child(payload),
        _ => run(name, args),
    };
    #[cfg(not(windows))]
    let result = run(name, args);
    let phases = crate::timing::report();
    if !phases.is_empty() {
        eprint!("{phases}");
        eprintln!(
            "{:<28} {:>9.1} ms",
            "total",
            started.elapsed().as_secs_f64() * 1000.0
        );
    }
    if let Err(error) = result {
        // A closed standard output ends the program quietly, exit 0; any other failure is said,
        // with its code.
        crate::output::fail(&error, exit_code(&error));
    }
}

/// The command line that runs `command` when this build leaves it out: the chat and the remote
/// endpoints are `mukade-chat`'s (the release builds `mukade` without them, so it stays small).
/// `ask remote` and `models remote` go there too, from where they are recognised (`cli::ask`).
/// The plugin CLI handles plugins and the package factory in every build.
fn elsewhere(command: &str) -> Option<&'static str> {
    match command {
        "chat" | "endpoints" if cfg!(not(feature = "chat")) => Some("mukade-chat"),
        "plugins" | "factory" => Some("mukade-plugin-cli"),
        _ => None,
    }
}

/// [`forward`] `command` and its arguments `rest`.
#[cfg(not(feature = "remote"))]
fn forward_command(program: &str, command: &str, rest: &[String]) -> Result<()> {
    let args: Vec<String> = std::iter::once(command.to_owned())
        .chain(rest.iter().cloned())
        .collect();
    forward(program, &args)
}

/// Hand the whole command line to `program`, the command line beside this one, with this
/// process's input and output, and end with its exit code. `mukade chat …` and `mukade ask remote …`
/// keep working for scripts and for the harness configurations `chat trust` wrote.
fn forward(program: &str, args: &[String]) -> Result<()> {
    let sibling = std::env::current_exe()
        .context("could not find this program's own path")?
        .with_file_name(format!("{program}{}", std::env::consts::EXE_SUFFIX));
    // `ask` and `models` are forwarded only for their remote target: the message names it.
    let asked = match args {
        [command, target, ..] if matches!(command.as_str(), "ask" | "models") => {
            format!("{command} {target}")
        }
        _ => args.first().cloned().unwrap_or_default(),
    };
    anyhow::ensure!(
        sibling.is_file(),
        "`mukade {asked}` is run by {program}, which is not beside mukade: {} is missing",
        sibling.display()
    );
    let mut command = std::process::Command::new(&sibling);
    command.args(args);
    if program == "mukade-chat" {
        // The one program that opens the vault: no other inherits its passphrase.
        crate::passphrase::hand_to(&mut command);
    }
    if program == "mukade-plugin-cli" && args.first().is_some_and(|command| command == "factory") {
        // The factory's help and errors name the command the person typed, `mukade factory`.
        command.env("MUKADE_FACTORY_CLI", "1");
    }
    foreground(command)
}

/// Give the program this terminal, its signals and the final exit status.
fn foreground(mut command: std::process::Command) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // It takes this process's place: signals and the exit code are its own.
        Err(command.exec())
            .with_context(|| format!("could not run {}", command.get_program().to_string_lossy()))
    }
    #[cfg(not(unix))]
    {
        // Ctrl-C and Ctrl-Break reach every process of the console: the program handed over stops
        // its own way (a remote member leaves its room first), and this one waits for it.
        #[cfg(windows)]
        ignore_console_breaks();
        // No job object: `chat start` leaves a service that must outlive this process.
        #[cfg(windows)]
        let result = if command.get_args().take(2).eq(["chat", "start"]) {
            crate::exe::spawn_without_stdio_aliases(&mut command).and_then(|mut child| child.wait())
        } else {
            command.status()
        };
        #[cfg(not(windows))]
        let result = command.status();
        let status = result.with_context(|| {
            format!("could not run {}", command.get_program().to_string_lossy())
        })?;
        std::process::exit(status.code().unwrap_or(1))
    }
}

/// Let Ctrl-C and Ctrl-Break pass this process by. A handler of its own that says they were
/// handled, not `SetConsoleCtrlHandler(NULL, TRUE)`, whose ignoring a child inherits.
#[cfg(windows)]
fn ignore_console_breaks() {
    use windows_sys::Win32::System::Console::{
        CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler,
    };
    unsafe extern "system" fn handled(event: u32) -> windows_sys::core::BOOL {
        // Closing the console or ending the session still ends this process.
        i32::from(event == CTRL_C_EVENT || event == CTRL_BREAK_EVENT)
    }
    // SAFETY: `handled` is a plain function that lives as long as the process and touches nothing.
    unsafe { SetConsoleCtrlHandler(Some(handled), 1) };
}

/// [`program`] without its ending: `name` is the program's, as `--identity` and `--version` say it.
pub fn run(name: &str, args: &[String]) -> Result<()> {
    let (command, rest) = args.split_first().context(USAGE)?;
    if let Some(program) = elsewhere(command) {
        return forward(program, args);
    }
    // Before anything is installed or read: `chat status` and `endpoints` create no intent files.
    #[cfg(feature = "chat")]
    if command == "chat" {
        return chat::run(rest);
    }
    #[cfg(feature = "chat")]
    if command == "endpoints" {
        return chat::run_endpoints_cli(rest);
    }
    #[cfg(not(feature = "chat"))]
    if command == "endpoints" {
        return Err(crate::ask::AskError::unsupported(
            "this mukade was built without remote endpoints (the cargo feature remote)",
        )
        .into());
    }
    if command == "--identity" {
        anyhow::ensure!(rest.is_empty(), "--identity takes no arguments");
        outln!(
            "{}",
            json!({ "name":name, "version":env!("CARGO_PKG_VERSION"),
            "commit":option_env!("MUKADE_SOURCE_COMMIT"), "target": if cfg!(all(windows, target_arch="x86_64", target_env="msvc")) { "x86_64-pc-windows-msvc" } else { "other" } })
        )?;
        return Ok(());
    }
    if matches!(command.as_str(), "-V" | "--version") {
        anyhow::ensure!(rest.is_empty(), "{command} takes no arguments");
        outln!("{name} {}", env!("CARGO_PKG_VERSION"))?;
        return Ok(());
    }
    if matches!(command.as_str(), "-h" | "--help" | "help") {
        out!("{USAGE}")?;
        return Ok(());
    }
    if std::env::var_os("MUKADE_DATA_DIR")
        .is_some_and(|path| !std::path::Path::new(&path).is_absolute())
    {
        anyhow::bail!("MUKADE_DATA_DIR must be absolute");
    }
    // The default intent prompts live beside the executable and are editable: they are copied
    // once, and a file already there is never replaced.
    if let Err(error) = crate::intent::install_defaults() {
        eprintln!("mukade: {error}");
    }
    // `ask` and `models` have options of their own, and read no session.
    if command == "ask" {
        return ask::run_ask(rest);
    }
    if command == "models" {
        return ask::run_models(rest);
    }
    if command == "serve" {
        anyhow::ensure!(rest.is_empty(), "serve takes no arguments\n\n{USAGE}");
        return crate::serve::run();
    }
    let mut positional: Vec<&str> = Vec::new();
    let mut flags = Flags::default();
    let mut i = 0;
    while i < rest.len() {
        let arg = rest[i].as_str();
        match arg {
            "--cwd" => {
                // The destination files the session by its directory: a relative one is resolved
                // against where the command runs.
                let cwd = next(rest, &mut i)?;
                flags.cwd = Some(
                    std::path::absolute(&cwd)
                        .map(|path| path.to_string_lossy().into_owned())
                        .unwrap_or(cwd),
                );
            }
            "--dest-version" => flags.dest_version = Some(next(rest, &mut i)?),
            "--dest-protocol" => flags.dest_protocol = Some(next(rest, &mut i)?),
            "--dest-shell" => flags.dest_shell = Some(next(rest, &mut i)?),
            "--model-provider" => flags.model_provider = Some(next(rest, &mut i)?),
            "--model" => flags.model = Some(next(rest, &mut i)?),
            "--project-id" => flags.project_id = Some(next(rest, &mut i)?),
            "--dest-id" => flags.dest_id = Some(next(rest, &mut i)?),
            "--dest-path" => flags.dest_path = Some(next(rest, &mut i)?),
            "--dest-agent" => flags.dest_agent = Some(next(rest, &mut i)?),
            "--metadata-file" => flags.metadata_file = Some(next(rest, &mut i)?),
            "--tool-map" => flags.tool_map = Some(next(rest, &mut i)?),
            "--without-tools" => flags.without_tools = true,
            "--interrupted" => flags.interrupted = Some(next(rest, &mut i)?),
            "--expect-sha256" => flags.expect_sha256 = Some(next(rest, &mut i)?),
            "--compaction" => flags.compaction = Some(next(rest, &mut i)?),
            "--keep-turns" => flags.keep_turns = Some(next(rest, &mut i)?),
            "--context-window" => flags.context_window = Some(next(rest, &mut i)?),
            "--max-output-tokens" => flags.max_output_tokens = Some(next(rest, &mut i)?),
            "--text-token-factor" => flags.text_token_factor = Some(next(rest, &mut i)?),
            "--intent" => flags.intent = Some(next(rest, &mut i)?),
            "--summary-model" => flags.summary_model = Some(next(rest, &mut i)?),
            "--summary-timeout" => flags.summary_timeout = Some(next(rest, &mut i)?),
            "--resume-prompt" => flags.resume_prompt = Some(next(rest, &mut i)?),
            "--from-file" => flags.from_file = Some(next(rest, &mut i)?),
            "--all-branches" => flags.all_branches = true,
            "--archived" => flags.archived = Some(next(rest, &mut i)?),
            "--children" => flags.children = true,
            "--manifest" => flags.manifest = Some(next(rest, &mut i)?),
            "--output" => flags.output = Some(next(rest, &mut i)?),
            "--clip" => flags.clip = Some(next(rest, &mut i)?),
            "--stream" => flags.stream = true,
            "--timing" => crate::timing::enable(),
            "--reasoning" => flags.reasoning = Some(next(rest, &mut i)?),
            "--root" => flags.root = Some(next(rest, &mut i)?),
            "--dest-root" => flags.dest_root = Some(next(rest, &mut i)?),
            "--depth" => flags.depth = Some(next(rest, &mut i)?),
            "--json" => flags.json = true,
            "--run" => flags.run = true,
            other if exe_flag_harness(other).is_some() => {
                let harness = exe_flag_harness(other).expect("checked by the guard");
                let value = next(rest, &mut i)?;
                *flags.exe_slot(harness) = Some(value);
            }
            "-h" | "--help" => {
                out!("{USAGE}")?;
                return Ok(());
            }
            other if other.starts_with("--") => anyhow::bail!("unknown option {other}\n\n{USAGE}"),
            other => positional.push(other),
        }
        i += 1;
    }

    // Two refusals say more than the table of options: a native compaction needs a destination,
    // and `document` writes no other compaction.
    if command == "dump" && flags.compaction.as_deref() == Some("native") {
        anyhow::bail!("--compaction native needs a destination writer: use document or hop");
    }
    if command == "document"
        && flags
            .compaction
            .as_deref()
            .is_some_and(|mode| mode != "native")
    {
        anyhow::bail!(
            "document takes --compaction native only: --compaction none, portable and summary are \
             supported only by dump and hop"
        );
    }
    // An option the command does not use is refused, never ignored: a caller cannot believe it
    // took effect.
    check_options(command, &flags)?;
    let clip = match flags.clip.as_deref() {
        None => None,
        Some(bytes) => Some(
            bytes
                .parse::<usize>()
                .ok()
                .filter(|bytes| *bytes > 0)
                .with_context(|| format!("--clip takes a number of bytes, not {bytes:?}"))?,
        ),
    };
    if clip.is_some() && flags.stream {
        anyhow::bail!("--clip and --stream cannot go together");
    }
    if (clip.is_some() || flags.stream)
        && (flags.from_file.is_some()
            || flags.children
            || flags.all_branches
            || flags.compaction.is_some()
            || flags.keep_turns.is_some()
            || flags.intent.is_some()
            || flags.summary_model.is_some()
            || flags.summary_timeout.is_some())
    {
        anyhow::bail!(
            "--clip and --stream read one session of the store by id: they cannot go with \
             --from-file, --children, --all-branches or a compaction"
        );
    }
    if flags.children && flags.from_file.is_some() {
        anyhow::bail!(
            "--children finds subagent sessions in the store: it cannot go with --from-file"
        );
    }
    // Every harness alike: the sessions its store marks archived are kept or left out.
    let with_archived = match flags.archived.as_deref() {
        None | Some("true") => true,
        Some("false") => false,
        Some(other) => anyhow::bail!("--archived takes true or false, not {other:?}"),
    };
    // A mistyped mode is refused here, before a store is read.
    flags.interrupted()?;
    flags.dest_protocol()?;
    if flags.intent.is_some()
        && flags
            .compaction
            .as_deref()
            .is_some_and(|mode| mode != "summary")
    {
        anyhow::bail!(
            "--intent goes with --compaction summary; it cannot be combined with another compaction"
        );
    }
    // An intent is a summary prompt: naming one selects the summary transport by itself.
    let summary = flags.compaction.as_deref() == Some("summary") || flags.intent.is_some();
    let native_budget_flags = flags.context_window.is_some()
        || flags.max_output_tokens.is_some()
        || flags.text_token_factor.is_some();
    if native_budget_flags && flags.compaction.as_deref() != Some("native") {
        anyhow::bail!(
            "--context-window, --max-output-tokens and --text-token-factor go with --compaction native"
        );
    }
    if !summary
        && (flags.keep_turns.is_some()
            || flags.summary_model.is_some()
            || flags.summary_timeout.is_some())
    {
        anyhow::bail!(
            "--keep-turns, --summary-model and --summary-timeout go with --compaction summary or --intent"
        );
    }
    // The destination model's facts: a window, an output limit and a factor that can count.
    if flags.compaction.as_deref() == Some("native") {
        flags.native_budget()?;
    }
    if let Some(hash) = flags.expect_sha256.as_deref() {
        anyhow::ensure!(
            hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "--expect-sha256 must be a 64-digit SHA-256"
        );
    }
    if let Some(id) = flags.dest_id.as_deref() {
        crate::writer::validate_id_syntax(id)?;
    }
    if let Some(agent) = flags.dest_agent.as_deref() {
        crate::writer::opencode::validate_agent(agent)?;
    }
    if command == "harnesses" {
        if flags.json {
            no_more(&positional, 1)?;
            let only = positional
                .first()
                .map(|name| name.parse::<HarnessId>())
                .transpose()?;
            outln!("{}", harnesses_json(only))?;
        } else {
            no_more(&positional, 0)?;
            print_harnesses()?;
        }
        return Ok(());
    }
    if command == "scan" {
        let path = positional.first().context("scan needs a directory")?;
        no_more(&positional, 1)?;
        let depth = match flags.depth.as_deref() {
            Some(depth) => depth
                .parse::<usize>()
                .with_context(|| format!("--depth {depth}: not a number of folder levels"))?,
            None => crate::detect::DEFAULT_SCAN_DEPTH,
        };
        let scan = crate::detect::scan_installations(std::path::Path::new(path), depth);
        let installations: Vec<serde_json::Value> =
            scan.installations.iter().map(installation_json).collect();
        outln!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "path": path,
                "depth": depth,
                "visited": scan.visited,
                "truncated": scan.truncated,
                "installations": installations,
            }))?
        )?;
        return Ok(());
    }
    if flags
        .dest_root
        .as_deref()
        .is_some_and(|root| root.trim().is_empty())
    {
        anyhow::bail!("--dest-root needs a non-empty directory");
    }
    if command == "detect" {
        let path = positional.first().context("detect needs a directory")?;
        no_more(&positional, 1)?;
        let found = crate::detect::detect_store(std::path::Path::new(path));
        let candidates: Vec<serde_json::Value> = found
            .iter()
            .map(|d| json!({"harness": d.harness.as_str(), "evidence": d.evidence}))
            .collect();
        outln!(
            "{}",
            serde_json::to_string_pretty(&json!({"path": path, "candidates": candidates}))?
        )?;
        return Ok(());
    }
    if command == "intents" {
        no_more(&positional, 0)?;
        let directory = crate::intent::prompt_dir().map_err(anyhow::Error::msg)?;
        let prompts: Vec<serde_json::Value> = crate::intent::list()
            .map_err(anyhow::Error::msg)?
            .into_iter()
            .map(|entry| {
                json!({
                    "name": entry.name,
                    "path": entry.path.display().to_string(),
                    "builtin": entry.builtin,
                    "custom": entry.custom,
                })
            })
            .collect();
        outln!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "directory": directory.display().to_string(),
                "default": crate::intent::DEFAULT_INTENT,
                "prompts": prompts,
            }))?
        )?;
        return Ok(());
    }

    // An empty root would turn every store path into a relative one, writing beside the cwd.
    if flags
        .root
        .as_deref()
        .is_some_and(|root| root.trim().is_empty())
    {
        anyhow::bail!("--root needs a non-empty directory");
    }

    // The harness is explicit when the first positional names one. With --root it may be omitted
    // from list, overview, resume, work, handoff, dump and a hop's source: the store's layout says
    // which harness it is, when exactly one does. `write` always needs it: a destination store can
    // legitimately be empty. `document` names its destination first, always OpenCode.
    let inferred_allowed =
        flags.root.is_some() && !matches!(command.as_str(), "write" | "document");
    let explicit = match positional.first() {
        Some(first) => match first.parse::<HarnessId>() {
            Ok(harness) => Some(harness),
            Err(_) if inferred_allowed => None,
            Err(error) => return Err(error),
        },
        None if inferred_allowed => None,
        None => return Err(anyhow::anyhow!(USAGE)),
    };
    let operands: &[&str] = if explicit.is_some() {
        &positional[1..]
    } else {
        &positional
    };
    let mut roots = if command == "resume" {
        StoreRoots::standard()
    } else {
        StoreRoots::from_env()
    };
    // A hop's --root selects only the source, including when both ends use the same harness.
    let destination_roots = roots.clone();
    // The harness whose store --root names: the one the command reads, which `document` names
    // after its destination.
    let rooted_harness = if command == "document" && flags.root.is_some() {
        Some(
            operands
                .first()
                .context("document needs a source harness")?
                .parse::<HarnessId>()?,
        )
    } else {
        explicit
    };
    // --root names a store, or a folder that holds one installation; without a harness in the
    // arguments, the installation's own layout says which harness it is.
    let rooted = match flags.root.as_deref() {
        Some(root) => locate_root(root, rooted_harness, "--root")?,
        None => None,
    };
    let harness = explicit
        .or(rooted.as_ref().map(|found| found.harness))
        .context(USAGE)?;
    // The root override concerns the store the command reads; for a hop and a document that is
    // the source, and the destination keeps its own environment.
    if let Some(root) = flags.root.as_deref() {
        let store = rooted.as_ref().map_or_else(
            || std::path::PathBuf::from(root),
            |found| found.store.clone(),
        );
        roots.set_root(rooted_harness.unwrap_or(harness), &store);
    }
    // An installation's own engine imports into its store and resumes its sessions.
    let root_engine = rooted
        .and_then(|found| found.exe)
        .map(|exe| exe.to_string_lossy().into_owned());
    if command == "dump" {
        // A dump starts a harness only to summarize the session: its source.
        let starts = if summary { vec![harness] } else { Vec::new() };
        flags.check_exes("dump", &starts, Some(harness))?;
    }
    match command.as_str() {
        "list" => {
            no_more(operands, 0)?;
            let reader = crate::reader::for_harness(harness)?;
            let sessions = if flags.children {
                reader.list_all(&roots)
            } else {
                reader.list(&roots)
            }
            .map_err(|error| refused_listing(error, harness))?;
            for info in sessions
                .into_iter()
                .filter(|info| with_archived || !info.archived)
            {
                outln!("{}", listing_row(info))?;
            }
        }
        "overview" => {
            no_more(operands, 1)?;
            let id = operands.first().context("overview needs a session id")?;
            let reader = crate::reader::for_harness(harness)?;
            outln!(
                "{}",
                listing_row(
                    reader
                        .overview(id, &roots)
                        .map_err(crate::hop::classify_read)?
                )
            )?;
        }
        "resume" => {
            no_more(operands, 1)?;
            let id = operands.first().context("resume needs a session id")?;
            crate::ask::check_value("the session", id)?;
            flags.check_exes("resume", &[harness], None)?;
            let engine = flags
                .exe_flag(harness)
                .filter(|v| !v.is_empty())
                .or(root_engine.as_deref());
            if roots
                .root(harness)
                .is_some_and(|path| crate::harnesses::get(harness).store_is_in_memory(path))
            {
                return Err(HopError::Unsupported(
                    "an in-memory store has no saved sessions".into(),
                )
                .into());
            }
            return resume(harness, id, &roots.absolute(), engine);
        }
        "work" => {
            no_more(operands, 1)?;
            let id = operands.first().context("work needs a session id")?;
            let reader = crate::reader::for_harness(harness)?;
            let info = reader
                .overview(id, &roots)
                .map_err(crate::hop::classify_read)?;
            let folder = session_folder(&info)?;
            let work = crate::work::work_in(&folder);
            if flags.json {
                outln!("{}", serde_json::to_string(&work)?)?;
            } else {
                for line in crate::work::lines(&work) {
                    outln!("{line}")?;
                }
            }
        }
        "handoff" => {
            no_more(operands, 2)?;
            let id = operands.first().context("handoff needs a session id")?;
            let dest: HarnessId = operands
                .get(1)
                .context("handoff needs a destination harness")?
                .parse()?;
            flags.check_exes("handoff", &[dest], None)?;
            let destinations = crate::handoff::destinations();
            if !destinations.contains(&dest) {
                let verified: Vec<&str> = destinations.iter().map(|d| d.as_str()).collect();
                return Err(anyhow::Error::new(HopError::Unsupported(format!(
                    "{} cannot be started with a first prompt yet (verified: {})",
                    dest.as_str(),
                    verified.join(", ")
                ))));
            }
            let data_dir = crate::portable::data_dir().ok_or_else(|| {
                anyhow::Error::new(HopError::Unsupported(
                    "no data folder for the note: set MUKADE_DATA_DIR to an absolute folder".into(),
                ))
            })?;
            let reader = crate::reader::for_harness(harness)?;
            let info = reader
                .overview(id, &roots)
                .map_err(crate::hop::classify_read)?;
            let folder = session_folder(&info)?;
            if flags.run && !folder.is_dir() {
                return Err(anyhow::Error::new(HopError::NotFound(format!(
                    "{} does not exist",
                    folder.display()
                ))));
            }
            let work = crate::work::work_in(&folder);
            let template_dir = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|dir| dir.join(crate::handoff::FOLDER)));
            let template = crate::handoff::template(template_dir.as_deref());
            let text = crate::handoff::note(&template, harness, &info, &work);
            let note_file = crate::handoff::note_path(&data_dir, harness, &info.id);
            crate::handoff::save(&text, &note_file)
                .with_context(|| format!("write the note {}", note_file.display()))?;
            let exe = crate::exe::resolve(dest, flags.exe_flag(dest).filter(|v| !v.is_empty()));
            let prompt = crate::handoff::first_prompt(&note_file);
            let command = crate::catalog::interactive_start(dest, &exe, &prompt)
                .with_context(|| format!("no start command for {}", dest.as_str()))?;
            outln!("{}", text.trim_end())?;
            outln!()?;
            outln!("note: {}", note_file.display())?;
            outln!("{}", serde_json::to_string(&command)?)?;
            if flags.run {
                crate::output::Stdout.flush()?;
                run_in(&folder, &command)?;
            }
        }
        "dump" if flags.stream => {
            no_more(operands, 1)?;
            let id = operands.first().context("dump needs a session id")?;
            let reader = crate::reader::for_harness(harness)?;
            let output = flags.output.as_deref().map(std::path::Path::new);
            let write = |out: &mut dyn std::io::Write| -> Result<()> {
                // An entry that cannot be written is the output's failure, never the source's: it
                // is returned as it is, not read as a source that could not be read (exit 5).
                let mut unwritten: Option<std::io::Error> = None;
                let read = reader.read_streamed(id, &roots, &mut |entry| {
                    serde_json::to_writer(&mut *out, &entry)
                        .map_err(std::io::Error::from)
                        .and_then(|()| out.write_all(b"\n"))
                        .map_err(|error| {
                            let said = anyhow::anyhow!("{error}");
                            unwritten = Some(error);
                            said
                        })
                });
                if let Some(error) = unwritten {
                    return Err(error.into());
                }
                let meta = read.map_err(crate::hop::classify_read)?;
                protect_dump_output(output, meta.source_path.as_deref(), roots.root(harness))?;
                serde_json::to_writer(&mut *out, &json!({ "meta": meta }))
                    .map_err(std::io::Error::from)?;
                out.write_all(b"\n")?;
                out.flush()?;
                Ok(())
            };
            match output {
                Some(path) => crate::portable::atomic_replace(path, |file| {
                    write(&mut std::io::BufWriter::new(file))
                })?,
                None => write(&mut std::io::BufWriter::new(crate::output::Stdout))?,
            }
        }
        "dump" if clip.is_some() => {
            no_more(operands, 1)?;
            let id = operands.first().context("dump needs a session id")?;
            let reader = crate::reader::for_harness(harness)?;
            let clipped = reader
                .read_clipped(id, &roots, clip.unwrap_or_default())
                .map_err(crate::hop::classify_read)?;
            let output = flags.output.as_deref().map(std::path::Path::new);
            protect_dump_output(
                output,
                clipped.session.meta.source_path.as_deref(),
                roots.root(harness),
            )?;
            let mut doc = crate::hop::document(&clipped.session, None);
            doc["clipped"] = json!({
                "max_string_bytes": clipped.clipping.max_string_bytes,
                "strings": clipped.clipping.strings,
                "bytes_dropped": clipped.clipping.bytes_dropped,
                "streamed": clipped.clipping.streamed,
            });
            let doc = serde_json::to_string_pretty(&doc)?;
            match output {
                Some(path) => write_dump(path, &doc)?,
                None => outln!("{doc}")?,
            }
        }
        "dump" => {
            if flags.from_file.is_some() {
                no_more(operands, 0)?;
            } else {
                no_more(operands, 1)?;
            }
            let output = flags.output.as_deref().map(std::path::Path::new);
            protect_dump_output(output, flags.from_file.as_deref(), roots.root(harness))?;
            let compaction = flags.compaction(harness)?;
            let session = match (flags.from_file.as_deref(), flags.all_branches) {
                (Some(path), false) => crate::hop::export_path(harness, std::path::Path::new(path)),
                (Some(path), true) => {
                    crate::hop::export_path_all_branches(harness, std::path::Path::new(path))
                }
                (None, all) => {
                    let id = operands.first().context("dump needs a session id")?;
                    let source = SessionRef::id(harness, *id);
                    if all {
                        crate::hop::export_all_branches(&source, &roots)
                    } else {
                        crate::hop::export(&source, &roots)
                    }
                }
            }
            .map_err(anyhow::Error::new)?;
            protect_dump_output(output, session.meta.source_path.as_deref(), None)?;
            // What `dump` exports is what `hop` would write: `write` imports it later.
            let (selection, summary) =
                crate::hop::compact(&session, &compaction, &roots).map_err(anyhow::Error::new)?;
            if let Some(command) = summary
                .as_ref()
                .and_then(|facts| facts.summary.leftover.as_ref())
            {
                eprintln!("the summarizing run left a fork in the source store: run {command}");
            }
            // Who wrote the summary travels with it, for the manifest `write` makes later.
            let doc = if flags.children {
                crate::children::document(&selection, summary.as_ref(), &roots)
                    .map_err(anyhow::Error::new)?
            } else {
                crate::hop::document(&selection, summary.as_ref())
            };
            let doc = serde_json::to_string_pretty(&doc)?;
            match output {
                // Written as UTF-8 by the program itself: a shell pipe re-encodes the text with
                // the console's code page.
                Some(path) => write_dump(path, &doc)?,
                None => outln!("{doc}")?,
            }
        }
        "write" => {
            no_more(operands, 1)?;
            crate::harnesses::destination(harness)?;
            flags.check_exes("write", &[harness], None)?;
            let path = operands.first().context("write needs a document file")?;
            flags.check_write_flags(harness)?;
            flags.check_destination(harness, &roots, false)?;
            let manifest = ManifestOutput::prepare(
                flags.manifest.as_deref(),
                &[
                    Some(path),
                    flags.dest_path.as_deref(),
                    flags.metadata_file.as_deref(),
                    flags.tool_map.as_deref(),
                ],
                &[(harness, &roots)],
            )?;
            let text = std::fs::read_to_string(path).with_context(|| format!("read {path}"))?;
            let doc: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
                .with_context(|| format!("parse {path}"))?;
            // The refusal keeps its kind (and exit code), naming the file.
            crate::hop::validate_import_document(&doc).map_err(|error| match error {
                HopError::Unsupported(what) => HopError::Unsupported(format!("{path}: {what}")),
                other => other,
            })?;
            let session = crate::wire::from_document(&doc)?;
            let held = crate::children::count_in_document(&doc);
            if !flags.children && held > 0 {
                eprintln!(
                    "the document holds {held} subagent session(s); write imports the session alone (write --children writes them)"
                );
            }
            let opts = flags.import_opts(
                session.meta.harness,
                harness,
                &session,
                &roots,
                root_engine.as_deref(),
            )?;
            let result = if flags.children {
                crate::children::import_document_with_children(harness, &doc, &session, &opts)
            } else {
                crate::hop::import_document(harness, &doc, &session, &opts)
            };
            deliver(result, manifest)?;
        }
        "document" => {
            no_more(operands, 2)?;
            let source_harness: HarnessId = operands
                .first()
                .context("document needs a source harness")?
                .parse()?;
            let dest = harness;
            let Some(interchange) = crate::harnesses::destination(dest)?.interchange_document()
            else {
                anyhow::bail!("document currently supports only an OpenCode destination");
            };
            flags.check_exes("document", &[dest], None)?;
            let source = match (flags.from_file.as_deref(), flags.all_branches) {
                (Some(path), false) => {
                    crate::hop::export_path(source_harness, std::path::Path::new(path))
                }
                (Some(path), true) => {
                    crate::hop::export_path_all_branches(source_harness, std::path::Path::new(path))
                }
                (None, all) => {
                    let id = operands.get(1).context("document needs a session id")?;
                    let source = SessionRef::id(source_harness, *id);
                    if all {
                        crate::hop::export_all_branches(&source, &roots)
                    } else {
                        crate::hop::export(&source, &roots)
                    }
                }
            }
            .map_err(anyhow::Error::new)?;
            anyhow::ensure!(
                source
                    .conversation()
                    .any(|entry| matches!(entry.kind, crate::model::Kind::Step { .. })),
                "noCompleteTurn"
            );
            let mut opts = flags.write_opts(dest, &source, &destination_roots, None)?;
            opts.tool_map
                .extend(interchange.source_tool_map(source_harness, &source));
            let mut clock = crate::policy::Clock::new(opts.now.as_deref());
            let plan = crate::writer::plan::plan(&source, dest, &opts);
            let violations = crate::strict::check_plan(&plan, opts.dest_protocol.as_ref());
            anyhow::ensure!(
                violations.is_empty(),
                "the document would violate the provider contract: {}",
                violations.join("; ")
            );
            let (document, native_compaction) = interchange.document(
                &source,
                &plan,
                opts.cwd
                    .as_deref()
                    .context("a working directory is required")?,
                &opts,
                &mut clock,
            )?;
            outln!(
                "{}",
                json!({
                    "document": document,
                    "native_compaction": native_compaction.map(|boundary| json!({
                        "keep_id": boundary.keep_id,
                        "summary_chars": boundary.summary.chars().count(),
                        "estimated_tokens": boundary.estimated_tokens,
                        "projected_tokens": boundary.projected_tokens,
                        "summarized_messages": boundary.summarized_messages,
                        "summarized_user_messages": boundary.summarized_user_messages,
                        "budget": boundary.budget,
                        "context_window": opts.native_budget.as_ref().map(|budget| budget.context),
                        "fits": boundary.fits,
                    })),
                    "turns": source.conversation().filter(|entry| matches!(entry.kind, crate::model::Kind::User { .. })).count(),
                    "interrupted_last_turn": source.interrupted_last_turn(),
                    "counts": {
                        "messages_in": plan.counts.messages_in,
                        "messages_out": plan.counts.messages_out,
                        "tools_translated": plan.counts.tools_translated,
                        "tools_text_form": plan.counts.tools_text_form,
                        "tools_omitted": plan.counts.tools_omitted,
                    },
                    "losses": crate::manifest::Manifest::losses_for(&plan.counts, source.interrupted_last_turn(), false),
                })
            )?;
        }
        "hop" => {
            no_more(operands, 2)?;
            let dest: HarnessId = operands
                .get(1)
                .context("hop needs a destination harness")?
                .parse()?;
            crate::harnesses::destination(dest)?;
            // The destination writes the session; the source summarizes it when asked to.
            let starts = if summary {
                vec![dest, harness]
            } else {
                vec![dest]
            };
            flags.check_exes("hop", &starts, Some(harness))?;
            flags.check_write_flags(dest)?;
            let selection = flags.compaction(harness)?;
            // The writer and optional resume use the destination's environment, or the
            // installation --dest-root names. Check reservations there before reading the source.
            let (destination_roots, engine) = hop_destination(&flags, dest, destination_roots)?;
            flags.check_destination(dest, &destination_roots, summary)?;
            // The source is read once, by the same path the library uses: a session that is not
            // there is refused (exit 2), one that cannot be read needs recovery (exit 5).
            let source = match (flags.from_file.as_deref(), flags.all_branches) {
                (Some(path), false) => crate::hop::export_path(harness, std::path::Path::new(path)),
                (Some(path), true) => {
                    crate::hop::export_path_all_branches(harness, std::path::Path::new(path))
                }
                (None, all) => {
                    let id = operands.first().context("hop needs a session id")?;
                    let source = SessionRef::id(harness, *id);
                    if all {
                        crate::hop::export_all_branches(&source, &roots)
                    } else {
                        crate::hop::export(&source, &roots)
                    }
                }
            }
            .map_err(anyhow::Error::new)?;
            let manifest = ManifestOutput::prepare(
                flags.manifest.as_deref(),
                &[
                    flags.from_file.as_deref(),
                    source.meta.source_path.as_deref(),
                    flags.dest_path.as_deref(),
                    flags.metadata_file.as_deref(),
                    flags.tool_map.as_deref(),
                ],
                &[(harness, &roots), (dest, &destination_roots)],
            )?;
            if let Some(expected) = flags.expect_sha256.as_deref() {
                let actual = SourceFacts::of(&source).content_sha256;
                if !expected.eq_ignore_ascii_case(&actual) {
                    return Err(anyhow::Error::new(HopError::SourceChanged {
                        expected: expected.to_string(),
                        actual,
                    }));
                }
            }
            let mut opts = flags.import_opts(
                harness,
                dest,
                &source,
                &destination_roots,
                engine.as_deref(),
            )?;
            // Compaction (including a source-model summary) uses the source store.
            let (selected, summary) =
                crate::hop::compact(&source, &selection, &roots).map_err(anyhow::Error::new)?;
            opts.summary = summary;
            let result = if flags.children {
                crate::children::import_with_children(dest, &selected, &source, &roots, &opts)
            } else {
                crate::hop::import(dest, &selected, &opts)
            };
            deliver(result, manifest)?;
        }
        other => anyhow::bail!("unknown command {other}\n\n{USAGE}"),
    }
    Ok(())
}

struct HarnessStoreInfo {
    path: Option<std::path::PathBuf>,
    origin: &'static str,
    state: String,
    sessions: String,
    forks: String,
}

fn store_path(harness: HarnessId, roots: &StoreRoots) -> Option<&std::path::Path> {
    crate::harnesses::get(harness).store_root(roots)
}

fn store_env_name(harness: HarnessId) -> &'static str {
    crate::catalog::store_env(harness)
}

/// The harness whose catalog `binary.flag` is `arg`.
fn exe_flag_harness(arg: &str) -> Option<HarnessId> {
    HarnessId::ALL
        .into_iter()
        .find(|harness| crate::catalog::binary_flag(*harness) == arg)
}

/// A harness's place in [`Flags::exes`].
fn exe_slot_index(harness: HarnessId) -> usize {
    HarnessId::ALL
        .iter()
        .position(|candidate| *candidate == harness)
        .expect("every harness is in HarnessId::ALL")
}

/// What the catalog says about lineage, in one line: the fields when the store records them, or
/// that it does not and why.
fn lineage_info(harness: HarnessId) -> String {
    let lineage = &crate::catalog::entry(harness).lineage;
    if lineage.recorded {
        format!("recorded: {}", lineage.fields.join(", "))
    } else {
        format!("not recorded ({})", lineage.note)
    }
}

fn inspect_store(harness: HarnessId, roots: &StoreRoots) -> HarnessStoreInfo {
    use std::path::Path;
    let path = store_path(harness, roots).map(Path::to_path_buf);
    let explicit = std::env::var_os(store_env_name(harness)).is_some_and(|value| !value.is_empty());
    let origin = if explicit { "environment" } else { "default" };
    // The forks of a store whose harness records no lineage, or `count` (nothing read: unknown).
    let forks_or = |count: &str| {
        if crate::catalog::lineage_recorded(harness) {
            count.to_string()
        } else {
            "unknown (not recorded)".to_string()
        }
    };
    let missing = || HarnessStoreInfo {
        path: path.clone(),
        origin,
        state: "not found".into(),
        sessions: "unknown".into(),
        forks: forks_or("unknown"),
    };
    let Some(path) = path.clone() else {
        return missing();
    };
    if crate::harnesses::get(harness).store_is_in_memory(&path) {
        return HarnessStoreInfo {
            path: Some(path),
            origin,
            state: "non-persistent (:memory:)".into(),
            sessions: "unknown".into(),
            forks: "unknown".into(),
        };
    }
    if !path.exists() {
        return missing();
    }
    // Nothing in it (no file, at any depth): no session, and no layout to recognize.
    if holds_no_file(&path) {
        return HarnessStoreInfo {
            path: Some(path),
            origin,
            state: "empty".into(),
            sessions: "0".into(),
            forks: forks_or("0"),
        };
    }
    // Antigravity IDE keeps Antigravity CLI's layout: detection names the CLI for both.
    let adapter = crate::harnesses::get(harness);
    let layout = adapter.detected_as();
    let recognized = crate::detect::detect_store(&path)
        .iter()
        .any(|detection| detection.harness == layout);
    if !recognized && !explicit {
        return HarnessStoreInfo {
            path: Some(path),
            origin,
            state: "present, layout not recognized".into(),
            sessions: "unknown".into(),
            forks: forks_or("unknown"),
        };
    }
    let stats = adapter.store_stats(roots);
    let oneline = |error: &str| error.replace(['\r', '\n'], " ");
    // A successful count for a database-file store confirms its session table, even when empty.
    let database_file = path.is_file() && adapter.store_folder(&path) != path;
    let state = match (&stats.sessions, recognized) {
        (Ok(_), true) => "recognized".to_string(),
        (Err(error), true) => format!("recognized, read error: {}", oneline(error)),
        (Ok(count), false) if *count > 0 || database_file => "recognized".to_string(),
        (Ok(_), false) => "configured, layout not recognized".to_string(),
        (Err(error), false) => format!(
            "configured, layout not recognized, read error: {}",
            oneline(error)
        ),
    };
    let sessions = stats
        .sessions
        .map(|count| count.to_string())
        .unwrap_or_else(|_| "unknown".into());
    let forks = match stats.forks {
        Some(Ok(count)) => count.to_string(),
        Some(Err(error)) => format!("unknown ({})", oneline(&error)),
        None => "unknown (not recorded)".into(),
    };
    HarnessStoreInfo {
        path: Some(path),
        origin,
        state,
        sessions,
        forks,
    }
}

/// Whether the store at `path` holds no file at all: an empty file, or a folder whose tree has
/// only folders in it. A link inside it is not followed and counts as something held; whatever
/// cannot be read does too.
fn holds_no_file(path: &std::path::Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_dir() {
        return meta.is_file() && meta.len() == 0;
    }
    let Ok(mut entries) = std::fs::read_dir(path) else {
        return false;
    };
    entries.all(|entry| {
        entry.is_ok_and(|entry| {
            entry.file_type().is_ok_and(|kind| kind.is_dir()) && holds_no_file(&entry.path())
        })
    })
}

fn print_harnesses() -> Result<()> {
    use crate::exe::Source;
    let roots = StoreRoots::standard();
    outln!(
        "mukade harnesses - local inventory; store reads are read-only (catalog {}, {} supported)",
        crate::catalog::catalog().schema,
        HarnessId::ALL.len()
    )?;
    for harness in HarnessId::ALL {
        let entry = crate::catalog::entry(harness);
        let (binary, source) = crate::exe::resolve_source(harness, None);
        let absent = crate::exe::named_but_absent(&binary, source);
        let status = match source {
            _ if absent => "configured, no such file",
            Source::Override | Source::Env => "configured",
            Source::Path | Source::WellKnown => "installed",
            Source::Name => "not found",
        };
        let version = if source == Source::Name || absent {
            "unknown".to_string()
        } else {
            crate::exe::version_of_in(&binary, None).unwrap_or_else(|| "unknown".into())
        };
        let source = match source {
            Source::Override => entry.binary.flag.as_str(),
            Source::Env => entry.binary.env.as_str(),
            Source::Path => "PATH",
            Source::WellKnown => "catalog location",
            Source::Name => "not on PATH, no catalog location",
        };
        let store = inspect_store(harness, &roots);
        outln!("\n{} ({}) - {}", harness.as_str(), entry.display, status)?;
        outln!("  binary:   {} [{}]", binary, source)?;
        outln!("  version:  {}", version)?;
        outln!(
            "  store:    {} [{}; {}]",
            store
                .path
                .as_deref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "unknown".into()),
            store_env_name(harness),
            store.origin
        )?;
        let config = crate::catalog::config_root(harness);
        outln!(
            "  config:   {}",
            match (&config, crate::catalog::config_env(harness)) {
                (Some((path, origin)), Some(env)) =>
                    format!("{} [{env}; {origin}]", path.display()),
                (Some((path, origin)), None) => format!("{} [{origin}]", path.display()),
                (None, _) => "unknown".into(),
            }
        )?;
        outln!("  status:   {}", store.state)?;
        outln!("  sessions: {}", store.sessions)?;
        outln!("  forks:    {}", store.forks)?;
        outln!("  lineage:  {}", lineage_info(harness))?;
        outln!(
            "  layout:   {}",
            crate::catalog::layout(harness).join(" | ")
        )?;
    }
    Ok(())
}

/// What `harnesses --json` prints: every harness, or the one named. No store is opened, and each
/// version is asked for at most once per executable file ([`crate::exe::version_of`]), in parallel.
fn harnesses_json(only: Option<HarnessId>) -> serde_json::Value {
    let rows: Vec<serde_json::Value> = std::thread::scope(|scope| {
        let probes: Vec<_> = HarnessId::ALL
            .into_iter()
            .filter(|harness| only.is_none_or(|only| only == *harness))
            .map(|harness| scope.spawn(move || harness_json(harness)))
            .collect();
        probes
            .into_iter()
            .map(|probe| probe.join().expect("a probe does not panic"))
            .collect()
    });
    json!({ "schema": "mukade.harnesses/1", "harnesses": rows })
}

fn harness_json(harness: HarnessId) -> serde_json::Value {
    use crate::exe::Source;
    let (binary, source) = crate::exe::resolve_source(harness, None);
    let source = match source {
        Source::Override => Some("override"),
        Source::Env => Some("environment"),
        Source::Path => Some("path"),
        Source::WellKnown => Some("catalog"),
        // The plain command name is what a spawn would try, not an executable that was found.
        Source::Name => None,
    };
    let text = |path: std::path::PathBuf| path.to_string_lossy().into_owned();
    let default =
        crate::catalog::config_default_with(harness, &crate::catalog::Vars::from_env()).map(text);
    json!({
        "harness": harness.as_str(),
        "name": crate::catalog::entry(harness).display,
        "executable": source.map(|source| json!({ "path": binary, "source": source })),
        "version": source.and_then(|_| crate::exe::version_of(&binary)),
        "config": crate::catalog::config_root(harness).map(|(path, source)| {
            json!({ "path": text(path), "source": source, "default": default })
        }),
        // What `mukade ask` and `mukade models` can do with it.
        "ask": crate::harnesses::get(harness).can_ask(),
        "models": crate::models::source(harness).map(crate::models::ModelSource::as_str),
        "no_tools": no_tools_json(harness),
        "system": match crate::harnesses::get(harness).system_prompt() {
            crate::harnesses::SystemPrompt::Native { how } => json!({ "mode": "native", "how": how }),
            crate::harnesses::SystemPrompt::Prepended => json!({ "mode": "prepended" }),
        },
    })
}

/// Whether `mukade ask <harness> --no-tools` runs: with the harness's switches (`how`) that take
/// every tool away (`partial: false`) or leave some (`partial: true`, what is left in
/// `remaining`), and the harness arguments it takes after `--` (`args`: each option's `names`,
/// and its `value`: `none`, `any`, or `keys`, the settings it may set; an option with a value
/// says with `equals` whether a long name takes it after `=` too); or refused (`reason`, the
/// error the ask gives).
fn no_tools_json(harness: HarnessId) -> serde_json::Value {
    use crate::harnesses::{ArgValue, NoTools};
    let no_tools = crate::harnesses::get(harness).no_tools();
    let args: Vec<serde_json::Value> = no_tools
        .allowed_args()
        .iter()
        .map(|option| match option.value {
            ArgValue::None => json!({ "names": option.names, "value": "none" }),
            ArgValue::Any => {
                json!({ "names": option.names, "value": "any", "equals": option.equals })
            }
            ArgValue::Keys(keys) => json!({
                "names": option.names,
                "value": "keys",
                "keys": keys,
                "equals": option.equals,
            }),
        })
        .collect();
    match no_tools {
        NoTools::Supported { how, .. } => {
            json!({ "supported": true, "partial": false, "how": how, "args": args })
        }
        NoTools::Partial { how, remaining, .. } => json!({
            "supported": true,
            "partial": true,
            "how": how,
            "remaining": remaining,
            "args": args,
        }),
        NoTools::Refused(reason) => json!({ "supported": false, "reason": reason }),
    }
}

/// Hand back a written session: the manifest file first, when one was asked for, then the receipt
/// on stdout, so a reader that closes the output early loses neither. The receipt is printed
/// whatever failed after the write, so a caller always learns what was written, and the failure
/// keeps its own exit code: a resume that failed after the write (§5), a subagent session that
/// was not written, a manifest that could not be saved ([`ManifestUnsaved`], exit 5). A closed
/// output hides none of them.
fn deliver(result: Result<Receipt, HopError>, manifest: Option<ManifestOutput<'_>>) -> Result<()> {
    let (receipt, failure) = match result {
        Ok(receipt) => (receipt, None),
        Err(HopError::ResumeFailed { reason, receipt }) => {
            let written = (*receipt).clone();
            (written, Some(HopError::ResumeFailed { reason, receipt }))
        }
        Err(HopError::ChildWriteFailed {
            reason,
            receipt,
            uncertain,
        }) => {
            let written = (*receipt).clone();
            (
                written,
                Some(HopError::ChildWriteFailed {
                    reason,
                    receipt,
                    uncertain,
                }),
            )
        }
        Err(other) => return Err(anyhow::Error::new(other)),
    };
    // One line per subagent session written, so a person sees where each went.
    for child in receipt.manifest["children"]
        .as_array()
        .into_iter()
        .flatten()
    {
        eprintln!(
            "child {} -> {} ({})",
            child["source_id"].as_str().unwrap_or("?"),
            child["dest_id"].as_str().unwrap_or("?"),
            match child["link"].as_str() {
                Some("native") => "linked to its parent",
                _ => "not linked: the destination has no link",
            }
        );
    }
    if let Some(earlier) = receipt.manifest.get("earlier") {
        eprintln!(
            "mukade: this session was already written here, unchanged, as {} ({}, {}); this is a new copy",
            earlier["dest_id"].as_str().unwrap_or("?"),
            earlier["location"].as_str().unwrap_or("?"),
            earlier["time"].as_str().unwrap_or("?"),
        );
    }
    if let Some(error) = receipt.manifest["registry"]["error"].as_str() {
        eprintln!(
            "mukade: the hop registry was not updated ({error}); set {}=off to turn it off",
            crate::registry::ENV
        );
    }
    let unsaved = manifest.and_then(|output| {
        output.save(&receipt).err().map(|cause| ManifestUnsaved {
            location: receipt.location.clone(),
            path: output.path.display().to_string(),
            cause,
        })
    });
    let printed = outln!(
        "{}",
        json!({
            "id": receipt.dest_id,
            "location": receipt.location,
            "resume": receipt.resume_command,
            "manifest": receipt.manifest,
            "resume_output": receipt.resume_output,
        })
    );
    match (failure, unsaved) {
        (Some(error), unsaved) => {
            if let Some(unsaved) = unsaved {
                eprintln!("{:#}", anyhow::Error::new(unsaved));
            }
            Err(anyhow::Error::new(error))
        }
        (None, Some(unsaved)) => Err(anyhow::Error::new(unsaved)),
        (None, None) => printed.map_err(Into::into),
    }
}

struct ManifestOutput<'a> {
    path: &'a Path,
    protected: Vec<PathBuf>,
}

impl<'a> ManifestOutput<'a> {
    fn prepare(
        path: Option<&'a str>,
        files: &[Option<&str>],
        stores: &[(HarnessId, &StoreRoots)],
    ) -> Result<Option<Self>> {
        let Some(path) = path else { return Ok(None) };
        let path = Path::new(path);
        let mut protected: Vec<_> = files
            .iter()
            .flatten()
            .map(|file| PathBuf::from(*file))
            .collect();
        protected.extend(
            stores.iter().filter_map(|(harness, roots)| {
                crate::harnesses::get(*harness).store_database(roots)
            }),
        );
        protected.sort_unstable();
        protected.dedup();
        for file in &protected {
            crate::portable::protect_export_source(path, file).map_err(|error| {
                HopError::Unsupported(format!("unsafe --manifest path: {error:#}"))
            })?;
        }
        let output = Self { path, protected };
        crate::portable::resolve_write_path(path)
            .map_err(anyhow::Error::from)
            .and_then(|target| output.check_existing(&target))
            .map_err(|error| HopError::Unsupported(format!("unsafe --manifest path: {error:#}")))?;
        Ok(Some(output))
    }

    // Let callers reuse a previous manifest or an empty output file. This also protects native
    // files whose paths only the harness knows, including an implicit OpenCode database.
    fn check_existing(&self, target: &Path) -> Result<()> {
        use serde::de::IgnoredAny;
        use std::fs::File;
        use std::io::{ErrorKind, Read};

        #[derive(serde::Deserialize)]
        struct Library {
            name: String,
        }
        #[derive(serde::Deserialize)]
        struct SavedManifest {
            library: Library,
            #[serde(rename = "source")]
            _source: IgnoredAny,
            #[serde(rename = "dest")]
            _dest: IgnoredAny,
        }

        if let Some(name) = target.file_name().and_then(|name| name.to_str())
            && let Some(base) = ["-wal", "-shm", "-journal"]
                .into_iter()
                .find_map(|suffix| name.strip_suffix(suffix))
        {
            let database = target.with_file_name(base);
            if database.is_file() {
                let mut header = [0; 16];
                match File::open(&database)?.read_exact(&mut header) {
                    Ok(()) => anyhow::ensure!(
                        &header != b"SQLite format 3\0",
                        "would replace a sidecar of {}",
                        database.display()
                    ),
                    Err(error) if error.kind() == ErrorKind::UnexpectedEof => {}
                    Err(error) => return Err(error.into()),
                }
            }
        }
        let metadata = match target.metadata() {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        anyhow::ensure!(
            metadata.is_file(),
            "{} is not a regular file",
            self.path.display()
        );
        if metadata.len() > 0 {
            let reader = std::io::BufReader::new(File::open(target)?);
            anyhow::ensure!(
                serde_json::from_reader::<_, SavedManifest>(reader)
                    .is_ok_and(|manifest| manifest.library.name == crate::wire::LIBRARY),
                "{} holds something other than a Mukade manifest",
                self.path.display()
            );
        }
        Ok(())
    }

    fn save(&self, receipt: &Receipt) -> Result<()> {
        let check = |target: &Path| {
            let children = receipt.manifest["children"]
                .as_array()
                .into_iter()
                .flatten();
            let written = std::iter::once(receipt.location.as_str())
                .chain(children.filter_map(|child| child["dest_path"].as_str()))
                .map(Path::new);
            // Generated paths and children are known only after the native writer returns.
            for path in self.protected.iter().map(PathBuf::as_path).chain(written) {
                crate::portable::protect_export_source(target, path)?;
            }
            self.check_existing(target)
        };
        crate::portable::atomic_replace_checked(self.path, check, |file| {
            serde_json::to_writer_pretty(file, &receipt.manifest)?;
            Ok(())
        })
    }
}

/// A manifest that could not be saved once its session was written: the session is there and the
/// caller has to recover its record, so the command exits 5, as after a failed resume.
#[derive(Debug)]
struct ManifestUnsaved {
    location: String,
    path: String,
    cause: anyhow::Error,
}

impl std::fmt::Display for ManifestUnsaved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the session was written ({}), but its manifest could not be saved to {}",
            self.location, self.path
        )
    }
}

impl std::error::Error for ManifestUnsaved {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.cause.as_ref())
    }
}

/// The exit code of a command that failed with `error` (§5.5.2): 2 refused with a reason, 4 failed
/// and nothing changed, 5 failed and recovery needed, 1 a mistake on the command line or any other
/// failure.
pub fn exit_code(error: &anyhow::Error) -> i32 {
    if let Some(error) = error.downcast_ref::<HopError>() {
        return error.exit_code();
    }
    if let Some(error) = error.downcast_ref::<crate::ask::AskError>() {
        return error.exit_code();
    }
    if error.is::<ManifestUnsaved>() {
        return 5;
    }
    1
}

/// A listing refused because no store is configured (its variable is not set): `not found:`, exit
/// 2, as `overview`, `dump` and a hop's source refuse it, naming the default store `mukade
/// harnesses` reads, which `list` does not assume. Any other failure to list is returned as it is.
fn refused_listing(error: anyhow::Error, harness: HarnessId) -> anyhow::Error {
    let refused = error.chain().any(|cause| {
        matches!(
            cause.downcast_ref::<crate::reader::Lookup>(),
            Some(crate::reader::Lookup::NoStore(_))
        )
    });
    if !refused {
        return error;
    }
    let mut message = format!("{error:#}");
    if let Some(default) = store_path(harness, &StoreRoots::standard()) {
        message.push_str(&format!(
            " (the default store, which `mukade harnesses` reads, is {}: set {} to it, or pass \
             --root)",
            default.display(),
            store_env_name(harness)
        ));
    }
    anyhow::Error::new(HopError::NotFound(message))
}

/// The value of the flag at `i`. A value that is itself an option means the flag was given none.
fn next(rest: &[String], i: &mut usize) -> Result<String> {
    *i += 1;
    let flag = &rest[*i - 1];
    match rest.get(*i) {
        Some(value) if !value.starts_with("--") => Ok(value.clone()),
        Some(value) => anyhow::bail!("{flag} needs a value, not the option {value}"),
        None => anyhow::bail!("{flag} needs a value"),
    }
}

/// No positional argument is left unread: a stray one is a mistake, not something to ignore.
/// A `list` row, and an `overview`'s: the keys a caller of the CLI knows.
fn listing_row(info: crate::reader::SessionInfo) -> serde_json::Value {
    let mut row = json!({
        "id": info.id,
        "title": info.title,
        "cwd": info.cwd,
        "timestamp": info.updated,
        "location": info.path,
        "archived": info.archived,
        "unreadable": info.unreadable,
        "live": info.live,
    });
    // Only a session with a parent has the two keys: a root's row is as it was.
    if let (Some(parent), Some(object)) = (info.parent, row.as_object_mut()) {
        object.insert("parent".into(), json!(parent));
        object.insert(
            "kind".into(),
            json!(info.parent_kind.as_ref().map(ParentKind::name)),
        );
    }
    row
}

/// A dump can read a transcript file or an entire database used by the source harness.
fn protect_dump_output(
    output: Option<&std::path::Path>,
    source: Option<&str>,
    store: Option<&std::path::Path>,
) -> Result<()> {
    if let Some(output) = output {
        for source in source
            .map(std::path::Path::new)
            .into_iter()
            .chain(store.filter(|path| path.is_file()))
        {
            crate::portable::protect_export_source(output, source)?;
        }
    }
    Ok(())
}

fn write_dump(path: &std::path::Path, document: &str) -> Result<()> {
    crate::portable::atomic_replace(path, |file| {
        file.write_all(document.as_bytes())?;
        Ok(())
    })
}

/// The folder a session worked in, or the refusal (exit 2) when it has none.
fn session_folder(info: &crate::reader::SessionInfo) -> Result<std::path::PathBuf> {
    match crate::handoff::refusal(info) {
        Some(why) => Err(anyhow::Error::new(HopError::Unsupported(why))),
        None => Ok(std::path::PathBuf::from(
            info.cwd.as_deref().unwrap_or_default(),
        )),
    }
}

/// Resume by whole id, keeping the installation's store even when the working directory changes.
fn resume(harness: HarnessId, id: &str, roots: &StoreRoots, engine: Option<&str>) -> Result<()> {
    let info = crate::reader::for_harness(harness)?
        .overview(id, roots)
        .map_err(crate::hop::classify_read)?;
    let exe = crate::exe::resolve(harness, engine);
    let plan = crate::serve::actions::Resumed::plan(harness, roots, info, &exe)
        .map_err(|error| HopError::Unsupported(error.message))?;
    if let Some(reason) = plan.refusal {
        return Err(HopError::Unsupported(reason).into());
    }
    let (program, args) = plan
        .command
        .split_first()
        .context("no interactive resume command")?;
    let mut command = std::process::Command::new(crate::exe::absolute_program(program));
    command.args(args);
    roots.apply_to(harness, &mut command);
    if let Some(folder) = plan.folder() {
        command.current_dir(folder);
    }
    foreground(command)
}

/// Run `command` in `folder` with this process's own input and output, and exit with its status.
fn run_in(folder: &std::path::Path, command: &[String]) -> Result<()> {
    let (program, args) = command.split_first().context("the command is empty")?;
    let status = std::process::Command::new(crate::exe::spawnable(program))
        .args(args)
        .current_dir(folder)
        .status()
        .with_context(|| format!("start {program}"))?;
    if status.success() {
        return Ok(());
    }
    std::process::exit(status.code().unwrap_or(1));
}

fn no_more(operands: &[&str], expected: usize) -> Result<()> {
    match operands.get(expected) {
        Some(extra) => anyhow::bail!("unexpected argument {extra}\n\n{USAGE}"),
        None => Ok(()),
    }
}

/// The commands that write a destination session (`document` prints it as OpenCode's document).
const WRITERS: &[&str] = &["hop", "write", "document"];

/// One row of [`OPTIONS`]: options that go together, the commands that take them, and what the
/// refusal adds to "<options> is supported only by <commands>".
struct Taken {
    options: &'static [&'static str],
    by: &'static [&'static str],
    note: &'static str,
}

/// The stand-in for every `--<harness>-exe` in [`OPTIONS`].
const EXE_OPTION: &str = "--<harness>-exe";

/// Which commands take each option of the main parser: the one place that says it. An option
/// given to a command not in its row is refused (exit 1) before anything is read or started.
/// `--timing` goes with every command and is in no row.
const OPTIONS: &[Taken] = &[
    Taken::by(&["--cwd"], WRITERS),
    Taken::by(&["--dest-version"], &["hop", "write"]),
    Taken::by(&["--dest-protocol"], WRITERS),
    Taken::by(&["--dest-shell"], WRITERS),
    Taken::by(&["--model-provider"], WRITERS),
    Taken::by(&["--model"], WRITERS),
    Taken::by(&["--project-id"], WRITERS),
    Taken::by(&["--dest-id", "--dest-agent", "--metadata-file"], WRITERS),
    Taken::by(&["--dest-path"], &["hop", "write"]),
    Taken::by(&["--tool-map"], WRITERS),
    Taken::by(&["--without-tools"], WRITERS),
    Taken::by(&["--interrupted"], WRITERS),
    Taken::by(&["--reasoning"], WRITERS),
    Taken::by(&["--expect-sha256"], &["hop"]),
    // `document` takes `native` alone: any other mode is refused before this table.
    Taken {
        options: &["--compaction"],
        by: &["dump", "hop", "document"],
        note: " (document: native only)",
    },
    Taken::by(
        &["--keep-turns", "--summary-model", "--summary-timeout"],
        &["dump", "hop"],
    ),
    Taken::by(&["--intent"], &["dump", "hop"]),
    Taken::by(
        &[
            "--context-window",
            "--max-output-tokens",
            "--text-token-factor",
        ],
        &["document", "hop"],
    ),
    Taken::by(&["--resume-prompt"], &["hop", "write"]),
    Taken::by(&["--manifest"], &["hop", "write"]),
    Taken::by(&["--from-file"], &["dump", "hop", "document"]),
    Taken::by(&["--all-branches"], &["dump", "hop", "document"]),
    Taken::by(&["--archived"], &["list"]),
    Taken::by(&["--children"], &["list", "dump", "hop", "write"]),
    Taken::by(&["--output"], &["dump"]),
    Taken::by(&["--clip", "--stream"], &["dump"]),
    Taken::by(
        &["--root"],
        &[
            "list", "overview", "resume", "work", "handoff", "dump", "hop", "write", "document",
        ],
    ),
    Taken {
        options: &["--dest-root"],
        by: &["hop"],
        note: ": it names the destination's installation",
    },
    Taken::by(&["--depth"], &["scan"]),
    Taken::by(&["--json"], &["work", "harnesses"]),
    Taken::by(&["--run"], &["handoff"]),
    // Each names the binary of one harness; the command must also start that harness
    // ([`Flags::check_exes`]).
    Taken {
        options: &[EXE_OPTION],
        by: &["hop", "write", "document", "handoff", "resume", "dump"],
        note: ", where they start that harness (dump only to summarize)",
    },
];

/// The commands of the main parser, and what the few that take almost nothing do take.
const COMMANDS: &[(&str, &str)] = &[
    ("list", ""),
    ("overview", ""),
    ("resume", ""),
    ("work", ""),
    ("handoff", ""),
    ("dump", ""),
    ("write", ""),
    ("document", ""),
    ("hop", ""),
    ("detect", "detect takes no options"),
    ("scan", "scan takes only --depth"),
    ("intents", "intents takes no options"),
    ("harnesses", "harnesses takes no options but --json"),
];

impl Taken {
    const fn by(options: &'static [&'static str], by: &'static [&'static str]) -> Self {
        Taken {
            options,
            by,
            note: "",
        }
    }
}

/// "a", "a and b", "a, b and c".
fn and_list(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Refuse every option `command` does not take ([`OPTIONS`]). A command this parser does not
/// know is left to the refusal that names it.
fn check_options(command: &str, flags: &Flags) -> Result<()> {
    let Some((_, takes)) = COMMANDS.iter().find(|(name, _)| *name == command) else {
        return Ok(());
    };
    for option in flags.given() {
        let row_name = if exe_flag_harness(option).is_some() {
            EXE_OPTION
        } else {
            option
        };
        let row = OPTIONS
            .iter()
            .find(|row| row.options.contains(&row_name))
            .expect("every option of the parser has a row in OPTIONS");
        if row.by.contains(&command) {
            continue;
        }
        let named = if row_name == EXE_OPTION {
            option.to_string()
        } else {
            and_list(row.options)
        };
        let verb = if row.options.len() == 1 { "is" } else { "are" };
        let takes = if takes.is_empty() {
            String::new()
        } else {
            format!("; {takes}")
        };
        anyhow::bail!(
            "{named} {verb} supported only by {}{}{takes}",
            and_list(row.by),
            row.note
        );
    }
    Ok(())
}

#[derive(Default, PartialEq, Eq)]
struct Flags {
    cwd: Option<String>,
    dest_version: Option<String>,
    dest_protocol: Option<String>,
    dest_shell: Option<String>,
    model_provider: Option<String>,
    model: Option<String>,
    project_id: Option<String>,
    dest_id: Option<String>,
    dest_path: Option<String>,
    dest_agent: Option<String>,
    metadata_file: Option<String>,
    tool_map: Option<String>,
    without_tools: bool,
    interrupted: Option<String>,
    expect_sha256: Option<String>,
    reasoning: Option<String>,
    compaction: Option<String>,
    keep_turns: Option<String>,
    context_window: Option<String>,
    max_output_tokens: Option<String>,
    text_token_factor: Option<String>,
    intent: Option<String>,
    summary_model: Option<String>,
    summary_timeout: Option<String>,
    resume_prompt: Option<String>,
    from_file: Option<String>,
    all_branches: bool,
    archived: Option<String>,
    children: bool,
    manifest: Option<String>,
    output: Option<String>,
    clip: Option<String>,
    stream: bool,
    root: Option<String>,
    dest_root: Option<String>,
    depth: Option<String>,
    json: bool,
    run: bool,
    /// The `--<harness>-exe` values, in [`HarnessId::ALL`] order.
    exes: [Option<String>; HarnessId::ALL.len()],
}

impl Flags {
    /// The options given, as the command line names them: every field is here, so an option
    /// added to the parser cannot escape [`check_options`].
    fn given(&self) -> Vec<&'static str> {
        let Flags {
            cwd,
            dest_version,
            dest_protocol,
            dest_shell,
            model_provider,
            model,
            project_id,
            dest_id,
            dest_path,
            dest_agent,
            metadata_file,
            tool_map,
            without_tools,
            interrupted,
            expect_sha256,
            reasoning,
            compaction,
            keep_turns,
            context_window,
            max_output_tokens,
            text_token_factor,
            intent,
            summary_model,
            summary_timeout,
            resume_prompt,
            from_file,
            all_branches,
            archived,
            children,
            manifest,
            output,
            clip,
            stream,
            root,
            dest_root,
            depth,
            json,
            run,
            exes,
        } = self;
        let mut given: Vec<&'static str> = [
            ("--cwd", cwd.is_some()),
            ("--dest-version", dest_version.is_some()),
            ("--dest-protocol", dest_protocol.is_some()),
            ("--dest-shell", dest_shell.is_some()),
            ("--model-provider", model_provider.is_some()),
            ("--model", model.is_some()),
            ("--project-id", project_id.is_some()),
            ("--dest-id", dest_id.is_some()),
            ("--dest-path", dest_path.is_some()),
            ("--dest-agent", dest_agent.is_some()),
            ("--metadata-file", metadata_file.is_some()),
            ("--tool-map", tool_map.is_some()),
            ("--without-tools", *without_tools),
            ("--interrupted", interrupted.is_some()),
            ("--expect-sha256", expect_sha256.is_some()),
            ("--reasoning", reasoning.is_some()),
            ("--compaction", compaction.is_some()),
            ("--keep-turns", keep_turns.is_some()),
            ("--context-window", context_window.is_some()),
            ("--max-output-tokens", max_output_tokens.is_some()),
            ("--text-token-factor", text_token_factor.is_some()),
            ("--intent", intent.is_some()),
            ("--summary-model", summary_model.is_some()),
            ("--summary-timeout", summary_timeout.is_some()),
            ("--resume-prompt", resume_prompt.is_some()),
            ("--from-file", from_file.is_some()),
            ("--all-branches", *all_branches),
            ("--archived", archived.is_some()),
            ("--children", *children),
            ("--manifest", manifest.is_some()),
            ("--output", output.is_some()),
            ("--clip", clip.is_some()),
            ("--stream", *stream),
            ("--root", root.is_some()),
            ("--dest-root", dest_root.is_some()),
            ("--depth", depth.is_some()),
            ("--json", *json),
            ("--run", *run),
        ]
        .into_iter()
        .filter_map(|(name, set)| set.then_some(name))
        .collect();
        given.extend(
            HarnessId::ALL
                .into_iter()
                .zip(exes)
                .filter(|(_, exe)| exe.is_some())
                .map(|(harness, _)| crate::catalog::binary_flag(harness)),
        );
        given
    }

    /// Refuse an `--<harness>-exe` for a harness the command does not start: `starts` are the
    /// ones it does. `source` is the source of a dump or a hop, which only a summary starts.
    fn check_exes(
        &self,
        command: &str,
        starts: &[HarnessId],
        source: Option<HarnessId>,
    ) -> Result<()> {
        let Some(harness) = HarnessId::ALL
            .into_iter()
            .find(|harness| self.exe_flag(*harness).is_some() && !starts.contains(harness))
        else {
            return Ok(());
        };
        let names: Vec<&str> = starts.iter().map(|harness| harness.as_str()).collect();
        let started = if names.is_empty() {
            "no harness".to_string()
        } else {
            format!("only {}", and_list(&names))
        };
        let mut message = format!(
            "{} is not used here: this {command} starts {started}",
            crate::catalog::binary_flag(harness)
        );
        if source == Some(harness) {
            message.push_str(&format!(
                "; it starts its source, {}, only for --compaction summary or --intent",
                harness.as_str()
            ));
            if let Some(read) = crate::harnesses::get(harness).store_read_starts() {
                message.push_str(&format!(" ({read})"));
            }
        }
        anyhow::bail!(message)
    }

    /// `--dest-protocol`: one of the three protocols, by any of the names a provider gives it.
    fn dest_protocol(&self) -> Result<Option<Protocol>> {
        match self.dest_protocol.as_deref() {
            None => Ok(None),
            Some(name) => match Protocol::from_provider(name) {
                Protocol::Other(_) => anyhow::bail!(
                    "unknown --dest-protocol {name} (anthropic-messages, openai-responses, openai-chat)"
                ),
                protocol => Ok(Some(protocol)),
            },
        }
    }

    /// `--interrupted`: whether the work of the turns the source never finished travels.
    fn interrupted(&self) -> Result<crate::writer::Interrupted> {
        match self.interrupted.as_deref() {
            None | Some("keep") => Ok(crate::writer::Interrupted::Keep),
            Some("drop") => Ok(crate::writer::Interrupted::Drop),
            Some(other) => anyhow::bail!("unknown --interrupted {other} (keep, drop)"),
        }
    }

    /// Everything an import needs, from the flags plus the destination's own configuration.
    fn import_opts(
        &self,
        source_harness: HarnessId,
        dest: HarnessId,
        session: &crate::model::Session,
        roots: &StoreRoots,
        engine: Option<&str>,
    ) -> Result<ImportOpts> {
        let write = self.write_opts(dest, session, roots, engine)?;
        Ok(ImportOpts {
            cwd: self.cwd.clone().or_else(|| session.meta.cwd.clone()),
            roots: roots.clone(),
            reasoning: write.reasoning,
            source_facts: SourceFacts {
                harness: source_harness.as_str().to_string(),
                ..SourceFacts::of(session)
            },
            write: WriteDetails {
                dest_version: write.dest_version,
                dest_protocol: write.dest_protocol,
                dest_shell: write.dest_shell,
                offered: write.offered,
                model_provider: write.model_provider,
                model: write.model,
                project_id: write.project_id,
                dest_id: write.dest_id,
                dest_path: write.dest_path,
                dest_agent: write.dest_agent,
                metadata: write.metadata,
                tool_map: write.tool_map,
                without_tools: write.without_tools,
                interrupted: write.interrupted,
                now: write.now,
                exe: write.exe,
            },
            resume: self
                .resume_prompt
                .clone()
                .map(crate::hop::ResumePrompt::new),
            compaction: self.compaction.clone().unwrap_or_else(|| "none".into()),
            summary: None,
            native_budget: match self.compaction.as_deref() {
                Some("native") => Some(self.native_budget()?),
                _ => None,
            },
        })
    }

    /// The destination's own rules ([`crate::harnesses::Destination::validate_write`]) on the reserved
    /// id, the agent and the metadata the flags ask for, before a store is read or a process
    /// started. The metadata file is read later: here only its presence counts.
    fn check_write_flags(&self, harness: HarnessId) -> Result<()> {
        crate::harnesses::destination(harness)?.validate_write(&WriteOpts {
            dest_id: self.dest_id.clone(),
            dest_agent: self.dest_agent.clone(),
            metadata: self
                .metadata_file
                .as_ref()
                .map(|_| serde_json::Value::Object(serde_json::Map::new())),
            ..WriteOpts::default()
        })
    }

    /// Validate the reservation before a hop reads its source or calls its model.
    fn check_destination(
        &self,
        harness: HarnessId,
        roots: &StoreRoots,
        summary: bool,
    ) -> Result<()> {
        let opts = WriteOpts {
            roots: roots.clone(),
            dest_path: self.dest_path.as_deref().map(std::path::PathBuf::from),
            dest_id: self.dest_id.clone(),
            metadata: self.metadata_file.as_ref().map(|_| serde_json::json!({})),
            ..WriteOpts::default()
        };
        crate::hop::check_write_target(harness, &opts, summary).map_err(anyhow::Error::new)
    }

    /// `engine` is the executable the destination installation keeps beside its store: an
    /// explicit `--<harness>-exe` wins over it, and it wins over `MUKADE_*_EXE` and `PATH`.
    fn write_opts(
        &self,
        harness: HarnessId,
        session: &crate::model::Session,
        roots: &StoreRoots,
        engine: Option<&str>,
    ) -> Result<WriteOpts> {
        self.check_write_flags(harness)?;
        let metadata = match self.metadata_file.as_deref() {
            None => None,
            Some(file) => {
                let info =
                    std::fs::metadata(file).with_context(|| format!("metadata file {file}"))?;
                anyhow::ensure!(
                    info.is_file() && info.len() <= 1_048_576,
                    "metadata file must be a regular file no larger than 1 MiB"
                );
                let value: serde_json::Value = serde_json::from_slice(&std::fs::read(file)?)
                    .with_context(|| format!("parse metadata file {file}"))?;
                anyhow::ensure!(value.is_object(), "session metadata must be a JSON object");
                Some(value)
            }
        };
        let tool_map = match self.tool_map.as_deref() {
            None => Vec::new(),
            Some(file) => {
                let info = std::fs::metadata(file).with_context(|| format!("tool map {file}"))?;
                anyhow::ensure!(
                    info.is_file() && info.len() <= 1_048_576,
                    "tool map must be a regular file no larger than 1 MiB"
                );
                let entries: Vec<(String, String, serde_json::Value, serde_json::Value)> =
                    serde_json::from_slice(&std::fs::read(file)?)
                        .with_context(|| format!("parse tool map {file}"))?;
                anyhow::ensure!(
                    entries.len() <= 4096
                        && entries
                            .iter()
                            .all(|(source, destination, original, mapped)| !source.is_empty()
                                && !destination.is_empty()
                                && source.len() <= 256
                                && destination.len() <= 256
                                && original.is_object()
                                && mapped.is_object()),
                    "invalid tool map"
                );
                entries
            }
        };
        let reasoning = match self.reasoning.as_deref() {
            None | Some("drop_foreign") => ReasoningPolicy::DropForeign,
            Some("as_text") => ReasoningPolicy::AsText,
            Some("drop") => ReasoningPolicy::Drop,
            Some(other) => {
                anyhow::bail!("unknown --reasoning {other} (drop_foreign, as_text, drop)")
            }
        };
        let dest_protocol = self
            .dest_protocol()?
            .or_else(|| crate::policy::destination_protocol(harness));
        let cwd = self.cwd.clone().or_else(|| session.meta.cwd.clone());
        let project = cwd.as_deref().map(std::path::Path::new);
        // The flag, else the shell the destination's own configuration or platform names.
        let dest_shell = match self.dest_shell.as_deref() {
            Some(name) if name.trim().eq_ignore_ascii_case("none") => None,
            Some(name) => match crate::writer::plan::shell_of(name) {
                Some(shell) => Some(shell),
                None => anyhow::bail!(
                    "unknown --dest-shell {name} (bash, sh, zsh, dash, ksh, posix, powershell, pwsh, none)"
                ),
            },
            None => crate::dest::shell_in(harness, roots, project),
        };
        let offered = crate::tools::offered_in(harness, roots, project);
        // What the *destination* is configured to use, when the caller did not state it. OpenCode's
        // interchange format refuses a model reference without a provider, and Codex stamps the
        // provider its own config names, so both are read from the destination's own files.
        let configured = crate::dest::configured_model_in(harness, roots);
        let model_provider = self
            .model_provider
            .clone()
            .or_else(|| configured.as_ref().map(|(provider, _)| provider.clone()));
        let model = self
            .model
            .clone()
            .or_else(|| configured.as_ref().and_then(|(_, model)| model.clone()));
        // The binary to spawn. An explicit override (the harness's flag, or its MUKADE_*_EXE)
        // travels with the write so the resume command names it too; probes resolve the whole
        // chain — PATH, then the well-known install locations — so a default install is found
        // with no flag at all.
        let stated_exe = self.exe_flag(harness).filter(|v| !v.is_empty()).or(engine);
        let exe_override = stated_exe.map(str::to_string).or_else(|| {
            std::env::var(crate::exe::env_var_name(harness))
                .ok()
                .filter(|v| !v.is_empty())
        });
        let resolved_exe = crate::exe::resolve(harness, stated_exe);
        // The destination's own version stamp, when the caller did not state it: L7 wants the
        // destination's `cli_version`, and Codex refuses a rollout without one.
        let dest_version = self.dest_version.clone().or_else(|| {
            let _span = crate::timing::span("probe destination version");
            crate::exe::version_of(&resolved_exe)
        });
        // OpenCode's interchange format requires the destination's own project id; the destination
        // is the only one that knows it, so it is asked.
        let project_id = match self.project_id.clone() {
            Some(id) => Some(id),
            None => match cwd.as_deref() {
                Some(cwd) => destination_project_id(harness, &resolved_exe, cwd, roots)?,
                None => None,
            },
        };
        Ok(WriteOpts {
            roots: StoreRoots::from_env(),
            cwd,
            dest_version,
            dest_protocol,
            dest_shell,
            offered: Some(offered),
            model_provider,
            model,
            project_id,
            dest_id: self.dest_id.clone(),
            dest_path: self.dest_path.as_ref().map(std::path::PathBuf::from),
            dest_agent: self.dest_agent.clone(),
            metadata,
            tool_map,
            without_tools: self.without_tools,
            interrupted: self.interrupted()?,
            reasoning,
            title: session.meta.title.clone(),
            now: None,
            exe: exe_override,
            native_budget: match self.compaction.as_deref() {
                Some("native") => Some(self.native_budget()?),
                _ => None,
            },
            subagents: Default::default(),
            fork_of: None,
        })
    }

    /// The compaction the flags ask for, refused before anything is read or run when it cannot
    /// work: a summary stands for the branch the source resumes, and a source outside its store can
    /// be summarized only by Pi, which forks a session from its file.
    fn compaction(&self, source: HarnessId) -> Result<Compaction> {
        let mode = self
            .compaction
            .as_deref()
            .or(self.intent.as_ref().map(|_| "summary"));
        let summary = mode == Some("summary");
        if !summary
            && (self.keep_turns.is_some()
                || self.summary_model.is_some()
                || self.summary_timeout.is_some())
        {
            anyhow::bail!(
                "--keep-turns, --summary-model and --summary-timeout go with --compaction summary or --intent"
            );
        }
        match mode {
            None | Some("none") => Ok(Compaction::None),
            Some("portable") => Ok(Compaction::Portable {
                summary: SummarySource::SourceRecord,
                keep_from: KeepFrom::SourceBoundary,
            }),
            Some("native") => self.native_budget().map(Compaction::Native),
            Some("summary") => {
                let keep_turns = match self.keep_turns.as_deref() {
                    Some(n) => n
                        .parse::<usize>()
                        .with_context(|| format!("--keep-turns {n}: not a number of turns"))?,
                    None => 0,
                };
                let timeout = match self.summary_timeout.as_deref() {
                    Some(s) => match s.parse::<u64>() {
                        Ok(seconds) if seconds > 0 => std::time::Duration::from_secs(seconds),
                        _ => anyhow::bail!("--summary-timeout {s}: not a number of seconds"),
                    },
                    None => SummarizeOpts::default().timeout,
                };
                if self.all_branches {
                    return Err(HopError::Unsupported(
                        "--compaction summary with --all-branches: the summary stands for the branch the \
                         source resumes"
                            .into(),
                    )
                    .into());
                }
                if self.from_file.is_some() && !crate::harnesses::get(source).summarizes_from_file()
                {
                    return Err(HopError::Unsupported(format!(
                        "--compaction summary with --from-file: {} summarizes a session from its own \
                         store, by id; only Pi forks one from a file",
                        source.as_str()
                    ))
                    .into());
                }
                let prompt =
                    crate::intent::resolve(self.intent.as_deref()).map_err(anyhow::Error::msg)?;
                let intent = prompt.name.clone();
                Ok(Compaction::Portable {
                    summary: SummarySource::SourceModel(SummarizeOpts {
                        model: self.summary_model.clone(),
                        timeout,
                        exe: self.exe_flag(source).map(str::to_owned),
                        prompt: Some(prompt.text),
                        intent: Some(intent),
                    }),
                    keep_from: KeepFrom::LastTurns(keep_turns),
                })
            }
            Some(other) => {
                anyhow::bail!("unknown --compaction {other} (none, portable, summary, native)")
            }
        }
    }

    /// The destination-model facts an OpenCode-native boundary needs. The caller supplies them;
    /// Mukade never reads another product's catalog and never guesses a window.
    fn native_budget(&self) -> Result<NativeBudget> {
        let context = match self.context_window.as_deref() {
            Some(value) => value
                .parse::<u64>()
                .with_context(|| format!("--context-window {value}: not a number of tokens"))?,
            None => anyhow::bail!("--context-window is required with --compaction native"),
        };
        anyhow::ensure!(context > 0, "--context-window must be greater than zero");
        let max_output_tokens =
            match self.max_output_tokens.as_deref() {
                Some(value) => Some(value.parse::<u64>().with_context(|| {
                    format!("--max-output-tokens {value}: not a number of tokens")
                })?),
                None => None,
            };
        let text_token_factor = match self.text_token_factor.as_deref() {
            Some(value) => {
                let factor = value
                    .parse::<f64>()
                    .with_context(|| format!("--text-token-factor {value}: not a number"))?;
                Some(
                    crate::native_compaction::TokenFactor::new(factor)
                        .map_err(|error| anyhow::anyhow!("--text-token-factor {error}"))?,
                )
            }
            None => None,
        };
        Ok(NativeBudget {
            context,
            max_output_tokens,
            text_token_factor,
        })
    }

    /// The executable override stated for one harness, if any.
    fn exe_flag(&self, harness: HarnessId) -> Option<&str> {
        self.exes[exe_slot_index(harness)].as_deref()
    }

    fn exe_slot(&mut self, harness: HarnessId) -> &mut Option<String> {
        &mut self.exes[exe_slot_index(harness)]
    }
}

/// Resolve a `--root` or `--dest-root` to the installation it names. A path that names nothing is
/// still a store when the harness is stated (a destination store can legitimately be empty);
/// without a harness, nothing recognized is refused, and so is a choice between several.
fn locate_root(
    root: &str,
    harness: Option<HarnessId>,
    flag: &str,
) -> Result<Option<crate::detect::Installation>> {
    use crate::detect::Located;
    match crate::detect::locate_installation(std::path::Path::new(root), harness) {
        Located::One(found) => Ok(Some(found)),
        Located::Nothing if harness.is_some() => Ok(None),
        Located::Nothing => {
            anyhow::bail!("no harness store recognized in {root}: state the harness explicitly")
        }
        Located::Several(found) => anyhow::bail!(
            "{root} holds more than one harness installation: state the harness, or pass one of \
             these stores as {flag}:\n{}",
            found
                .iter()
                .map(|found| format!("  {} {}", found.harness.as_str(), found.store.display()))
                .collect::<Vec<_>>()
                .join("\n")
        ),
        Located::Refused(reason) => anyhow::bail!("{reason}"),
    }
}

/// Where a hop writes: the destination's environment, or the installation `--dest-root` names,
/// with the engine kept beside its store.
fn hop_destination(
    flags: &Flags,
    dest: HarnessId,
    mut roots: StoreRoots,
) -> Result<(StoreRoots, Option<String>)> {
    let Some(dest_root) = flags.dest_root.as_deref() else {
        return Ok((roots, None));
    };
    let found = locate_root(dest_root, Some(dest), "--dest-root")?;
    let store = found.as_ref().map_or_else(
        || std::path::PathBuf::from(dest_root),
        |found| found.store.clone(),
    );
    roots.set_root(dest, &store);
    let engine = found
        .and_then(|found| found.exe)
        .or_else(|| crate::detect::engine_beside_store(dest, &store))
        .map(|exe| exe.to_string_lossy().into_owned());
    Ok((roots, engine))
}

/// One installation as `scan` prints it.
fn installation_json(found: &crate::detect::Installation) -> serde_json::Value {
    json!({
        "harness": found.harness.as_str(),
        "store": found.store.display().to_string(),
        "exe": found.exe.as_ref().map(|exe| exe.display().to_string()),
        "evidence": found.evidence,
    })
}

/// The project the destination already files sessions of this directory under, for a harness
/// that files them under one. The destination is asked from **inside that directory**: the CLI
/// scopes its session list to the project it is run in, so the question has to be asked where the
/// session will live.
fn destination_project_id(
    harness: HarnessId,
    exe: &str,
    cwd: &str,
    roots: &StoreRoots,
) -> Result<Option<String>> {
    crate::harnesses::destination(harness)?.project_id(
        exe,
        cwd,
        roots,
        crate::cache::dir().as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use crate::model::HarnessId;
    use crate::roots::StoreRoots;

    /// The project of `cwd` in the OpenCode adapter, with the cache folder stated.
    fn opencode_project_id_in(
        exe: &str,
        cwd: &str,
        roots: &StoreRoots,
        cache: Option<&std::path::Path>,
    ) -> Option<String> {
        crate::harnesses::destination(HarnessId::OpenCode)
            .unwrap()
            .project_id(exe, cwd, roots, cache)
            .unwrap()
    }

    /// Every option the parser fills has exactly one row in the table of options, every row names
    /// options the parser fills, and every command a row names is one of the parser's: an option
    /// cannot be added without saying which commands take it.
    #[test]
    fn every_option_has_one_row_in_the_table() {
        let set = || Some(String::new());
        // Every field: a new one makes this literal fail to compile until it is added here.
        let all = super::Flags {
            cwd: set(),
            dest_version: set(),
            dest_protocol: set(),
            dest_shell: set(),
            model_provider: set(),
            model: set(),
            project_id: set(),
            dest_id: set(),
            dest_path: set(),
            dest_agent: set(),
            metadata_file: set(),
            tool_map: set(),
            without_tools: true,
            interrupted: set(),
            expect_sha256: set(),
            reasoning: set(),
            compaction: set(),
            keep_turns: set(),
            context_window: set(),
            max_output_tokens: set(),
            text_token_factor: set(),
            intent: set(),
            summary_model: set(),
            summary_timeout: set(),
            resume_prompt: set(),
            from_file: set(),
            all_branches: true,
            archived: set(),
            children: true,
            manifest: set(),
            output: set(),
            clip: set(),
            stream: true,
            root: set(),
            dest_root: set(),
            depth: set(),
            json: true,
            run: true,
            exes: std::array::from_fn(|_| set()),
        };
        let given = all.given();
        assert_eq!(given.len(), 38 + HarnessId::ALL.len(), "{given:?}");
        for option in &given {
            let name = if super::exe_flag_harness(option).is_some() {
                super::EXE_OPTION
            } else {
                *option
            };
            let rows = super::OPTIONS
                .iter()
                .filter(|row| row.options.contains(&name))
                .count();
            assert_eq!(rows, 1, "{option}");
        }
        for row in super::OPTIONS {
            for option in row.options {
                assert!(
                    *option == super::EXE_OPTION || given.contains(option),
                    "{option} is in the table but not in the parser"
                );
            }
            for command in row.by {
                assert!(
                    super::COMMANDS.iter().any(|(name, _)| name == command),
                    "{command} of {:?}",
                    row.options
                );
            }
        }
        assert_eq!(super::and_list(&["a"]), "a");
        assert_eq!(super::and_list(&["a", "b", "c"]), "a, b and c");
    }

    /// The project id OpenCode files a directory under takes one process start per session it has
    /// to look at: it is asked once per binary, database and directory.
    #[test]
    fn the_opencode_project_of_a_directory_is_asked_once() {
        let dir = crate::scratch::Scratch::new("project");
        let work = dir.join("work");
        std::fs::create_dir_all(&work).unwrap();
        let (count, document) = (dir.join("count.txt"), dir.join("export.json"));
        std::fs::write(
            &document,
            serde_json::json!({"info": {"location": {"directory": work.to_string_lossy()},
                                        "projectID": "proj_work"}})
            .to_string(),
        )
        .unwrap();
        // `session list` prints one session; `session export` prints its document.
        let launcher = if cfg!(windows) {
            let path = dir.join("fakeopencode.cmd");
            std::fs::write(
                &path,
                format!(
                    "@echo off\r\necho x>>\"{}\"\r\nif \"%2\"==\"list\" (echo ses_one	title) else type \"{}\"\r\n",
                    count.display(),
                    document.display()
                ),
            )
            .unwrap();
            path
        } else {
            let path = dir.join("fakeopencode");
            std::fs::write(
                &path,
                format!(
                    "#!/bin/sh\necho x >> '{}'\nif [ \"$2\" = list ]; then printf 'ses_one\\ttitle\\n'; else cat '{}'; fi\n",
                    count.display(),
                    document.display()
                ),
            )
            .unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            path
        };
        let exe = launcher.to_string_lossy().into_owned();
        let cache = dir.join("cache");
        let roots = StoreRoots::default();
        let cwd = work.to_string_lossy().into_owned();
        let runs = || std::fs::read_to_string(&count).map_or(0, |t| t.lines().count());
        let first = opencode_project_id_in(&exe, &cwd, &roots, Some(&cache));
        assert_eq!(first.as_deref(), Some("proj_work"));
        let asked = runs();
        assert!(asked >= 2, "a list and an export: {asked}");
        assert_eq!(
            opencode_project_id_in(&exe, &cwd, &roots, Some(&cache)).as_deref(),
            Some("proj_work")
        );
        assert_eq!(runs(), asked, "the second answer came from the cache");
    }
}
