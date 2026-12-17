# Commands and options

Every command, the harness names and every option on one page: a reference card. Each command
links to the section that explains it; `mukade --help` prints the usage text from the executable
itself.

## Examples

```powershell
mukade --help                                       # the usage text, with every option of the session commands
mukade ask --help                                   # ask, models and chat have options of their own: ask --help, models --help, chat --help
mukade list --root 'D:\portable\claude\config'      # with --root the harness may be left out: the store's layout names it
mukade list --children claude_code --archived false # options go anywhere after the command
mukade dump claude_code YOUR_CLAUDE_SESSION_ID --output 'C:\work\session.json'   # a document written as UTF-8 by mukade itself
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --timing   # where the time went, on stderr
```

## The commands

| command | does | prints |
|---|---|---|
| [`mukade help`, `-h`, `--help`](getting-started.md#get-it) | the usage text | text |
| [`mukade --identity`](getting-started.md#get-it) | `{"name","version","commit","target"}` | JSON |
| [`mukade --version`, `-V`](getting-started.md#get-it) | `mukade <version>` | text |
| [`mukade harnesses`](finding-sessions.md#mukade-harnesses) | inventory of the supported harnesses on this machine | text |
| [`mukade harnesses [<harness>] --json`](finding-sessions.md#mukade-harnesses---json) | the executable, version and configuration folder of each harness, or of one, and what `ask` and `models` can do with it | JSON |
| [`mukade scan <dir> [--depth <n>]`](finding-sessions.md#mukade-scan) | every installation below a folder | JSON |
| [`mukade detect <dir>`](finding-sessions.md#mukade-detect) | which harness stores a folder holds | JSON |
| [`mukade list <harness> [options]`](finding-sessions.md#mukade-list) | the sessions, one per line | JSON lines |
| [`mukade overview <harness> <session-id>`](finding-sessions.md#mukade-overview) | one session's listing row, from the two ends of its file | JSON |
| [`mukade work <harness> <session-id> [--json]`](work-and-handoff.md#mukade-work) | the git work in the folder of a session, read-only | text, or JSON |
| [`mukade handoff <harness> <session-id> <dest-harness> [--run]`](work-and-handoff.md#mukade-handoff) | a note on that work, and the command that starts a harness on it (`claude_code`, `codex` or `antigravity`) | text and a JSON array |
| [`mukade intents`](what-travels.md#mukade-intents) | the editable summary prompts | JSON |
| [`mukade dump <harness> <session-id> [options]`](finding-sessions.md#mukade-dump) | export a session as one harness-neutral document | JSON document |
| [`mukade dump <harness> <session-id> --clip <bytes>`](finding-sessions.md#a-session-of-any-size) | the document of a session of any size, long strings cut | JSON document |
| [`mukade dump <harness> <session-id> --stream`](finding-sessions.md#a-session-of-any-size) | every entry of a session in full, one per line | JSON lines |
| [`mukade write <harness> <document.json> [options]`](moving-sessions.md#mukade-write) | import a document as a new session | receipt |
| [`mukade hop <src-harness> <session-id> <dst-harness> [options]`](moving-sessions.md#mukade-hop) | read the source and write the destination in one process | receipt |
| [`mukade document opencode <src-harness> <session-id> [options]`](moving-sessions.md#mukade-document) | OpenCode's import document, nothing written | JSON |
| [`mukade models sync`, `status`, `search <text>`, `inspect <provider>/<model>`](model-registry.md) | refresh or query the local models.dev registry and compare linked profiles | text, or JSON |
| [`mukade models [<harness>] [--json] [--offline]`](ask-and-models.md#mukade-models) | the models a harness can be asked to use, or every installed harness's | text, or JSON |
| [`mukade ask <harness> [<prompt> \| -] [options] [-- <args>]`](ask-and-models.md#mukade-ask) | one prompt to a harness's own program, headless, and its answer | text, or JSON |
| [`mukade serve`](automation.md#mukade-serve) | the desktop window's work, request by request, until its input ends | JSON lines |
| [`mukade chat start [--port <n>]`](chat.md#the-service-and-its-commands) | start the background chat service | JSON |
| [`mukade chat status`, `mukade chat stop`](chat.md#the-service-and-its-commands) | whether it runs (`running`, `stopped`, `unreachable`); stop it, rooms and messages stay | JSON |
| [`mukade chat serve [--port <n>]`](chat.md#the-service-and-its-commands) | run the service in the foreground; Ctrl-C stops it | |
| [`mukade chat tools`](chat.md#the-service-and-its-commands) | every operation with its arguments | JSON lines |
| [`mukade chat launch <harness> --room <name> [options] [-- <args>]`](chat.md#launch-start-an-instance-in-the-room) | start a harness already in a room (`claude_code`, `codex`, `opencode`, `pi`, `deepseek_harness`, `hermes`, `antigravity`) | the harness's own |
| [`mukade chat connect <harness> [--dry-run]`, `mukade chat disconnect <harness> [--dry-run]`](chat.md#connect-the-chat-tools-in-every-session) | add the running service to the harness's own MCP servers (user scope), or take it out | JSON |
| [`mukade chat trust <harness> [--dry-run]`](chat.md#trust-codexs-hooks-once) | trust the launch hooks once, for a harness that runs a hook only when trusted (`codex`), or install the plugin a launched Hermes joins through (`hermes`) | JSON |
| [`mukade chat <operation> [--<argument> <value>]… [--json]`](chat.md#by-hand-the-operations-as-commands) | call one operation on the running service | JSON (on one line with `--json`) |
| [`mukade chat remote <endpoint> --room <name> [options]`](chat-remote.md#put-a-model-in-a-room) | a model reached over an API joins a room as a member, with no tools | JSON lines, one per answer |
| [`mukade chat endpoints`, `endpoints add <name> …`, `endpoints remove <name>`](chat-remote.md#endpoint-profiles) | the endpoint profiles of remote members | JSON lines |

## Harness names

A command names a harness by its CLI name. Seven are sources and destinations; Antigravity IDE and
VS Code Copilot are **sources only**: a `hop` or `write` into them is refused (exit 2,
`unsupported: <harness> is a source only: mukade does not write its sessions`).

| CLI name | harness | can be |
|---|---|---|
| `claude_code` | [Claude Code](harnesses/claude-code.md) | source, destination |
| `codex` | [Codex CLI](harnesses/codex.md) | source, destination |
| `opencode` | [OpenCode](harnesses/opencode.md) | source, destination |
| `pi` | [Pi](harnesses/pi.md) | source, destination |
| `hermes` | [Hermes Agent](harnesses/hermes-agent.md) | source, destination |
| `deepseek_harness` | [DeepSeek Harness](harnesses/deepseek-harness.md) | source, destination |
| `antigravity` | [Antigravity CLI](harnesses/antigravity.md) | source, destination |
| `antigravity_ide` | [Antigravity IDE](harnesses/antigravity-ide.md) | source only |
| `vscode_copilot` | [VS Code Copilot](harnesses/vscode-copilot.md) | source only |

The store variable of each harness, its default location, its executable's flag and variable, and
how a store is found: [Stores and executables](configuration.md#stores-and-executables).

## Rules for every command

- With `--root` the harness may be left out of `list`, `overview`, `work`, `handoff`, `dump` and a
  hop's source: it is inferred from the folder's own layout when exactly one harness is recognized
  there, or from the only installation below it ([Stores](configuration.md#stores)). `write` always
  needs it.
- Options go anywhere after the command.
- An unknown option is refused (exit 1), and so is every option the command does not take, before
  anything is read, written or started, with a message that names the commands that take it
  (`--output is supported only by dump`, `--cwd is supported only by hop, write and document`).
  `detect`, `scan`, `intents` and `harnesses` add what they do take
  (`--root is supported only by list, overview, work, handoff, dump, hop, write and document; scan takes only --depth`).
  `--timing` goes with every command of this page but `ask`, `models`, `chat`, `serve` and
  `--identity`. The tables below say which command takes which option.
- A `--<harness>-exe` is taken only for a harness the command starts: the destination of `hop`,
  `write`, `document` and `handoff`, and the source of `dump` and `hop` with `--compaction summary`
  or `--intent`. Any other is refused (exit 1): `--pi-exe is not used here: this hop starts only codex`,
  `--claude-exe is not used here: this dump starts no harness; it starts its source, claude_code, only for --compaction summary or --intent`.
- A program that closes mukade's output early (`mukade list claude_code | head -1`) ends the
  command there, quietly: nothing on stderr, exit 0, on every platform and for every command
  (`ask`, `models` and `chat` too). A failure of the command itself is still reported with its own
  message and code. `write` and `hop` save `--manifest` before they print the receipt, so the
  manifest is kept even when the receipt cannot be printed.

## Options

### Which options each command takes

| option | commands | what |
|---|---|---|
| `--root <dir>` | list, overview, work, handoff, dump, write, hop (the source), document (the source) | the store to use, and to infer the harness from (`ask` and `models`: [below](#options-of-ask-and-models)) |
| `--dest-root <dir>` | hop | the destination's store or installation folder |
| `--cwd <dir>` | write, hop, document | the project the destination files the session under (a relative path is resolved against where the command runs) |
| `--from-file <path>` | dump, hop, document | read the source from a file instead of its store |
| `--archived <true\|false>` | list | include (default) or leave out archived sessions |
| `--children` | list, dump, hop, write | the subagent sessions too ([Carry the subagent sessions](what-travels.md#carry-the-subagent-sessions)) |
| `--depth <n>` | scan | folder levels to descend (default 8) |
| `--output <path>` | dump | write the document to this file (UTF-8) instead of stdout |
| `--clip <bytes>` | dump | cut every string longer than this (at least 1024: a smaller number is taken as 1024) ([A session of any size](finding-sessions.md#a-session-of-any-size)) |
| `--stream` | dump | every entry in full, one JSON line each, then the meta |
| `--json` | work, harnesses | print the work, or the harnesses, as one JSON object |
| `--run` | handoff | run the command in the session's folder |
| `--manifest <path>` | write, hop | also save the manifest there |
| `--timing` | every command but ask, models, chat, serve, `--identity` and `--version`, which refuse it | print where the time went, phase by phase, on stderr ([Speed](troubleshooting.md#speed)) |

`--clip` and `--stream` read one session of the store by its ID: they cannot go together, nor with
`--from-file`, `--children`, `--all-branches` or a compaction. `--children` cannot go with
`--from-file` either.

### What travels

More in [Choose what travels](what-travels.md).

| option | commands | what |
|---|---|---|
| `--compaction <mode>` | dump, hop (`native`: document, hop) | `none` (default), `portable`, `summary`, `native` |
| `--intent <name>` | dump, hop | summary prompt `intent-prompts/<name>.md`; implies `--compaction summary` |
| `--keep-turns <n>`, `--summary-model <id>`, `--summary-timeout <s>` | dump, hop | with `summary` only ([summary](what-travels.md#summary-the-sources-own-model-writes-one)) |
| `--context-window <n>`, `--max-output-tokens <n>`, `--text-token-factor <f>` | document, hop | with `native` only; the factor is at least 1 ([native](what-travels.md#native-keep-everything-add-a-native-boundary)) |
| `--interrupted keep\|drop` | write, hop, document | whether the work of unfinished turns travels ([interrupted turns](what-travels.md#a-session-with-interrupted-turns)) |
| `--all-branches` | dump, hop, document | every branch of a Claude Code or Pi tree, a Codex thread's redone pages and rolled-back turns ([branches](what-travels.md#a-session-that-was-rewound-or-branched)) |
| `--without-tools` | write, hop, document | omit historical tool calls and results ([Leave out tool calls](what-travels.md#leave-out-tool-calls)) |
| `--reasoning <mode>` | write, hop, document | `drop_foreign` (default), `as_text`, `drop` |
| `--dest-protocol <p>` | write, hop, document | `anthropic-messages`, `openai-responses`, `openai-chat`, or a provider's name for one in any case (`anthropic`, `claude`; `openai`, `responses`, `codex`; `chat`, `chat-completions`, `openai-completions`); any other name is refused (exit 1) |
| `--dest-shell <s>` | write, hop, document | `bash`, `sh`, `zsh`, `dash`, `ksh`, `posix`, `powershell`, `pwsh` (any case, a path to one too), `none`; default: the shell the destination runs |
| `--tool-map <path>` | write, hop, document | explicit source-to-destination tool bindings |

How `--reasoning`, `--dest-protocol`, `--dest-shell` and `--tool-map` decide what reaches the
destination: [Tool calls and reasoning](what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when).

### The destination

More in [Host and automation options](automation.md#host-and-automation-options) and
[Stores and executables](configuration.md#stores-and-executables).

| option | commands | what |
|---|---|---|
| `--dest-version <v>` | write, hop | the destination's own version stamp |
| `--model-provider <id>`, `--model <id>` | write, hop, document | the destination's provider and model |
| `--project-id <id>` | write, hop, document | the destination's project (OpenCode requires one) |
| `--dest-id <id>` | write, hop, document | the destination or preview ID. A write or hop refuses an ID the destination's store already holds (exit 2) |
| `--dest-path <path>` | write, hop | a reserved file for a file-based destination |
| `--dest-agent <name>`, `--metadata-file <path>` | write, hop, document | OpenCode only: primary agent; JSON session metadata |
| `--expect-sha256 <hash>` | hop | refuse when the source's fingerprint changed |
| `--resume-prompt <text>` | write, hop | resume in the destination and keep its reply in the receipt |
| `--claude-exe`, `--codex-exe`, `--opencode-exe`, `--pi-exe`, `--hermes-exe`, `--dsh-exe`, `--agy-exe <path>` | the destination of write, hop, document and handoff; the source of dump and hop with a summary | the binary to spawn, of a harness the command starts and of no other ([Rules for every command](#rules-for-every-command)); `ask` and `models`: [below](#options-of-ask-and-models) |
| `--antigravity-ide-exe`, `--vscode-exe <path>` | none | the binary of a source-only harness, which no command starts: these commands refuse it |

### Options of `ask` and `models`

`ask` and `models` read no session and have options of their own (`mukade ask --help`,
`mukade models --help`). More in [Asking a harness](ask-and-models.md).

| option | commands | what |
|---|---|---|
| `--model <id>` | ask | the model, as the harness names it (`mukade models <harness>` lists them) |
| `--provider <id>` | ask | the model's provider, for a harness that takes it apart (Codex, OpenCode, Pi, Hermes, DeepSeek Harness) |
| `--effort <level>` | ask | reasoning effort or thinking level, in the harness's words |
| `--session <id>` | ask | continue this session of the harness instead of starting one |
| `--ephemeral` | ask | keep nothing in the harness's store (Claude Code, Codex, OpenCode, Pi) |
| `--no-tools` | ask | offer the model no tools; refused (exit 2) where the harness would still offer one (Antigravity), partial for Codex: `harnesses --json` says which |
| `--prompt-file <path>` | ask | read the prompt from a file (`-`: stdin) |
| `--cwd <dir>` | ask | the folder the harness runs in (default: this one) |
| `--timeout <seconds>` | ask (default 600), models (default 120) | stop the run or the listing after this long; `0`: no deadline |
| `--json` | ask, models | one JSON object: `mukade.ask/1`, `mukade.models/1` |
| `--offline` | models | no network: the harness answers from the catalog it has |
| `--root <store>` | ask, models | the harness's store: its variable is set for the run |
| `--<harness>-exe <path>` | ask, models | the harness's executable |
| `-- <args>…` | ask | handed to the harness as they are, before the prompt |
| `--endpoint <name>` | ask remote, models remote | saved endpoint profile from `mukade endpoints` (`endpoints.json`) |
| `--base-url <url>` | ask remote, models remote | ad-hoc endpoint base URL (mutually exclusive with `--endpoint`) |
| `--protocol <name>` | ask remote, models remote | ad-hoc wire protocol: `openai-chat` (default), `openai-responses`, `anthropic` |
| `--key-env <VAR>` | ask remote, models remote | ad-hoc environment variable holding the API key |
| `--system <text>` | ask remote | optional system instruction sent ahead of the prompt |
| `--max-tokens <n>` | ask remote | output token limit for one answer |
| `--output-field <name>` | ask remote | `openai-chat` output limit field: `max_tokens` or `max_completion_tokens` |
| `--schema <file\|{json}>` | ask remote | strict JSON Schema object for structured output (`openai-chat`, `openai-responses`, `anthropic`) |
| `--schema-name <name>` | ask remote | name for `--schema` (default `response`) |
| `--mcp <spec>` | ask remote | repeatable MCP server (`http(s)://` URL, inline JSON, or JSON config file) for a tool-calling loop |
| `--max-tool-rounds <n>` | ask remote | maximum MCP tool-calling rounds when `--mcp` is used (default 20, max 200) |

`mukade endpoints [list | add | remove]` is a top-level alias of `mukade chat endpoints` and
manages the same `<data dir>/endpoints.json` profiles used by `mukade chat remote`, `mukade ask
remote`, and `mukade models remote`.

### Options of `chat`

`mukade chat --help` lists them all. `start` and `serve`: `--port <n>`;
[`launch`](chat.md#launch-start-an-instance-in-the-room): `--room`,
`--role peer|lead|worker|observer`, `--listen <seconds>`, `--max-wakes <n>`; `connect`,
`disconnect` and `trust`: `--dry-run`; [an operation](chat.md#by-hand-the-operations-as-commands):
its arguments with dashes (`room_id` is `--room-id`), `--text-file <file|->`, `--json`, and
`--output <file>` for `export`. `remote` and `endpoints add`: see
[Remote room members](chat-remote.md).

## See also

- [Using mukade](README.md): pick your task.
- [Getting started](getting-started.md): the executable and a first hop.
- [Stores, executables and files](configuration.md): store variables, executables, `--root`, `--dest-root`.
- [Exit codes and troubleshooting](troubleshooting.md): what each exit code means.
- [Harnesses](harnesses/README.md): one page per harness.
