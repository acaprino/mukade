# Harnesses

Mukade knows nine harnesses. This page sets them side by side: which ones it reads and writes, where
their stores are, which flags name a destination, and how a session is written into each. Read it to
compare harnesses or to use one kept in a folder of its own; each harness has its own page with
examples.

The technical page of each harness (install, store, compaction, tools, hooks) is in
[`docs/harnesses/`](../../harnesses/).

## Examples

```powershell
# Which harnesses are installed here, with their executables and stores
mukade harnesses
# One harness, as JSON for a program: executable, version, configuration folder, ask and models
mukade harnesses codex --json
# Every installation below a folder, portable and custom ones included
mukade scan 'D:\portable'
# A store named directly: the harness is inferred from the folder's layout
mukade list --root 'D:\portable\pi\agent'
# Out of a portable Pi (--root names the source store) into a portable Claude Code (its variable and executable)
$env:CLAUDE_CONFIG_DIR = 'D:\portable\claude\config'
mukade hop pi YOUR_PI_SESSION_ID claude_code --root 'D:\portable\pi\agent' --cwd 'C:\work\my-project' --claude-exe 'D:\portable\claude\bin\claude.exe'
```

## The nine harnesses

Every harness is a source: `list`, `overview`, `dump` and a hop out of it work for all nine. Seven
are destinations too. **Antigravity IDE and VS Code Copilot are sources only**: a `hop` or a `write`
into them is refused before anything is written (exit 2, `unsupported: <harness> is a source only:
mukade does not write its sessions`), and they cannot be resumed, handed off to, summarized by their
own model, asked or put in a chat room. Open their conversations in the program itself.

| harness | CLI name | source | destination | store variable |
|---|---|---|---|---|
| [Claude Code](claude-code.md) | `claude_code` | yes | yes | `CLAUDE_CONFIG_DIR` |
| [Codex CLI](codex.md) | `codex` | yes | yes | `CODEX_HOME` |
| [OpenCode](opencode.md) | `opencode` | yes | yes, through `opencode session import` | `OPENCODE_DB` plus `XDG_*` |
| [Pi](pi.md) | `pi` | yes | yes | `PI_CODING_AGENT_DIR` |
| [Hermes Agent](hermes-agent.md) | `hermes` | yes | yes, through `hermes sessions import` | `HERMES_HOME` |
| [DeepSeek Harness](deepseek-harness.md) | `deepseek_harness` | yes | yes | `DSH_HOME` |
| [Antigravity CLI](antigravity.md) | `antigravity` | yes | yes | `MUKADE_AGY_HOME` (mukade's own) |
| [Antigravity IDE](antigravity-ide.md) | `antigravity_ide` | yes | no: source only | `MUKADE_AGY_IDE_HOME` (mukade's own) |
| [VS Code Copilot](vscode-copilot.md) | `vscode_copilot` | yes | no: source only | `MUKADE_VSCODE_COPILOT_HOME` (mukade's own) |

## Where each store is by default

Only `mukade harnesses` falls back to these locations. Every other command needs the store
variable or `--root` (an empty variable is no root); OpenCode's `list` needs `OPENCODE_DB` or
`--root`, and its other commands, with `OPENCODE_DB` unset, use OpenCode's own configured store
([Stores and executables](../configuration.md#stores-and-executables)). The locations come from the
[harness catalog](../../reference/harness-catalog.md) ([`catalog/harnesses.json`](../../../catalog/harnesses.json)).

| harness | Windows | macOS and Linux |
|---|---|---|
| Claude Code | `%USERPROFILE%\.claude` | `~/.claude` |
| Codex CLI | `%USERPROFILE%\.codex` | `~/.codex` |
| OpenCode | `%USERPROFILE%\.local\share\opencode\opencode.db` | `~/.local/share/opencode/opencode.db` |
| Pi | `%USERPROFILE%\.pi\agent` | `~/.pi/agent` |
| Hermes Agent | `%LOCALAPPDATA%\hermes` | `~/.hermes` |
| DeepSeek Harness | `%USERPROFILE%\.dsh` | `~/.dsh` |
| Antigravity CLI | `%USERPROFILE%\.gemini\antigravity-cli` | `~/.gemini/antigravity-cli` |
| Antigravity IDE | `%USERPROFILE%\.gemini\antigravity` | `~/.gemini/antigravity` |
| VS Code Copilot | `%APPDATA%\Code\User` | macOS `~/Library/Application Support/Code/User`; Linux `~/.config/Code/User` |

OpenCode's database follows `XDG_DATA_HOME` when it is set (`$XDG_DATA_HOME/opencode/opencode.db`,
on Windows too), and VS Code's Linux folder follows `XDG_CONFIG_HOME`.

## What changes per harness

The examples of the other pages work for any pair of harnesses. What changes per harness:

| harness | store variable, resume | destination flags | also |
|---|---|---|---|
| Claude Code | `CLAUDE_CONFIG_DIR`, kept set for `resume` | `--claude-exe` | mukade sets up no install or authentication |
| Codex CLI | `CODEX_HOME`, kept set for `resume` | `--codex-exe`, `--dest-version` | `list` includes archived threads |
| OpenCode | `OPENCODE_DB` plus `XDG_*`, kept set for `resume` | `--opencode-exe`, `--project-id`, `--model-provider`, `--model` | reads a source with `opencode session export … --standalone`; imports with `--standalone` |
| Pi | `PI_CODING_AGENT_DIR`, kept set for `resume` | `--pi-exe` (a `.cmd` launcher works) | a separate agent directory does not prove every resource Pi reads is isolated |
| Hermes Agent | `HERMES_HOME`, set for the import and for `resume` | `--hermes-exe` | a destination only through `hermes sessions import`: tools travel as text, the id is Hermes's, the import takes about a minute |
| DeepSeek Harness | `DSH_HOME` | `--dsh-exe` (a `.cmd` launcher works) | the log is written by mukade; resume from the session's own folder |
| Antigravity CLI | `MUKADE_AGY_HOME`, set to agy's own `~/.gemini/antigravity-cli` | `--agy-exe`, `--dest-id` | tools travel as text; resume from the project folder ([technical page](../../harnesses/antigravity.md)) |
| Antigravity IDE | `MUKADE_AGY_IDE_HOME`, set to the IDE's own `~/.gemini/antigravity`; no resume | none: source only (`--antigravity-ide-exe` names the executable mukade resolves) | open its conversations in Antigravity IDE ([technical page](../../harnesses/antigravity-ide.md)) |
| VS Code Copilot | `MUKADE_VSCODE_COPILOT_HOME`, set to VS Code's `User` folder; no resume | none: source only (`--vscode-exe` names the `code` executable mukade resolves) | open its chats in VS Code ([technical page](../../harnesses/vscode-copilot.md)) |

The executable variables are `MUKADE_CLAUDE_EXE`, `MUKADE_CODEX_EXE`, `MUKADE_OPENCODE_EXE`,
`MUKADE_PI_EXE`, `MUKADE_HERMES_EXE`, `MUKADE_DSH_EXE`, `MUKADE_AGY_EXE`, `MUKADE_AGY_IDE_EXE` and
`MUKADE_VSCODE_EXE`; the order mukade resolves an executable in is on
[Stores and executables](../configuration.md#stores-and-executables).

## How each destination is written

| destination | written by | id | tools | native compaction | resume in the receipt |
|---|---|---|---|---|---|
| Claude Code | mukade, a JSONL file | UUID | translated | ✅ | `claude -p --resume <id>` |
| Codex CLI | mukade, a rollout file | UUID | translated (`exec_command` only) | ✅ | `codex exec resume <id>` |
| OpenCode | `opencode session import --standalone` of an interchange document | `ses_…` | translated | ✅ | `opencode run --standalone --session <id>` |
| Pi | mukade, a JSONL file | UUID | translated | ✅ | `pi -p --session <file>` |
| Hermes Agent | `hermes sessions import` of a Claude-shaped file | Hermes's own | text form only | ❌ refused | `hermes chat -Q --resume <id> -q` |
| DeepSeek Harness | mukade, a zstd log | `session-<uuid>` | translated (files, search, fetch, shell) | ❌ refused | `dsh --profile headless --session-id <id>` (add a task) |
| Antigravity CLI | mukade, a SQLite conversation | UUID | text form only | ❌ refused | `agy --conversation <id> --output-format json -p` (add a prompt) |

Antigravity IDE and VS Code Copilot are not destinations, so they have no row.

## A harness in its own folder

A harness kept in a folder of its own (`D:\portable\…`, a USB stick) needs its store variable and
`--<harness>-exe`. That concerns the **harness**: mukade itself needs only its executable.

As destination:

```powershell
$env:CLAUDE_CONFIG_DIR = 'D:\portable\claude\config'
$env:PI_CODING_AGENT_DIR = 'D:\portable\pi\agent'
mukade hop pi YOUR_PI_SESSION_ID claude_code --cwd 'C:\work\my-project' --claude-exe 'D:\portable\claude\bin\claude.exe'
```

- The executable you name is also the one in the receipt's `resume` command.
- `mukade scan <dir>` finds such an installation and the executable kept beside its store;
  `--dest-root <dir>` then names it as the destination, its executable included
  ([`mukade scan`](../finding-sessions.md#mukade-scan),
  [Stores and executables](../configuration.md#stores-and-executables)).

## See also

- [Using mukade](../README.md): every page of this guide, and "Pick your task".
- [Commands and options](../commands.md): the harness names and every option.
- [Finding and reading sessions](../finding-sessions.md): `harnesses`, `scan`, `detect`, `list`, `dump`.
- [Moving a session](../moving-sessions.md): `hop`, `write` and the receipt, for any pair.
- [Stores, executables and files](../configuration.md): store variables, executables, `--dest-root`, resume.
- [Technical harness pages](../../harnesses/): install, store, compaction, tools and hooks of each harness.
- [Harness catalog](../../reference/harness-catalog.md): the locations mukade looks in.
