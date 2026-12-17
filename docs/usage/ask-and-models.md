# Asking a harness (or a remote API endpoint)

Use this page to send one prompt headless and read its answer (`mukade ask`), and to list the
models available (`mukade models`) for local coding-agent harnesses and remote APIs.
For a direct API call, start with [remote models and providers](remote-models.md) to choose
a protocol, model ID and base URL. To compare providers offline and import a saved profile,
use the [local models.dev registry](model-registry.md).

## Examples

```powershell
# The models Pi can answer with, one per line, the values --model takes:
# mock/mock-model, openrouter/anthropic/claude-haiku-5.5, ...
mukade models pi

# Codex's bundled catalog, without the network
mukade models codex --offline

# Every installed harness's models, one <harness><TAB><model> line each
mukade models

# Ask Claude Code one question: only the answer is printed
mukade ask claude_code "Which files define the CLI?"

# Choose the model and the effort, and read one JSON object
mukade ask codex --model gpt-6.2-sol --effort high --json "Review the last commit"

# A long prompt, piped in: - reads stdin (--prompt-file .\prompt.md does the same)
Get-Content .\prompt.md -Raw | mukade ask pi --provider openrouter --model YOUR_MODEL -

# Continue the session a previous ask named, and keep nothing in the store
mukade ask opencode --session ses_1a2b --ephemeral "And the tests?"

# A setting mukade has no option for goes after --: here Codex's sandbox is read-only
mukade ask codex "Which test is the slowest?" -- -c 'sandbox_mode="read-only"'

# Ask an ad-hoc OpenAI-compatible server directly (protocol defaults to openai-chat)
mukade ask remote --base-url http://localhost:11434/v1 --model qwen3-32b "Summarize this diff"

# Request JSON Schema output (inline JSON or path to a .json schema file)
mukade ask remote --endpoint openai --schema .\answer-schema.json --schema-name answer "Extract the fields"

# Expose one or more MCP servers (Streamable HTTP URL or stdio/HTTP JSON config) in a tool-calling loop
mukade ask remote --endpoint openai --mcp http://127.0.0.1:8765/mcp --max-tool-rounds 10 "Check status and report"

# Or save an endpoint profile once and reuse it for ask, models, and chat remote
mukade endpoints add openai --protocol openai-chat --base-url https://api.openai.com/v1 --model gpt-5-mini --key-env OPENAI_API_KEY --context-window 400000 --max-output 16000
mukade models remote --endpoint openai
mukade ask remote --endpoint openai --json "Review the last commit"
```

On macOS or Linux the piped prompt reads:

```sh
mukade ask pi --provider openrouter --model YOUR_MODEL - < prompt.md
```

Model names, providers and session IDs are illustrative: `mukade models` lists the ones your
installation can use.

## Which harnesses can be asked

`mukade harnesses --json` says it for each harness, in three keys
([`mukade harnesses --json`](finding-sessions.md#mukade-harnesses---json)): `ask`, whether
`mukade ask` can send it a prompt (a harness with a headless run), `models`, where
`mukade models` gets its models (`harness`: its own command; `catalog`: mukade's; `null`: no list),
and `no_tools`, whether `mukade ask --no-tools` runs it, with no tool left (`partial: false`) or
some ([below](#no-tools-a-run-that-can-only-answer)).

| harness | `ask` | `models` | `no_tools` |
|---|---|---|---|
| Claude Code (`claude_code`) | `true` | `catalog` | supported |
| Codex CLI (`codex`) | `true` | `harness` | partial |
| OpenCode (`opencode`) | `true` | `harness` | supported |
| Pi (`pi`) | `true` | `harness` | supported |
| Hermes Agent (`hermes`) | `true` | `null` | supported |
| DeepSeek Harness (`deepseek_harness`) | `true` | `null` | supported |
| Antigravity CLI (`antigravity`) | `true` | `null` | refused |
| Antigravity IDE (`antigravity_ide`) | `false` | `null` | refused |
| VS Code Copilot (`vscode_copilot`) | `false` | `null` | refused |

## `mukade models`

Lists the models a harness can be asked to use, one per line: the value
[`mukade ask --model`](#mukade-ask) takes. Without a harness, it lists every installed harness, one
`<harness><TAB><model>` line per model.

- Codex, OpenCode and Pi are asked through their own command, so the list is what their catalog
  and their credentials make usable.
- Claude Code has no such command: the aliases it documents come from mukade's catalog.
- With one harness named, a note on stderr says where the list came from (with `--json`, it is the
  `note` key).

### Where each list comes from

| harness | asked with | the list | `--offline` |
|---|---|---|---|
| `remote` | the selected endpoint's [model list](remote-models.md#which-models-are-available) | IDs and any limits the endpoint reports, where available | refused, use `mukade endpoints protocols` to inspect installed adapters offline |
| Claude Code | nothing: mukade's catalog | `default`, `best`, `fable`, `opus`, `sonnet`, `haiku`, `opus[1m]`, `sonnet[1m]`, `opusplan`, each with the efforts of Claude Code's `--effort` (`low`, `medium`, `high`, `xhigh`, `max`); a full model name (`claude-sonnet-5-5`) is taken too | |
| Codex CLI | `codex debug models` | its catalog's models, for its OpenAI provider (a `model_provider` of your own in `config.toml` serves the models it names); a model Codex's picker hides is left out of the text and marked `hidden` in JSON | `--bundled`: the catalog it ships with |
| OpenCode | `opencode models --standalone` | `provider/model` for every provider it has credentials or a configuration for | `OPENCODE_DISABLE_MODELS_FETCH=1` |
| Pi | `pi --list-models` | `provider/model` for every provider it has credentials or a `models.json` entry for | `--offline` |
| Hermes Agent | refused, exit 2 | Hermes chooses in an interactive picker (`hermes model`): name one with `--model` and `--provider` | |
| DeepSeek Harness | refused, exit 2 | DeepSeek Harness chooses in its profile (`dsh --profile headless --dump-config` shows it): name one with `--model` and `--provider` | |
| Antigravity CLI, Antigravity IDE, VS Code Copilot | refused, exit 2 | no command lists their models | |

### Options of `models`

| option | what |
|---|---|
| `--json` | one JSON object ([below](#the-json)) |
| `--offline` | no network: the harness answers from the catalog it has (the column `--offline` above) |
| `--timeout <seconds>` | stop a listing after this long: it bounds a listing that refreshes its catalog first (default 120; `0`: no deadline) |
| `--root <store>` | the harness's store and configuration: its variable is set for the listing |
| `--<harness>-exe <path>` | the harness's executable |

- `--root <store>` and `--<harness>-exe` go with one harness: name it (without one, exit 1).
- Without a harness, the installed harnesses are listed at the same time. One without a list, or
  whose listing failed, is named on stderr (in JSON, an entry with `ok: false`), and the command
  still exits 0.
- With one harness, a harness without a list is exit 2 and a listing that fails is exit 4
  ([exit codes](troubleshooting.md#exit-codes)).

### The JSON

```powershell
mukade models codex --json       # name, efforts, context window of each
```

`--json` prints `{"schema": "mukade.models/1", "harnesses": [...]}`, one entry per harness:

- `harness`, `ok: true`, `harness_version`, `source` (`harness` or `catalog`), `command` (what
  printed the list; `null` for the catalog), `note` and `models`;
- or `harness`, `ok: false` and an `error` (`kind`, `message`).

Each model has `spec` (the value for `--model`), `id`, `provider`, `name`, `description`,
`efforts` (always there: `[]` when the harness names none), `default_effort`, `context_window`,
`max_output_tokens`, `reasoning`, `images`, `alias` and `hidden`. A key the harness does not say is
`null`.

```json
{"schema":"mukade.models/1","harnesses":[{"harness":"pi","harness_version":"1.7.0","source":"harness",
 "command":["C:\\Users\\you\\AppData\\Roaming\\npm\\pi.cmd","--list-models"],
 "models":[{"spec":"mock/mock-model","id":"mock-model","provider":"mock","name":null,"description":null,
 "efforts":[],"default_effort":null,"context_window":128000,"max_output_tokens":16400,"reasoning":false,
 "images":true,"alias":false,"hidden":false}],
 "note":"the models of the providers Pi has credentials or a models.json entry for","ok":true}]}
```

## `mukade ask`

Sends one prompt to a harness's own program, headless, and prints its answer.

- The harness answers with its own credentials, configuration, tools and permissions, as its print
  mode would. mukade holds no key and calls no model.
- One `ask` is one turn. `--session` continues a session, the one a previous `ask` named included.

### The prompt

- It is the argument, else `--prompt-file <path>`, else what is piped in. `-` reads stdin too, as
  the argument or as `--prompt-file -`. A prompt given both as the argument and with
  `--prompt-file` is a command-line mistake (exit 1).
- It must be UTF-8 text. A file or a pipe that is not (a UTF-16 file saved by an editor) is refused
  with exit 2 and `kind: invalid`; a file that cannot be read is exit 1. An empty prompt, or one
  that holds a NUL character, is refused (exit 2).
- It reaches the harness on stdin, whatever its length, lines or characters, and is never shown in
  an error or a process list.
- Antigravity CLI alone takes it as an argument. There it may not start with `-`, and a `.cmd`
  launcher takes only one plain line (ASCII letters, digits, spaces and `.,;:()`): name agy's
  native executable for anything else.
- A prompt that starts with `-` goes through stdin or a file: on the command line mukade would read
  it as an option (an unknown option is exit 1).

### Options of `ask`

| option | what |
|---|---|
| `--model <id>` | the model, as the harness names it ([`mukade models`](#mukade-models)) |
| `--provider <id>` | the provider, for a harness that takes it apart from the model (Codex, OpenCode, Pi, Hermes, DeepSeek Harness) |
| `--effort <level>` | the reasoning effort or thinking level, in the harness's own words (`low`, `high`, `xhigh`): one word of letters, digits, `-` and `_` |
| `--session <id>` | continue this session instead of starting one, from any folder (Pi: its id or its file) |
| `--ephemeral` | keep nothing in the harness's store, a continued session included (Claude Code, Codex, OpenCode, Pi) |
| `--no-tools` | offer the model no tools, MCP servers' included: it can only answer. Refused (exit 2) for a harness that would still offer one; Codex runs with the few its model catalog gives, marked partial ([below](#no-tools-a-run-that-can-only-answer)) |
| `--prompt-file <path>` | read the prompt from a file (`-`: stdin) |
| `--cwd <dir>` | the folder the harness runs in (default: this one; a relative path is resolved against where the command runs) |
| `--timeout <seconds>` | stop the run, and every process it started, after this long (default 600; `0` none) |
| `--json` | print one JSON object ([below](#the-json-answer)), a failure too |
| `--root <store>`, `--<harness>-exe <path>` | the harness's store (its variable is set for the run) and executable; relative, both are resolved against where the command runs, not `--cwd`. A `--root` that names a portable installation also picks the executable kept beside its store, unless `--<harness>-exe` names another |
| `-- <args>...` | handed to the harness as they are, after mukade's own arguments and before the prompt: any setting mukade has no option for (DeepSeek Harness: a `--patch <file>` is moved first, where its launcher reads it, and before mukade's model patch, so the model asked for wins) |

A model, a provider, an effort or a session that is empty, holds a control character, or starts
with `-` (the harness would read it as an option) is refused (exit 2).

### What each harness takes

An option the harness cannot honour is refused before it starts (exit 2), never dropped. How mukade
passes the model, the provider and the effort:

| harness | `--model` | `--provider` | `--effort` |
|---|---|---|---|
| Claude Code | `--model` | refused: its environment chooses (`CLAUDE_CODE_USE_BEDROCK`, `CLAUDE_CODE_USE_VERTEX`, `CLAUDE_CODE_USE_FOUNDRY`, `ANTHROPIC_BASE_URL`): set it there | `--effort` |
| Codex CLI | `-m` | `-c model_provider=…` | `-c model_reasoning_effort=…` |
| OpenCode | `-m provider/model` | with `--model`, as `provider/model` (alone: refused) | with `--model`, as its `#variant` (alone, or with a model that names its variant already: refused) |
| Pi | `--model` | `--provider`, with `--model` (alone: refused) | `--thinking` |
| Hermes Agent | `-m` | `--provider` | `--reasoning` |
| DeepSeek Harness | with `--provider`: both go in a patch of the run's own (one without the other: refused) | with `--model` | refused: set it in a profile patch |
| Antigravity CLI | refused: mukade knows no switch for a model, a provider or an effort **[U]**; pass agy's own after `--` | refused | refused |

How it continues a session, keeps nothing, and takes the tools away:

| harness | `--session` | `--ephemeral` | `--no-tools` |
|---|---|---|---|
| Claude Code | `--resume <id>` | `--no-session-persistence`: a continued transcript stays as it was | `--tools "" --strict-mcp-config`: no built-in tool, no MCP server; mukade's `--settings` empty `CLAUDE_CODE_EXTRA_BODY`, turn the advisor off and deny `Read`, `Bash`, `Glob` and `Grep` |
| Codex CLI | `exec resume <id>` | `--ephemeral`; a continued session is forked (`exec fork --ephemeral`) | partial: every tool feature and MCP server disabled, the sandbox read-only; the tools its model catalog gives remain |
| OpenCode | `--session <id>` | the session the run made, or its fork (`--fork`), is deleted after; `-c`, `-s`, `--session` or `--continue` after `--` is refused | every tool denied, MCP tools included, in an agent of mukade's (`OPENCODE_CONFIG_CONTENT`, merged into the caller's own), and every MCP server of the configuration turned off; `--agent` after `--` is refused |
| Pi | `--session <file>`: the session's own file | `--no-session`; a continued session is forked into the run's folder | `--no-tools --no-mcp --no-extensions --agent-dir <the folder checked>` |
| Hermes Agent | `--resume <id>` | refused: every run is kept | `--toolsets=` (no toolset, MCP servers' included) |
| DeepSeek Harness | `--session-id <id>` | refused: every run is kept | a patch of the run's own, applied last, that disables every tool and MCP plugin of the headless profile |
| Antigravity CLI | `--conversation <id>` | refused: every run records a conversation | refused: no switch removes its tools |

- Antigravity IDE and VS Code Copilot have no headless run: they cannot be asked (exit 2).
- Antigravity CLI keeps its conversations in its own store and no variable moves it: `--root` or
  `MUKADE_AGY_HOME` naming another store is refused (exit 2) rather than ignored.

### No tools: a run that can only answer

`--no-tools` is for a prompt you do not trust, such as one holding pieces of another project: the
harness must not read a file or run a command. mukade translates the flag into the harness's own
switches, or refuses the call before the harness starts (exit 2, `kind: unsupported`) with the
harness and the reason. The one exception is Codex, run with every tool its switches remove gone
and marked partial: a few tools its model catalog gives cannot be removed.

With `--no-tools`, a harness argument after `--` goes through only when it is one of the options
the table names, with the value it takes: any other is refused before the harness starts (exit 2,
`kind: invalid`), a positional argument too (it could name a subcommand or a session). A harness
reads its options its own way (a prefix of a name, a cluster of short options, a setting in every
form `-c` takes it), so mukade lets through what it knows gives no tool, never the other way round.
A value given as the next argument may not start with `-`: write it after `=` (`--opt=-x`). Pi does
not read a value after `=` (it hands `--model=x` to its extensions), so for Pi `--opt=x` is refused:
give the value as the next argument.

| harness | `--no-tools` is | taken after `--` |
|---|---|---|
| Claude Code | `--strict-mcp-config --tools ""`, and mukade's own `--settings` whose `env` sets `CLAUDE_CODE_EXTRA_BODY` to `{}` and `CLAUDE_CODE_DISABLE_ADVISOR_TOOL` to `1` (the run's environment too) and whose `permissions` deny `Read`, `Bash`, `Glob` and `Grep`, so that an `@path` in the prompt stays text (Claude Code reads it before the request even with no tool, and lists a folder with `ls`): settings outrank the environment, and mukade's outrank the user's and a project's; refused when managed settings mukade can read (the files, the registry's policy, the cached server-managed settings) give a tool back, start a policy helper or cannot be read, and on macOS when a configuration profile sets Claude Code's policy | `--append-system-prompt`, `--system-prompt`, `--fallback-model`, `--max-budget-usd`, `--effort`, `-n`/`--name`, `--exclude-dynamic-system-prompt-sections`, `--disable-slash-commands`, `--no-session-persistence` |
| OpenCode (2 or later) | `--agent mukade-no-tools`, an agent whose permission denies every tool, and every MCP server of its configuration turned off (OpenCode would start them, their tools denied); refused when a plugin would load, when the configuration gives a provider, a model or a variant a request body or a setting mukade does not know, when a configuration file defines `mukade-no-tools`, or when a models catalog of the caller's is named (see below) | `--title`, `-f`/`--file`, `--log-level`, `--thinking`, `--print-logs`, `--archived` |
| Pi | `--no-tools --no-mcp --no-extensions` (an extension of the user's can add tools to each request); refused when a model's `samplingParams` in models.json hold anything but sampling parameters (they are merged into each request), or when mukade cannot read that file (or it is not a plain file, or is over 16 MiB); refused when the session continued was made with tools (a `toolsAdded` in its file), which Pi declares to the model again; `--agent-dir` names the folder of the models.json checked, which a Pi renamed by its package.json would not read (Pi 1.7.0 or later) | `--model`, `--provider`, `--api-key`, `--system-prompt`, `--append-system-prompt`, `--thinking`, `-n`/`--name`, `-xt`/`--exclude-tools`, and what leaves things out: `-ne`, `-ns`, `-np`, `-nc`, `-na` (their long names too), `--no-themes`, `--offline`, `--verbose` |
| Hermes Agent | `--toolsets=`, after the caller's arguments; refused when the prompt holds a context reference Hermes expands before the turn whatever the toolsets (`@file:`, `@folder:`, `@git:`, `@url:`, `@diff`, `@staged`: they read files, run git or fetch a page), when a plugin that is not Hermes's own is installed, when a custom provider or an auxiliary task has an `extra_body`, when the turn would run in Codex's app-server, or when the gateway may hold other plugins than those mukade read (see below) | `-m`/`--model`, `--provider`, `--base-url`, `--api-key`, `--reasoning`, `--max-turns`, `--source`, `--ignore-rules`, `--pass-session-id` |
| DeepSeek Harness | a patch, applied last, that disables every plugin the headless profile mounts (the caller's patches included; mukade reads the profile with `dsh --dump-config` first, and again with the patch) but those known to offer the model no tool: the model and its providers, the session and its store, the sandbox, the agent loop, the tool registry and its native executor | `--patch` |
| Codex CLI | **partial**: `-c sandbox_mode="read-only"`, `-c approval_policy="never"` and `-c approvals_reviewer="user"` (no one, no model either, approves what the sandbox refuses), `--disable` for every tool feature (`shell_tool`, `unified_exec`, `multi_agent`, `goals`, `view_image`, `sleep_tool`, `apps`, `plugins`, `image_generation`) and for every other feature `codex features list` shows on that is not known to be tool-free (a user's `code_mode`, `browser_use`, a feature added later), `web_search` and `request_user_input` off, and each MCP server `codex mcp list` names disabled by name. What its model catalog gives remains: `apply_patch` (which the read-only sandbox does not apply) for a model such as `gpt-5.5`, and for a model in code mode (GPT-6, GPT-5.6) a JavaScript `exec` with nested tools, `wait` and the sub-agent tools; `gpt-5.1-codex` is offered none | `-c`/`--config` with one of the model's own settings (`model`, `model_provider`, `model_reasoning_effort`, `model_reasoning_summary`, `model_verbosity`, `model_context_window`, `model_auto_compact_token_limit`, `service_tier`, `hide_agent_reasoning`, `show_raw_agent_reasoning`), `-m`/`--model`, `--disable`, `-i`/`--image`, `--output-schema`, `--local-provider`, `--color`, `--oss`, `--strict-config` |
| Antigravity CLI | refused: in headless mode it still offers its tools, and only denies an action it cannot approve | |

- A harness argument after `--` that is not in the table is refused, never passed on; the
  message names it and what the harness takes. `mukade harnesses --json` gives the same list
  (`args`).
- **Codex CLI** keeps the sub-agent tools a thread was started with for the whole thread:
  `--no-tools --session` continues only a thread whose turn context says it was started without
  them (`multi_agent_version: "disabled"`, a thread started with `--no-tools`), and refuses another
  (exit 2).
- **Hermes Agent** refuses to continue a session that was started with its tools (`--toolsets`
  differs from the session's), without calling the model: exit 4. A session started with
  `--no-tools` continues with `--no-tools`.
- **Hermes Agent**: `--toolsets=` takes away every tool Hermes builds, but not what reaches the
  request another way. mukade reads Hermes first (`hermes plugins list --json`, `hermes config get`
  of `custom_providers`, `providers`, `auxiliary`, `model`, `fallback_providers` and
  `fallback_model`, `hermes config path`) and refuses the run
  (exit 2) when:
  - a plugin that is not Hermes's own is installed, enabled or not: one can add tools to each
    request (an `llm_request` middleware), or serve the model itself over ACP, an agent that reads
    and writes files in the run's folder. mukade's own chat plugin counts too. Remove them with
    `hermes plugins remove <name>`;
  - the `plugins` folder of the Hermes home holds a folder, or its `model-providers` folder does
    (a name that starts with a dot does not count). Hermes loads a model provider that has only an
    `__init__.py`, and `hermes plugins list` does not show it. Remove the folder;
  - a custom provider or an auxiliary task has an `extra_body`: Hermes adds it to each request as
    it is, and it can carry tools or a provider's web search;
  - the configuration hands the turn to Codex's app-server: `model.openai_runtime:
    codex_app_server` (what `hermes codex-runtime codex_app_server` sets), or an `api_mode` or
    `transport` of `codex_app_server` for the model, a provider or a fallback. Codex then offers
    the model its own tools, a shell among them, whatever `--toolsets=` says. It is refused
    whatever the provider, as the caller's `--provider` or a fallback can switch to one that Codex
    serves. Set it back with `hermes codex-runtime auto`, or remove it;
  - `HERMES_TUI_GATEWAY_URL` is set: the run would go to a gateway elsewhere;
  - the home's `gateway.lock` is a link to another home's: Hermes takes the home for an overlay of
    that one, and runs the turn in that home's gateway, with its plugins and configuration, which
    mukade did not read. Ask in that home instead;
  - a gateway already serves the Hermes home (it holds `gateway.lock`). Hermes runs every turn in
    a gateway its runs share, and the gateway keeps the plugins and the configuration it loaded,
    even once they are removed. A gateway started by hand can also load a project's plugins. Stop
    it with `hermes gateway stop`. A run with tools leaves its gateway running for ten minutes; a
    `--no-tools` run starts its own, and mukade stops it once the run has finished.

  What mukade cannot read stops the run (exit 4). `--image`, `--run-budget` and `-v` are not
  taken: the gateway that runs a `--oneshot` turn refuses them.
- **OpenCode**: the permission of mukade's agent filters OpenCode's own tools, but not what reaches
  the request another way. mukade reads every source of OpenCode's configuration first
  (`opencode debug config --standalone`, in the run's folder, with its store), and refuses the run
  (exit 2) when:
  - a plugin would load: a file whose name ends in `.js` or `.ts` (a file named `.js` too), a
    folder or a link in the `plugin/` or `plugins/` folder of a configuration directory (the global
    one, `OPENCODE_CONFIG_DIR`, a project's `.opencode/`), or an entry of a configuration's
    `plugins` that does not start with `-`. A configuration directory given by a relative path is
    read from the run's folder, as OpenCode reads it. A plugin can rewrite each request and add
    tools to it;
  - a provider, a model or a variant gives the request a body: a provider's `options.body` or
    `options.extraBody`, a model's or a variant's `options.body` or `options.extraBody`, and a
    model's or a variant's other options but OpenCode's own settings (`reasoningEffort`,
    `textVerbosity`, `timeout` and the like). OpenCode sends them as they are, and they can carry
    tools or a provider's web search;
  - a provider, a model or a variant has a setting mukade does not know to be harmless. OpenCode
    gives a provider's package its settings whole, and a package can send one in each request:
    OpenRouter's `plugins` (its web plugin), `web_search_options` and any setting it does not know,
    Alibaba's `enableSearch`, Anthropic's `container`. mukade keeps OpenCode's own settings, the
    effort and thinking settings (`reasoningSummary`, `thinking`, `effort` and the like) and where
    and as whom to connect (`region`, `project`, `profile` and the like). It keeps a few more when
    their value has its one shape: OpenAI's `include` (a list of words), `store` and `serviceTier`,
    and OpenCode's `transport`, `encoding`, `tls`, `compaction` and `cache`.

    The bodies and the settings read are those of the providers the run may use: the provider of
    `--model`, of a configuration's `model`, of an agent's model (OpenCode asks `small_model`, which
    it keeps as the model of the agent `title`, for the title), and `opencode`. Each counts whole,
    with its models and variants. When neither `--model` nor a configuration names a model, OpenCode
    picks one, and every provider counts;
  - a configuration file defines mukade's own agent, `mukade-no-tools` (under `agent` or
    `agents`): OpenCode would merge its fields into the run's agent. One in the caller's
    `OPENCODE_CONFIG_CONTENT` is taken away. mukade reads the configuration with the run's own
    inline configuration, and checks that the run's agent denies every tool;
  - `OPENCODE_MODELS_PATH` or `OPENCODE_MODELS_URL` is set: a model of that catalog (a mode model
    such as `<model>-fast`) can give each request a body of its own, which can carry tools, and
    `debug config` does not show the catalog. OpenCode's own catalog is trusted.

  The MCP servers the listing shows are turned off in the run's inline configuration, by name, and
  the configuration is listed again: a server it does not show turned off refuses the run (exit 2).
  A listing mukade cannot read stops the run (exit 4). `debug config --standalone` is OpenCode 2's
  (`@opencode/cli`): with OpenCode 1 (`opencode-ai`), whose listing fails, the run is refused (exit 2)
  with the version it needs.
- **DeepSeek Harness**: a plugin mukade does not know (one from outside `@deepseek-ai/`, a group,
  an include, one dsh adds later) is disabled with the rest; a group goes with the plugins it holds.
  A row no patch of mukade's can disable refuses the run (exit 2, the plugin named): one with no id,
  one whose id is not a plain string (dsh matches an id with its type, so a patch for `"123"` misses
  the row `123`), and one with a `group` key, which dsh mounts even when it is disabled. mukade then
  reads the profile again with its patch, and refuses the run (exit 2) if dsh would still mount a
  plugin it does not keep, or if a row it mounts carries a `!!js` expression the profile as dsh
  ships it (`dsh --dump-default-config`, without the user's or the caller's patches) does not hold at
  the same place: dsh runs these expressions when it starts, and one can mount a tool's plugin that
  neither dump shows. A user's own `!!js` on a kept row refuses the run too. A patch path, `DSH_HOME`, the home folder or the run's folder with a
  control character in it is refused (exit 2): dsh prints them in its dump as they are, and a line
  break would add lines to it. The run's folder is checked by its real path too, links resolved,
  where dsh reads a relative patch from. A dump mukade cannot read whole, or whose rows name no plugin, stops
  the run (exit 4), rather than read as a profile without tools.
- What `--no-tools` trusts: the harness as installed, and the code the user installed in its home.
  The untrusted prompt cannot turn these on, but code of the user's can still add a tool, and
  mukade does not check for it. Known cases:
  - DeepSeek Harness: a bundle listed in the user's profile is read as the profile as dsh ships it,
    so its `!!js` expressions are trusted. A package in `$DSH_HOME/profiles/<profile>/node_modules`
    with the name of a plugin mukade keeps replaces the installed one.
  - Hermes Agent: `HERMES_TUI_GATEWAY_URL` or `PYTHONPATH` set in `HERMES_HOME/.env` (mukade checks
    only the environment). The gateway's event hooks in `HERMES_HOME/hooks/`. A folder named by
    `HERMES_BUNDLED_PLUGINS`, whose plugins count as Hermes's own. For a profile home, the plugins of
    the root home, whose gateway serves the turn.
  - OpenCode: a provider's or a model's `npm` package that is not OpenCode's own runs in the path
    of each request. When OpenCode falls back to another provider than the configured `model` (or
    continues a session with its own model), the body and settings of that provider are not read.

  mukade does not vouch for a run on a home with any of these. One more limit is of the library,
  not of the command: `mukade::ask::ask_command`, called directly, gives each of its reads a whole
  `--timeout`.
- What `--no-tools` reads before the run (Codex's features and MCP servers, DeepSeek Harness's
  profile, Hermes's plugins and providers, OpenCode's configuration) is read in the run's folder,
  with its stores; it stops when mukade is asked to stop, and its time counts toward `--timeout`:
  every read shares the one deadline with the run, which gets only the time left. A read that would start after the deadline is not started (exit 4, `kind:
  timeout`, the deadline named).
- `mukade harnesses --json` says for each harness whether `--no-tools` runs it (`no_tools`,
  [the JSON](finding-sessions.md#mukade-harnesses---json)): `supported`, and `partial` with the
  tools that `remaining` names, and `args`, the harness arguments it takes after `--` (with
  `equals: false` on an option whose value goes only as the next argument). A caller
  that needs no tool at all takes only `partial: false`, and keeps no list of its own.
- Each translation was checked live: with an MCP server configured, every request the harness
  sent to a mock model offered no tool (Codex: only those `remaining` names), on a new and on a
  continued session
  ([record](../verification/no-tools-live.md)).

### Continuing a session

mukade checks `--session` where the harness would not say:

- **OpenCode** makes a new session for an ID its store lacks. When you select a database, Mukade
  checks the ID before launching OpenCode, including for `--ephemeral` forks. A missing ID exits 2
  with `no OpenCode session <id> in <db>`. If the ID belongs to a sibling database, select that
  file with `--root` or `OPENCODE_DB`.
- **Pi** is given the session's file, so it continues it from any folder instead of asking on stdin
  whether to fork it. An id its store lacks is refused (exit 2).
- **Antigravity CLI** starts a new conversation for an id it does not find: an answer from another
  conversation than the one named is a failure (`kind: answer`, exit 4).

**DeepSeek Harness** refuses a session recorded in another folder itself (`kind: failed`, exit 4):
run it with the session's `--cwd`.

### The JSON answer

`--json` prints one object, `schema` and `ok` first:

```json
{"schema":"mukade.ask/1","ok":true,"harness":"pi","harness_version":"1.7.0","text":"The CLI is in src/cli.rs.",
 "session_id":"01a25647-52a0-75b2-a2e1-6a688db5fd38","ephemeral":false,"model":"claude-haiku-5.5",
 "provider":"openrouter","reported_model":"anthropic/claude-haiku-5.5","reported_provider":"openrouter",
 "usage":{"input_tokens":1840,"output_tokens":95,"cache_read_tokens":0,"cost_usd":0.0021},"duration_ms":4210,
 "leftover":null}
```

| key | says |
|---|---|
| `harness`, `harness_version` | the harness asked, and the version its executable reports |
| `text` | the harness's final answer (Codex: the whole last message it wrote) |
| `session_id` | the session the answer was kept in, for `--session` next time; `null` with `--ephemeral` |
| `ephemeral` | whether the run was `--ephemeral` |
| `model`, `provider` | what was asked for; `null` for the harness's default |
| `reported_model`, `reported_provider` | what the harness says answered, where it says (Claude Code: the model; Pi: both; Hermes: the model) |
| `usage` | `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`, `cost_usd`: only those the harness counted, for this run alone; `null` when it counted none. `input_tokens` is the input read neither from nor into the cache, for every harness (Codex counts both in its input: mukade takes them off) |
| `duration_ms` | how long the run took, cleanup included |
| `leftover` | the command that removes what an ephemeral run could not (OpenCode's session); also said on stderr |

Without `--json` the answer is printed as it is, nothing else on stdout. A leftover is said on
stderr: `mukade: the run left a session in <harness>'s store; remove it with: <command>`.

### Failures and exit codes

A failure is `{"schema": "mukade.ask/1", "ok": false, "harness": ..., "error": {"kind", "message", "leftover"}}`,
the message on stderr too:

| `kind` | exit | when |
|---|---|---|
| `unsupported`, `invalid` | 2 | an option the harness cannot honour, an empty prompt or one that is not UTF-8, a value that would be read as an option, a `--cwd` that is not a folder, a session the store lacks; nothing was started |
| `spawn` | 4 | the executable could not be started (not installed: `mukade harnesses`), or mukade could not prepare the run's folder |
| `timeout` | 4 | no answer by the deadline; the harness and what it started were stopped |
| `interrupted` | 4 | mukade was stopped (Ctrl+C, `SIGTERM`, `SIGHUP`) while the harness ran; it and what it started were stopped |
| `failed` | 4 | the harness exited with an error: the message is what it said, then its stderr |
| `answer` | 4 | it exited cleanly but reported a failure (Pi's `stopReason: error`) or gave no answer; what it said on stderr follows, in brackets |
| any of the above, with `leftover` | 5 | and the run left a session to remove: the command is in `leftover` |

A command-line mistake (an unknown option, a harness that does not exist, a prompt given twice) is
exit 1 with the reason on stderr, and no JSON: the command was never understood. The codes are those
of every mukade command ([exit codes](troubleshooting.md#exit-codes)).

### How a run behaves

- Every run uses a folder of its own under `mukade-data/tmp`
  ([where its files go](configuration.md#where-its-files-go)), removed when it ends.
- A reader that closes mukade's output early ends `ask` and `models` quietly, exit 0, as every
  command. A failure of the run itself keeps its message and code (a refused `ask --json` still
  exits 2), and the note on a session the run left in the harness's store is still printed on
  stderr.
- A harness may retry an unreachable provider for minutes (Codex without end): `--timeout` bounds it.
- **Continued sessions count the run alone.** Codex and Hermes report what the whole session has
  used; mukade reads what the session had counted before the run (Codex's rollout, Hermes's
  `state.db`) and takes it off. When it cannot read it, `usage` is `null` rather than the
  session's total. Claude Code counts the run's tokens but the session's cost and models: a
  continued session has no `cost_usd`, and `reported_model` only when the session has used one
  model.
- **Stopping mukade stops the harness.** On Linux and macOS, `SIGINT`, `SIGTERM` or `SIGHUP` stops
  the harness and every process it started, cleans up as after any run (an ephemeral OpenCode
  session is deleted) and ends with `kind: interrupted`; a second signal ends mukade at once. On
  Linux a harness also dies with mukade killed outright (`SIGKILL`). On Windows Ctrl+C reaches the
  harness's console as it reaches mukade, but a caller that ends mukade some other way stops the
  process tree itself (`taskkill /T /PID <pid>`) or relies on `--timeout` **[U]**.
- What each harness prints, and how it was checked live:
  [the record](../verification/ask-and-models-live.md); the design:
  [ask and models](../superpowers/specs/2026-12-08-ask-and-models-design.md).

### Remote API endpoints (`mukade ask remote` and `mukade models remote`)

`remote` sends a stateless prompt through the same endpoint profiles and provider client as
[remote room members](chat-remote.md). Run `mukade endpoints protocols` to list the installed
adapters. The [adapter reference](remote-models.md#adapter-reference) covers native APIs,
OpenAI-compatible services and local servers.

- **Saved profile**: `--endpoint <name>` loads `<data folder>/endpoints.json` (managed with
  `mukade endpoints`, the top-level alias of `mukade chat endpoints`). `--model`,
  `--max-tokens` and `--output-field` override the profile's values for that call.
- **Ad-hoc**: `--base-url <url>` (plus `--model <id>` for `ask`) calls an endpoint without saving
  a profile or requiring a chat data folder. `--protocol` defaults to `openai-chat`; pass
  `--key-env <VARIABLE>` when the endpoint requires an API key (omit for keyless local servers).
- **Security**: raw key flags (`--key`, `--api-key`, `--token`, `--api-token`) are refused (exit
  1) without repeating the value; credentials in `--base-url` or key-shaped `--key-env` values are
  refused (exit 2); plain `http` with a key is accepted only for loopback (`localhost`,
  `127.0.0.1`, `::1`); redirects are never followed; provider error bodies are never printed; an
  answer echoing the configured key is withheld (exit 4, `kind: answer`). The explicit prompt you
  pass to `mukade ask remote` is sent verbatim without secret masking.
- **Options**: `--ephemeral` is always true for remote calls; `--no-tools` is accepted when `--mcp`
  is omitted and refused alongside `--mcp` (exit 2). `--effort` accepts `zero`, `none`, `low`,
  `medium`, `high`, `xhigh`, `max`, or `minimal`. `--system <text>` sets an optional system
  instruction. Local-only options (`--session`, `--provider`, `--cwd`, `--root`, `--<harness>-exe`,
  `-- <args>…`, and `--offline` on `models`) are refused with exit 2 (`kind: unsupported`).
- **Structured output** with `--schema <file|{json}>` accepts an inline JSON Schema
  object (when starting with `{`) or a path to a UTF-8 JSON file, with optional
  `--schema-name <name>` (default `response`, `^[A-Za-z0-9_-]{1,64}$`). The
  [adapter and model](remote-models.md#output-limits-tools-and-json) determine the request field
  and how strictly generation is constrained. Mukade parses the final JSON and checks root type
  and required keys unless the root uses `$ref`, `anyOf` or `oneOf`. A failed local check
  returns exit 4 with `kind: answer`. Use [`--schema-mode`](model-registry.md#structured-answers-and-tools)
  to choose `auto`, `strict`, `tool`, `json` or `prompt`. Successful JSON reports include
  `structured_via` for schema requests and `warnings` when the linked variant suggests a conflict.
- **MCP tool loop (`--mcp`)**: repeatable `--mcp <spec>` connects to Streamable HTTP (`http(s)://…`)
  or stdio MCP servers, lists their tools, and runs a bounded multi-round tool-calling loop up to
  `--max-tool-rounds <n>` (default 20, max 200; within the overall `--timeout` deadline). A `<spec>`
  may be a direct `http(s)://` URL, inline JSON starting with `{`, or a JSON config file in either
  `{"mcpServers": { "<name>": { ... } }}` or single-server form:
  - HTTP entry: `url`, optional `type` (`"http"` or `"streamable-http"`), optional `bearer_env`
    (environment variable holding a Bearer token), optional `headers_env` (`Header -> ENV`), optional
    `headers` (`Header -> value`). Plain `http://` with credentials is accepted only for loopback.
  - Stdio entry: `command`, optional `type` (`"stdio"`), optional `args`, `env`, `cwd`. Spawned
    servers are terminated when the run ends, times out, or is interrupted.
  - Combine `--mcp` and `--schema` when the selected route and model support both together.
  - [`--vision`](mcp-vision.md) allows inline MCP PNG and JPEG images to reach this endpoint
    for this run. The next request receives the current round's images. Older rounds keep text.
    `--max-vision-bytes` lowers the 128 MiB cumulative budget. Without opt-in the model sees
    text placeholders. Mask secrets in pixels and metadata at the source.
- **JSON contracts**: `mukade ask remote --json` emits `mukade.ask/1` with `"harness": "remote"`,
  `"ephemeral": true`, `"session_id": null`, `"protocol"`, `"truncated"`, optional `"endpoint"`,
  and (when `--mcp` is used) `"tool_rounds"` and `"tool_calls"` (omitted when `--mcp` is not used).
  Each entry of `"tool_calls"` holds `name`, `server`, `is_error`, `duration_ms` and, for a call
  that failed, `error` with a masked description up to 1 KiB. An error containing an image
  gets a generic description to keep its contents private. The output of a
  call that worked is not kept.
  A run with `--mcp` that fails (out of `--max-tool-rounds`, past `--timeout`, a server gone, an
  answer that breaks `--schema`) keeps what it did in its failure object, beside `"error"`:
  `"usage"`, `"tool_rounds"`, `"tool_calls"` and `"duration_ms"`, never a `"text"`.
  `mukade models remote --json` queries the endpoint's model list and emits `mukade.models/1` with
  `"harness": "remote"` and `"source": "endpoint"`.

### From a program

The same calls are in the Rust library: `mukade::ask::ask` and `mukade::models::list_models` need
no `chat` feature; `mukade::ask::ask_remote` (`ask_remote_async`) and
`mukade::models::list_remote_models` (`list_remote_models_async`) use the default `remote` feature.
`ask_command` and `parse_answer` build a harness's command and read its output without running
anything. See the [README](../../README.md#asking-a-harness) and
[Automation and hosts](automation.md#using-mukade-as-a-library).

## See also

- [Commands and options](commands.md#options-of-ask-and-models): the options of `ask` and `models` beside every other command's.
- [Finding and reading sessions](finding-sessions.md#mukade-harnesses---json): `harnesses --json`, which says what `ask` and `models` can do with each harness.
- [Stores, executables and files](configuration.md): store variables, `--root`, executables, and the `mukade-data/tmp/ask-*` folders.
- [Automation and hosts](automation.md): `mukade serve` and the Rust library.
- [Harnesses](harnesses/README.md): one page per harness, with its `ask` and `models` examples.
- [Exit codes and troubleshooting](troubleshooting.md): what a refusal or a failure means.
