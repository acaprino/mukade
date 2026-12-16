# Ask a harness, and list its models

Status: asked for by the owner on 2026-12-08 ("from other command-line programs, use mukade to know which harnesses
I have, which models each one has, and send them prompts or commands and get an answer, with particular settings if
I want"). Built, tested against fake launchers and the live fixtures, and checked live against the six harnesses
the live lab installs ([record](../../verification/ask-and-models-live.md)).

## Problem Statement

Mukade knows every coding-agent harness on the machine: where its executable is, its version, its store. It
starts each one headless already, for a summary (`--compaction summary`) or a resume. But a program that wants
an answer from a harness has no way to get one through mukade: it must learn each harness's print mode, its
flags for a model, an effort, a session, its output format, how it reports a failure, and where it puts the
answer. Nor can it learn which models a harness can be asked to use.

## Solution

Two commands, for a person and for another program.

- `mukade models [<harness>] [--json] [--offline]` lists the models a harness can be asked to use: the value
  `mukade ask --model` takes, with the provider, display name, efforts, context window and whether the harness
  hides it, where the harness says.
- `mukade ask <harness> [<prompt> | -] [options] [-- <harness arguments>]` sends one prompt to the harness's own
  binary, headless, and prints its answer: the text, or one JSON object with the session it was kept in, the model
  the harness reports, the tokens and cost it counted, and how long it took.

`mukade harnesses --json` says, per harness, whether it can be asked (`ask`) and where its models come from
(`models`: `harness`, `catalog` or `null`). The three together answer "what do I have, what can it run, ask it".

The harness answers with its own credentials, configuration, tools and permissions, as its print mode would.
Mukade holds no API key and calls no provider.

## Decisions

1. **Each harness is asked through its own print mode.** Every decision that depends on the harness is a method
   of its adapter (`src/harnesses/mod.rs`): `can_ask`, `ask_command`, `parse_ask_reply`, `after_ask`, `models`,
   `parse_models`. `src/ask.rs` and `src/models.rs` check what the caller asked for, run the command, and shape
   the result; they name no harness.
2. **The prompt goes in on stdin** wherever the harness reads it there (all but Antigravity CLI). It is never cut,
   quoted, re-encoded or shown in a process list, and a Windows `.cmd` launcher (the npm installs of Pi and
   OpenCode) passes it through untouched. Antigravity CLI takes it as the argument of `-p`: a prompt that starts
   with `-` is refused, and through a `.cmd` launcher only a plain line is accepted (`summary::batch_safe`).
3. **An option the harness cannot honour is refused, never dropped** (exit 2, nothing started). The table below
   says which harness takes which option. A setting mukade has no option for goes after `--`, to the harness as
   it is.
4. **`--ephemeral` keeps nothing in the harness's store**, a continued session included, byte for byte. Each
   harness does it its own way (below). Hermes, DeepSeek Harness and Antigravity CLI keep every run and have no
   switch: `--ephemeral` is refused for them.
5. **What came back is read, not guessed.** The text is the harness's final answer (Codex: the file `-o` wrote).
   A run is a failure when the harness says so (Claude Code `is_error`, Codex `turn.failed`, OpenCode `error`,
   Pi `stopReason: error`, Hermes `error` or `exit_code`, DeepSeek Harness `final.reason.kind`, Antigravity
   `status`), when it exits non-zero, or when it gives no text. A count the harness does not report is absent
   from `usage`, never zero. `usage` is the run's alone: `input_tokens` excludes the input read from or written
   to the cache, for every harness; a harness that reports a continued session's total (Codex, Hermes) has what
   its store counted before the run taken off, and a total that cannot be read is no count rather than the wrong
   one (`ask::Counted`). Claude Code restores a resumed session's `total_cost_usd` and `modelUsage`: a continued
   session reports no cost, and its model only when the session used one.
6. **A model list comes from the harness when it has a command for it.** Codex (`codex debug models`), OpenCode
   (`opencode models --standalone`) and Pi (`pi --list-models`) list what their catalog and credentials make
   usable, which is what `ask` can use. Claude Code has no such command: the aliases it documents come from
   mukade's catalog, marked `source: catalog`. Hermes (an interactive picker), DeepSeek Harness (a profile) and
   Antigravity have no list: refused with the reason, exit 2.
7. **Exit codes are mukade's own**: 0 answered, 1 a command-line mistake, 2 refused before anything started, 4
   failed, 5 failed and left a session in the harness's store (the error names the command that removes it).
8. **Stopping mukade stops the run.** The harness runs under a deadline (`--timeout`) and, on Unix, under
   mukade's signals: `SIGINT`, `SIGTERM` or `SIGHUP` stops it and every process it started, `after_ask` cleans up
   as after any run, and the failure is `kind: interrupted`. On Linux the harness also gets `SIGTERM` when
   mukade dies outright (`PR_SET_PDEATHSIG`). On Windows there is no job object yet: Ctrl+C reaches the harness's
   console as it reaches mukade, and a caller that ends mukade otherwise stops the process tree **[U]**.
9. **What the caller names is checked where the harness would not refuse it.** Relative paths (`--cwd`, `--root`,
   an executable) are the caller's, made absolute before the harness runs elsewhere. OpenCode makes a session for
   an id its store lacks, so `--session` with such an id is refused; Pi is given the session's file, as by id from
   another folder it asks on stdin whether to fork it; Antigravity CLI cannot be pointed at another store, so
   `--root` naming one is refused.
10. **The run's files live in `mukade-data/tmp/ask-<pid>-<nanos>-<n>/`** (Codex's last message, DeepSeek Harness's
   model patch, Pi's ephemeral fork) and are removed when the run ends, whatever came of it. A folder a killed run
   left is removed by a later run once it is an hour old and its process is gone.

## Per harness

| harness | command | `--model` | `--provider` | `--effort` | `--session` | `--ephemeral` | `--no-tools` | `models` |
|---|---|---|---|---|---|---|---|---|
| Claude Code | `claude -p --output-format json` | `--model` | refused: the environment chooses it | `--effort` | `--resume` | `--no-session-persistence` | `--tools "" --strict-mcp-config`, mukade's `--settings` | catalog: the documented aliases |
| Codex CLI | `codex exec --json -o <file> --skip-git-repo-check … -` | `-m` | `-c model_provider=…` | `-c model_reasoning_effort=…` | `exec resume … <id>` | `--ephemeral`; a continued session `exec fork … --ephemeral` | partial: every tool feature and MCP server disabled, `sandbox_mode="read-only"`; the model catalog's `apply_patch` (and code mode's `exec`) remain | `codex debug models [--bundled]` |
| OpenCode | `opencode run --standalone --format json` | `-m provider/model` | joined to the model | the model's `#variant` | `--session` (an id the store lacks refused) | the run's session, or its `--fork`, deleted after | `--agent mukade-no-tools`, every tool denied in `OPENCODE_CONFIG_CONTENT` | `opencode models --standalone` |
| Pi | `pi -p --mode json` | `--model` | `--provider` (with `--model`) | `--thinking` | `--session <file>` | `--no-session`; a continued session `--fork <file> --session-dir <run>` | `--no-tools --no-mcp --no-extensions --agent-dir <dir>` | `pi --list-models [--offline]` |
| Hermes Agent | `hermes chat -Q --oneshot --query-file - --format stream-json` | `-m` | `--provider` | `--reasoning` | `--resume` | refused | `--toolsets=` | refused: interactive only |
| DeepSeek Harness | `dsh --profile headless … --json -` | a patch `agent-default-model` | the same patch (both needed) | refused | `--session-id` | refused | a last patch disabling every tool and MCP plugin of the profile | refused: a profile names them |
| Antigravity CLI | `agy --output-format json -p <prompt>` | refused **[U]** | refused | refused | `--conversation` | refused | refused | refused |
| Antigravity IDE, VS Code Copilot | none: no headless run | | | | | | | refused |

- Codex's `toml_text` writes a value as a TOML literal string where it can, so no escape can break the
  `-c key=value` it is put in.
- DeepSeek Harness reads its launcher's options (`--patch`) only before the app's first one: the caller's own
  patches (after `--`) go first, mukade's model patch after them, so the model asked for wins. The values are JSON
  strings, which YAML reads as double-quoted scalars.
- OpenCode has no ephemeral switch. An ephemeral run deletes the session the run made (the first `sessionID` of its
  events, the fork when one was continued), never the session asked for, with `opencode session delete <id>
  --standalone`. When that fails, the answer is still printed and the command is named (stderr; `leftover` in
  JSON; exit 5 when the run failed too). A session the store held before the run is never deleted, even if the
  run's events name it. A run whose events name no session (an error printed before one, `sessionID: ""`) deletes
  nothing: the session made in the run's folder since it started (or the fork of the one continued) is named as
  the leftover, or `session list` when there are several, as another run may have made one.
- OpenCode's ephemeral run refuses an argument after `--` that picks a session (`-c`, `-s`, `--session`,
  `--continue`): the run would continue it and mukade would delete it. `--no-tools` runs an agent of mukade's
  (`mukade-no-tools`) whose permissions deny every tool, MCP tools included, merged into the caller's own
  `OPENCODE_CONFIG_CONTENT` (refused when that is not a JSON object), so it takes no `--agent` after `--`.
  The permission does not reach a plugin, which can rewrite each request and add tools to it, nor a request body
  of the configuration (a provider's `options.body` or `extraBody`, a model's or a variant's options other than
  OpenCode's own settings), sent as it is: each gave the model a tool live. `--no-tools` reads every source of the
  configuration first (`opencode debug config --standalone`, in the run's folder, with its store) and refuses the
  run when a plugin would load or a provider the run may use (that of the run's model, of a configuration's
  `model` or of an agent's model, the title's `small_model` among them; every one when no model is named), one
  of its models or a variant gives the request a body. It refuses too a setting of those outside a reviewed
  list (OpenCode gives a package its settings whole, and OpenRouter's or Alibaba's package sends a web search
  switch in the request), a configuration file
  that defines `mukade-no-tools`, and `OPENCODE_MODELS_PATH` or `OPENCODE_MODELS_URL`, a catalog it cannot
  read. It reads the configuration with the run's own inline configuration, from which the caller's
  `agents.mukade-no-tools` is taken away, and checks that the run's agent denies every tool. A source it cannot
  read fails the run.
- Claude Code's `--tools ""` alone still offered an MCP server's tools (seen live), so `--no-tools` adds
  `--strict-mcp-config`, which loads no MCP server. `CLAUDE_CODE_EXTRA_BODY` (merged into each request) and
  the advisor add tools `--tools ""` leaves, and a settings file's `env` sets them over the environment:
  `--no-tools` passes mukade's own `--settings` (a file in the run's folder, so no launcher mangles it)
  whose `env` sets `CLAUDE_CODE_EXTRA_BODY` to `{}` and `CLAUDE_CODE_DISABLE_ADVISOR_TOOL` to `1`, and sets
  both in the run's environment. Flag settings outrank the user's and a project's; managed settings
  outrank them, and are the administrator's: mukade reads those it can see (the managed settings files and
  drop-ins, the registry's policy on Windows and WSL, the cached `remote-settings.json`) and refuses a run
  they could give a tool (`CLAUDE_CODE_EXTRA_BODY` more than `{}`, the advisor not off, a policy helper), one
  it cannot read, and a macOS configuration profile. Server-managed settings first sent when the run starts
  stay out of its sight. `--json-schema` adds a StructuredOutput tool and is not taken.
- Pi's `--no-tools` adds `--no-extensions`: a user's extension can add tools to each request
  (`before_provider_request`). A model's `samplingParams` in models.json are merged into each request:
  with `--no-tools` they may hold only sampling parameters, and a models.json mukade cannot read (or that is
  not a plain file, or is over 16 MiB) is refused. Pi rebuilds a continued session's requests from its file,
  and declares the tools a session was made with (`toolsAdded`) again to a model that takes tool changes in
  the conversation: with `--no-tools`, such a session is refused.
  `--agent-dir` gives Pi the folder whose models.json mukade checked: a Pi renamed by its package.json
  (`piConfig`, or `PI_PACKAGE_DIR`) reads `~/.<configDir>/agent` and `<NAME>_CODING_AGENT_DIR` otherwise.
- Hermes's `--toolsets=` takes away the tools Hermes builds, not what reaches the request past them: a user
  plugin's `llm_request` middleware, a model-provider plugin that serves the model over ACP (with file reading
  and writing in the run's folder), a custom provider's or an auxiliary task's `extra_body`, and Codex's
  app-server as the runtime of the turn, which offers Codex's own tools. Every turn runs in a gateway the runs of
  a home share, which keeps the plugins it loaded at its start. So `--no-tools` reads `hermes plugins list
  --json`, `hermes config get` (`custom_providers`, `providers`, `auxiliary`, `model`, `fallback_providers`,
  `fallback_model`) and `hermes config path` first, and refuses a plugin that is not Hermes's own (installed,
  enabled or not), an `extra_body`, any of those settings whose value is `codex_app_server`
  (`model.openai_runtime`, an `api_mode`, a `transport`; whatever the provider, which the caller or a fallback
  can switch), `HERMES_TUI_GATEWAY_URL`, a folder in the home's `plugins` or `plugins/model-providers` folder
  (Hermes loads a model provider without a manifest, and `plugins list` does not show it), a `gateway.lock` that
  is a link (an overlay home, served by the gateway of the home the link leads to), and a gateway that already
  serves the home (its `gateway.lock` is held). File times cannot say what a running gateway loaded, so
  any running gateway is refused. A `--no-tools` run starts its own gateway, and mukade stops it after the run
  with `hermes gateway stop`, only when a client started it (`--idle-exit`). Hermes 0.23.5 serves no model over
  ACP but from a plugin, so no list of providers is kept.
  `--safe-mode` loads no plugin but reads no `config.yaml` either (no provider, no model): it is not used.
- `--no-tools` is checked from each adapter's `no_tools()` (`src/ask.rs` `no_tools_guard`, called by
  `checked` and by every adapter's `ask_command`): the switches it uses, and the harness arguments it takes
  after `--` (an allow-list: every other argument is refused, exit 2, a positional one too), or why the
  harness is refused; Codex is `Partial`, with the tools that remain, by the owner's choice. A deny-list of
  arguments was tried first and a review found it open on every harness (an argparse cluster `-Qtweb`, a
  Codex `-c default_permissions=…`, a positional `resume --last`, Claude Code's `--input-format
  stream-json`). Codex sends approvals to no one (`approval_policy="never"`, `approvals_reviewer="user"`:
  with the user's automatic reviewer, `apply_patch` wrote outside the read-only sandbox), disables every
  feature `codex features list` shows on that is not known to be tool-free, and each MCP server
  `codex mcp list --json` names (`-c mcp_servers.<name>.enabled=false`; `-c mcp_servers={}` leaves them
  on), and continues only a thread started without sub-agent tools. `mukade harnesses --json` prints the
  same answer (`no_tools`, with `args`). DeepSeek Harness reads its headless profile first
  (`dsh --dump-config`, with the caller's patches) and disables, in a patch given last, every plugin but
  those known to offer no tool (a name-based deny-list left `dsh-plan-mode`, `dsh-subagent` and the PTC
  executor's `run_code` on); a row with no id, with an id that is not a plain string, or with a `group` key
  is refused, so is a patch path, home or run folder (as given and by its real path) with a control
  character, and the profile is read again with the
  patch to check that dsh mounts no other plugin, and that every `!!js` expression on a row it mounts
  is one the profile as dsh ships it (`--dump-default-config`) holds at the same place (an expression
  on a kept row ran `ctx.loader.create` at boot and mounted `bash`). What these read before the run goes through
  `ask::preflight`: the run's folder and stores, stopped with the run, within what is left of its one
  deadline (two reads that each took their own `--timeout` made a run last twice it). An allowed option
  says whether a long name takes its value after `=` (`AllowedArg::equals`): Pi's parser matches whole
  arguments and hands `--model=x` to its extensions, so for Pi that form is refused
  ([record](../../verification/no-tools-live.md)).
- Pi looks a session up by id in the current folder's sessions first, and from another folder asks on stdin
  whether to fork it, reading the prompt as the answer: the id is resolved to its file in the store and given as
  an absolute path, for a kept run (`--session <file>`) and an ephemeral one (`--fork <file>`) alike.
- Antigravity CLI answers in a new conversation when it does not find the one asked for: that answer is an error.
  The form that starts a new conversation (`agy --output-format json -p <prompt>`, no `--conversation`) is taken
  from the resume command of the receipt, not seen live **[U]**.

## Contracts

`mukade ask --json` prints one object, `schema` and `ok` first:

```json
{"schema":"mukade.ask/1","ok":true,"harness":"pi","harness_version":"1.7.0","text":"…","session_id":"01a2…",
 "ephemeral":false,"model":"mock-model","provider":"mock","reported_model":"mock-model","reported_provider":"mock",
 "usage":{"input_tokens":10,"output_tokens":5,"cache_read_tokens":0,"cost_usd":0.0},"duration_ms":1840,
 "leftover":null}
```

- `model`, `provider`: what was asked for; `reported_model`, `reported_provider`: what the harness says answered
  (`null` when it does not say). `session_id` is `null` for an ephemeral run. `usage` holds only the counts the
  harness reported for this run (`input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`,
  `reasoning_tokens`, `cost_usd`), and is `null` when it reported none.
- A failure is `{"schema":"mukade.ask/1","ok":false,"harness":…,"error":{"kind","message","leftover"}}`, the same
  message on stderr. `kind` is `unsupported` or `invalid` (exit 2), `spawn`, `timeout`, `interrupted`, `failed`
  or `answer` (exit 4, or 5 with a `leftover`).

`mukade models --json` prints `{"schema":"mukade.models/1","harnesses":[…]}`, one entry per harness asked: `ok`,
`harness`, `harness_version`, `source` (`harness` or `catalog`), `command` (the listing's command line, `null` for
the catalog), `models` and `note`, or `ok: false` with an `error` as above. Each model has `spec` (the value
`--model` takes), `id`, `provider`, `name`, `description`, `efforts` (always present, `[]` when none), `default_effort`, `context_window`,
`max_output_tokens`, `reasoning`, `images`, `alias` and `hidden`.

A change that breaks a reader changes the schema's number; a new key does not.

## Library

`mukade::ask::ask(harness, prompt, &roots, &AskOpts)` and `mukade::models::list_models(harness, &roots,
&ModelsOpts)` are what the commands call; `ask_command` and `parse_answer`, `parse_models` build a command and
read an output without running anything.

## Testing

- `tests/ask.rs`: every adapter's command, for every option and refusal; every reader on the live fixtures
  (`fixtures/<harness>/ask/reply.*`, `error.*`) and on the shapes the fixtures lack (subagent events, several
  steps, several calls); the checks made before anything starts; runs against fake launchers that record their
  arguments, folder, environment and stdin (the prompt byte for byte, a prompt larger than a pipe's buffer, the
  deadline and the stopped process tree, OpenCode's deletions and leftovers, a session the store held before the
  run never deleted, a run that names no session, the swept run folders); the per-run usage of a continued Codex
  or Hermes session against a store holding its earlier counts; the session checks of OpenCode and Pi.
- `tests/ask_cli.rs`: the command line (usage errors, where the prompt comes from, `--`, `--cwd`, `--root`), the
  JSON objects, the exit codes 0, 1, 2, 4 and 5, `models` for each harness and for every installed one, and the
  fields of `harnesses --json`; a `SIGTERM` to mukade (the harness and its child stopped, the ephemeral session
  deleted, `kind: interrupted`), mukade killed outright (Linux: the harness dies with it), relative `--root` and
  executable with `--cwd` elsewhere, a prompt file that is not UTF-8, Antigravity's store named elsewhere.
- `tests/models.rs`: the listing readers on the live fixtures, and which harness lists how.
- Live: [the record](../../verification/ask-and-models-live.md).

## Out of scope

- An MCP tool that asks a harness (the chat server offers `chat_*` tools only).
- A conversation of several turns in one process: each `ask` is one turn; `--session` continues.
- Streaming the answer as it is written.
- Models of Hermes and DeepSeek Harness: they have no command that prints them.
