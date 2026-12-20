# Mukade CLI reference

[Examples by command](examples.md) · [PowerShell and Bash recipes](recipes.md) · [Swarm](swarm.md) · [Plugin and factory examples](plugin-cli.md)

[Install](getting-started.md) · [Manual](README.md) · [Store variables](configuration.md) · [Exit codes](troubleshooting.md#exit-codes)

Use `mukade` and `vago` on PATH, or `.\mukade.exe` and `.\vago.exe` in the Windows release folder. Replace uppercase placeholders with actual values. Brackets indicate optional arguments. Use `mukade --version` or `-V` for the version and `mukade --identity` for build details. `mukade --help`, `-h` and `help` show the main syntax.

## The commands

| Task | Syntax after `mukade` | Result |
| --- | --- | --- |
| [Inventory](finding-sessions.md) | `harnesses` | Programs, versions, stores and counts |
| Capabilities | `harnesses [HARNESS] --json` | Machine-readable inventory without opening stores |
| Identify a store | `detect PATH` | Candidates and evidence |
| Search below a folder | `scan DIRECTORY [--depth N]` | Installations and truncation status. Default depth 8. |
| Find IDs | `list HARNESS [--root PATH] [--archived true\|false] [--children]` | One JSON object per session |
| Inspect one | `overview HARNESS ID [--root PATH]` | One listing row |
| [Resume a session](finding-sessions.md#mukade-resume) | `resume HARNESS ID [--root PATH]` | Opens the original conversation in this terminal |
| [Inspect Git](work-and-handoff.md) | `work HARNESS ID [--root PATH] [--json]` | Project, worktrees, branches, uncommitted paths and notes |
| Start from files | `handoff HARNESS ID DEST [--root PATH] [--run]` | Saves a note. `--run` starts a new session. |
| [Export](moving-sessions.md) | `dump HARNESS ID [--output FILE]` | Importable JSON unless clipped or streamed |
| Copy directly | `hop HARNESS ID DEST [--root SOURCE] [--dest-root TARGET]` | New session and receipt |
| Import | `write DEST FILE [--root TARGET]` | New session from a Mukade export |
| Preview OpenCode | `document opencode HARNESS ID` | Native import document and report |
| [Summary templates](what-travels.md) | `intents` | Names, paths and origins |
| [Host API](automation.md) | `serve` | JSON Lines over stdin and stdout |

**Harness IDs** are `claude_code`, `codex`, `opencode`, `pi`, `hermes`, `deepseek_harness`, `antigravity`, `antigravity_ide` and `vscode_copilot`. The last two are session sources only. [Compare capabilities](harnesses/README.md).

### Session options

- `--root PATH` selects the source on reads and the destination on `write`. With an unambiguous layout, omit the source harness on `list`, `overview`, `resume`, `work`, `handoff`, `dump` and `hop`. Use `--dest-root PATH` only on `hop`. Set [profile variables](configuration.md) when omitting paths. For `resume`, the harness's standard profile is the fallback.
- `--from-file PATH` reads a supported native source on `dump`, `hop` or `document`. Keep the ID argument. `--all-branches` requests full trees on supported sources. `--children` includes subagent sessions on `list`, `dump`, `hop` and `write`.
- `dump --clip BYTES` shortens strings (minimum 1,024). `dump --stream` emits full entries and a final metadata line. Use either with a store ID, without compaction, children, all branches or a source file. [Reading large histories](../reading-large-sessions.md).
- `--archived false` excludes archived rows. Default `true` includes them. `--timing` reports phase timings on stderr for supported session commands.
- For programs the operation starts, choose `--claude-exe`, `--codex-exe`, `--opencode-exe`, `--pi-exe`, `--hermes-exe`, `--dsh-exe` or `--agy-exe`. An OpenCode source export follows `MUKADE_OPENCODE_EXE`.

### Destination options

Use with `hop`, `write` and `document` where the destination allows them. See [transfer rules](what-travels.md) and [host options](automation.md#host-and-automation-options).

| Options | Effect |
| --- | --- |
| `--cwd PATH`, `--model-provider ID`, `--model ID`, `--project-id ID` | Choose the project directory, provider, model and project identity |
| `--dest-protocol NAME` | Set `anthropic-messages`, `openai-responses` or `openai-chat` for replay decisions |
| `--dest-shell NAME` | Set bash, sh, zsh, dash, ksh, posix, powershell, pwsh, a supported path or `none` |
| `--without-tools`, `--tool-map FILE` | Omit calls and results or supply exact mappings |
| `--interrupted keep\|drop` | Keep unfinished agent work by default. Dropping retains the prompts. |
| `--reasoning drop_foreign\|as_text\|drop` | Keep only compatible reasoning by default, render readable text or discard |
| `--dest-id ID` | Reserve an unused destination ID where supported |
| `--dest-agent NAME`, `--metadata-file FILE` | OpenCode primary agent and JSON metadata |
| `--dest-version VERSION`, `--dest-path FILE` | Version stamp or eligible file reservation for `hop` and `write` |
| `--manifest FILE`, `--resume-prompt TEXT` | Save the conversion report or immediately ask the destination after `hop` or `write` |
| `--expect-sha256 HASH` | Require an unchanged captured source on `hop` |

### Compaction

| Mode | Additional options |
| --- | --- |
| `none` | Default. Use the complete selected history. |
| `--compaction portable` | `dump` or `hop` reuses a saved summary and tail. |
| `--compaction summary` | `dump` or `hop` asks the source model. `--intent NAME` implies this mode. `--keep-turns N` defaults to 0. `--summary-model ID` selects a model. `--summary-timeout SECONDS` defaults to 300. |
| `--compaction native` | `hop` or `document` needs `--context-window N`. `--max-output-tokens N` defaults to 16,000. `--text-token-factor F` sets an optional multiplier of at least 1. |

## Models and prompts

```text
mukade models [HARNESS] [--offline] [--timeout SECONDS] [--json]
mukade ask HARNESS [PROMPT|-] [--model ID] [--provider ID] [--effort LEVEL]
mukade models remote (--endpoint NAME | --base-url URL [--protocol NAME] [--key-env VAR])
mukade ask remote [PROMPT|-] (--endpoint NAME | --base-url URL --model ID [--protocol NAME] [--key-env VAR])
```

| Scope | Options |
| --- | --- |
| [Listing and asking](ask-and-models.md) | `--json`, `--timeout SECONDS` (120 for listing, 600 for ask, zero disables). Local profiles accept `--root PATH` and executable overrides. |
| One prompt | Argument, stdin or `--prompt-file FILE`. Choose `--model ID`, `--effort LEVEL` or `--no-tools` where supported. |
| Local ask | `--cwd PATH`, `--provider ID`, `--session ID`, `--ephemeral` and harness arguments after `--`. Codex tool suppression is partial. |
| System prompt | `--system TEXT` or `--system-file FILE`, for remote and for local harnesses. `system.mode` in `mukade harnesses --json` says whether a harness takes it with its own switch (`native`) or ahead of the prompt (`prepended`). |
| [API ask](remote-models.md) | `--max-tokens N`, `--output-field max_tokens\|max_completion_tokens`. Efforts include `zero`, `none`, `minimal`, `low`, `medium`, `high`, `xhigh` and `max` subject to adapter limits. |
| Structured answer | `--schema FILE_OR_JSON`, `--schema-name NAME`, `--schema-mode auto\|strict\|tool\|json\|prompt` |
| [MCP tools](mcp-vision.md) | Repeat `--mcp SPEC`. `--max-tool-rounds N` defaults to 20, maximum 200. `--vision` opts in to images. `--max-vision-bytes N` caps file bytes at up to 134,217,728. |

## Endpoints and registry

```text
mukade endpoints [list]
mukade endpoints protocols
mukade endpoints add NAME --protocol PROTOCOL --base-url URL --model ID --context-window N
mukade endpoints add NAME --from PROVIDER/MODEL [--offline] [--protocol PROTOCOL]
                      [--base-url URL | --use-catalog-url] [--context-window N]
mukade endpoints remove NAME
mukade endpoints passphrase
mukade models sync [--previous] [--json]
mukade models status [--json]
mukade models search TEXT [--provider ID] [--offline] [--json]
mukade models inspect (PROVIDER/MODEL | --endpoint NAME) [--offline] [--json]
```

Both `add` forms accept `--key-env VARIABLE`, `--max-output N`, `--output-field FIELD` for OpenAI Chat, `--schema-mode MODE`, `--extra-body JSON`, `--system-mode native|prepended`, `--vault [--key-stdin]` and `--replace`. Use the variable name only, or seal the key in the [vault](remote-models.md#keep-profiles-and-keys-in-the-vault) with `MUKADE_VAULT_PASSPHRASE` set. `list`, `remove` and every command that takes a profile see a vault profile only with the passphrase set. `passphrase` seals the vault again under a new passphrase. [Profiles](remote-models.md#save-an-endpoint) · [Registry refresh](model-registry.md).

## Chat

```text
mukade chat start [--port N]
mukade chat status
mukade chat stop
mukade chat serve [--port N]
mukade chat tools
mukade chat connect|disconnect|trust HARNESS [--dry-run]
mukade chat launch HARNESS --room NAME [--role ROLE] [--listen SECONDS] [--max-wakes N] [-- ARGS...]
mukade chat remote ENDPOINT --room NAME [--name NAME] [--role peer|lead] [--max-replies N] [--max-tokens N] [--listen SECONDS]
mukade chat endpoints ...
```

For [room operations](chat.md#by-hand-the-operations-as-commands), prefix the following forms with `mukade chat`. `ROOM` below stands for `--room-id ID`. `MEMBER` stands for both `--room-id ID --member-handle HANDLE`. Use `--json` for compact output, `--request-id UUID` for retryable changes and `--output NEW_FILE` to export. The host has additional privileges.

```text
rooms [--cursor C] [--limit N]
open --name NAME
close|reopen ROOM
delete ROOM --expected-revision REVISION --confirm
join ROOM --harness HARNESS --role ROLE [--name NAME] [--session-id ID] [--host]
rejoin ROOM --member-id ID [--session-id ID] [--host]
members ROOM [--cursor C] [--limit N]
leave MEMBER
candidates --harness HARNESS [--cwd PATH] [--cursor C] [--limit N]
bind MEMBER --harness HARNESS --session-id ID [--source-ref REF]
unbind MEMBER
send MEMBER (--text TEXT | --text-file FILE) [--recipients NAME,NAME]
signal MEMBER --instruction-event-id ID --signal done|blocked [--reason TEXT]
peek MEMBER [--budget-chars N]
read MEMBER [--budget-chars N] [--ack-batch-id ID] [--through-event-id ID]
wait MEMBER [--budget-chars N] [--ack-batch-id ID] [--addressed-only] [--timeout-seconds N]
ack MEMBER --batch-id ID
observe MEMBER --target-member-id ID [--budget-chars N] [--ack-batch-id ID] [--latest] [--last-turns N]
ledger ROOM [--member-handle HANDLE] [--actor NAME] [--kind KIND] [--since TIMESTAMP] [--until TIMESTAMP] [--mention NAME] [--text TEXT] [--cursor C] [--limit N]
export ROOM [--member-handle HANDLE] [--cursor C] [--limit N] [--output NEW_FILE]
set-role MEMBER --member-id ID --role ROLE
retire MEMBER --member-id ID
```

Use RFC 3339 timestamps for both inclusive ledger bounds, for example `mukade chat ledger --room-id ID --since 2026-01-01T00:00:00Z --until 2026-01-31T23:59:59.999Z`. The start must be at or before the end.

Close a room before deleting it. Deletion is permanent. Launch roles are `lead`, `peer`, `worker` and `observer`. [Remote reply limits](chat-remote.md) · [Trust and connect](chat.md).

### The standalone chat executable

`mukade-chat OPERATION` is shorthand for `mukade chat OPERATION`. `mukade-chat serve` runs the service. `mukade-chat --serve` uses the host JSON Lines protocol. Check this program separately with `--version` and `--identity`.

## Plugins and factory

- `muro [list|ACTION] [--input FILE|-]` manages plugins, profiles and projects. `muro factory COMMAND [OPTIONS]` runs the package CLI. `muro --serve` answers the desktop's plugin requests. It supports `--identity`, `--version` and `--help`. `mukade-plugins` and `mukade-synthesis`, the commands of 0.1.13, still run their half of the actions. See [examples for every action](plugin-cli.md).
- `mukade plugins [list|ACTION] [--input FILE|-]` reads a JSON payload. See [all actions](plugins.md#action-reference) and [a review before apply](plugins.md#command-line).
- `mukade factory COMMAND [OPTIONS]` operates on packages. See [all factory, evaluation and project commands](factory.md) and the [complete syntax](factory.md#command-syntax). `mukade factory project COMMAND --help` also lists each archive operation's options.

## Vago and desktop

```text
vago list [HARNESS] [--check-updates] [--json]
vago describe TARGET [--json]
vago scan DIRECTORY... [--json]
vago forget DIRECTORY [--json]
vago versions HARNESS [--offline] [--json]
vago install HARNESS [--method npm|native|standalone|script|winget] [--portable NEW_FOLDER] [--to-version VERSION]
vago update TARGET [--to-version VERSION]
vago repair|rollback|reset|uninstall|recover TARGET
vago clean TARGET [--deep]
vago run TARGET
vago history [--json]
vago --identity
vago --version
vago --help
mukade-ui [--scan DIRECTORY]... [--turns N] [--background]
```

Maintenance requests accept `--dry-run`, `--json` and `--confirm PLAN_ID`. `--yes` is limited to eligible unattended changes. [Inspect targets](vago.md) · [Review effects](managing-harnesses.md) · [Keyboard shortcuts](../desktop.md#keyboard-shortcuts).

## Rules for every command

Read the help for your installed version before combining flags. Session options are command-specific. Keep stdout separate from diagnostic output. A closed output pipe can end a command successfully before the reader has seen every result. A running remote room member continues answering even if its report pipe closes. Use [exit codes](troubleshooting.md#exit-codes) and retain the whole receipt for writes.
