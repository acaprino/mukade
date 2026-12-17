# Stores, executables and files

Read this page to tell mukade where each harness keeps its sessions and where its program is: a
standard installation, a store in a folder of its own, a portable installation, a harness that is
not on `PATH`. It also lists every file mukade writes, and where.

## Examples

```powershell
# Name the stores (this terminal only): list, dump and hop need them, even for a standard installation
$env:CLAUDE_CONFIG_DIR = "$env:USERPROFILE\.claude"
$env:CODEX_HOME = "$env:USERPROFILE\.codex"

# Which executable and which store mukade finds for each harness, and where each one came from
mukade harnesses

# A store kept in a folder of its own: the harness is inferred from what the folder holds
mukade list --root 'D:\backup\claude-config'

# OpenCode: a folder given as --root means the opencode.db inside it
mukade list opencode --root "$env:USERPROFILE\.local\share\opencode"

# A harness that is not on PATH: name its executable for one command...
mukade hop claude_code YOUR_CLAUDE_SESSION_ID codex --codex-exe 'D:\Apps\Codex\codex.exe' --cwd 'C:\work\my-project'
# ...or for every command of this terminal
$env:MUKADE_CODEX_EXE = 'D:\Apps\Codex\codex.exe'

# Hop into a portable installation: its own store, written by the executable kept beside it
mukade hop claude_code YOUR_CLAUDE_SESSION_ID opencode --dest-root 'D:\Apps\JanuraCode' --cwd 'C:\work\my-project'

# Keep mukade's own files in another folder (an absolute path), and keep no hop registry
$env:MUKADE_DATA_DIR = 'C:\mukade-data'
$env:MUKADE_REGISTRY = 'off'
```

On macOS or Linux the store lines read:

```sh
export CLAUDE_CONFIG_DIR="$HOME/.claude"
export CODEX_HOME="$HOME/.codex"
mukade list opencode --root "${XDG_DATA_HOME:-$HOME/.local/share}/opencode"
```

## Stores and executables

Every harness has a variable that names its store, and a flag and a variable that name its
executable:

| Harness | CLI name | Store/config variable | Executable flag | Executable environment variable |
|---|---|---|---|---|
| [Claude Code](harnesses/claude-code.md) | `claude_code` | `CLAUDE_CONFIG_DIR` | `--claude-exe` | `MUKADE_CLAUDE_EXE` |
| [Codex CLI](harnesses/codex.md) | `codex` | `CODEX_HOME` | `--codex-exe` | `MUKADE_CODEX_EXE` |
| [OpenCode](harnesses/opencode.md) | `opencode` | `OPENCODE_DB` (database file), plus its applicable `XDG_*` settings | `--opencode-exe` | `MUKADE_OPENCODE_EXE` |
| [Pi](harnesses/pi.md) | `pi` | `PI_CODING_AGENT_DIR` | `--pi-exe` | `MUKADE_PI_EXE` |
| [Hermes Agent](harnesses/hermes-agent.md) | `hermes` | `HERMES_HOME` (the folder holding `state.db`) | `--hermes-exe` | `MUKADE_HERMES_EXE` |
| [DeepSeek Harness](harnesses/deepseek-harness.md) | `deepseek_harness` | `DSH_HOME` (the folder holding `sessions/`) | `--dsh-exe` | `MUKADE_DSH_EXE` |
| [Antigravity CLI](harnesses/antigravity.md) | `antigravity` | `MUKADE_AGY_HOME`, mukade's own (the folder holding `conversations/`; agy has no variable) | `--agy-exe` | `MUKADE_AGY_EXE` |
| [Antigravity IDE](harnesses/antigravity-ide.md) | `antigravity_ide` | `MUKADE_AGY_IDE_HOME`, mukade's own (the folder holding `conversations/`; the IDE has no variable) | — | `MUKADE_AGY_IDE_EXE` |
| [VS Code Copilot](harnesses/vscode-copilot.md) | `vscode_copilot` | `MUKADE_VSCODE_COPILOT_HOME`, mukade's own (VS Code's `User` folder, holding `workspaceStorage/` and `globalStorage/`) | — | `MUKADE_VSCODE_EXE` |

The executable variables for Antigravity IDE and VS Code Copilot control which version
`mukade harnesses` reports.

### Stores

**Name every store.** Claude Code, Codex, Pi, Hermes, DeepSeek Harness, Antigravity CLI,
Antigravity IDE and VS Code Copilot require an explicit root, even for standard installations (an
empty variable is no root). Without one the command is refused
(exit 2) and names the variable: `not found: CLAUDE_CONFIG_DIR is not set: no Claude Code store to list`
(`list`, which then names the default store `mukade harnesses` reads, if the catalog has one:
``… (the default store, which `mukade harnesses` reads, is <path>: set CLAUDE_CONFIG_DIR to it, or pass --root)``),
`… store to read` (`overview`, `work`, `handoff`, `dump`, a hop's source),
`not found: CLAUDE_CONFIG_DIR is not set: nowhere to write the Claude Code session` (a hop's or a
write's destination).

For a standard installation, set the variable to the location its harness uses, from
[`catalog/harnesses.json`](../../catalog/harnesses.json). `mukade harnesses` looks there when the
variable is not set, and shows the store as `default`. The commands that read or write sessions do
not; only the OpenCode processes mukade starts fall back to OpenCode's own configured store (next
point).

| Harness | Windows | macOS and Linux |
|---|---|---|
| Claude Code | `%USERPROFILE%\.claude` | `~/.claude` |
| Codex CLI | `%USERPROFILE%\.codex` | `~/.codex` |
| OpenCode | `%USERPROFILE%\.local\share\opencode\opencode.db` (`%XDG_DATA_HOME%\opencode\opencode.db` when that variable is set) | `~/.local/share/opencode/opencode.db` (`$XDG_DATA_HOME/opencode/opencode.db`) |
| Pi | `%USERPROFILE%\.pi\agent` | `~/.pi/agent` |
| Hermes Agent | `%LOCALAPPDATA%\hermes` | `~/.hermes` |
| DeepSeek Harness | `%USERPROFILE%\.dsh` | `~/.dsh` |
| Antigravity CLI | `%USERPROFILE%\.gemini\antigravity-cli` | `~/.gemini/antigravity-cli` |
| Antigravity IDE | `%USERPROFILE%\.gemini\antigravity` | `~/.gemini/antigravity` |
| VS Code Copilot | `%APPDATA%\Code\User` | macOS `~/Library/Application Support/Code/User`; Linux `~/.config/Code/User` (`$XDG_CONFIG_HOME/Code/User`) |

- **OpenCode.** `list`, `overview`, `work` and `handoff` need an explicit `OPENCODE_DB` or `--root`;
  without one they refuse (exit 2) with `not found: OPENCODE_DB is not set: no OpenCode store to list`
  (`list`; the others say `store to read`). The OpenCode processes mukade starts
  (`session export`, the import, a resume) get `OPENCODE_DB` when it is set, and otherwise run with
  the variable removed, against OpenCode's own configured store: supply the database and the
  environment when isolation matters.
- **`--root`** changes the selected harness's store for `list`, `overview`, `work`, `handoff`,
  `dump` or `write`. For `hop` and `document` it applies to the **source**, also when both ends of a
  hop use the same harness; the destination is its variable, or
  [`--dest-root`](#--dest-root-a-hop-into-a-named-installation). Another command refuses it (exit 1).
- For OpenCode, an existing directory passed as `--root` means its `opencode.db`; a file path is
  used as-is.
- **A store, or a folder that holds one installation.** `--root` and `--dest-root` take either. A
  path that is not a store is scanned as [`mukade scan`](finding-sessions.md#mukade-scan) would, and
  must hold exactly one installation (of the harness named, when one is). Several are refused
  (exit 1) with the list of their stores:

  ```text
  D:\stores holds more than one harness installation: state the harness, or pass one of these stores as --root:
    claude_code D:\stores\claude
    codex D:\stores\codex
  ```

  A path that holds nothing is still used as the store of a named harness: a destination store can
  be empty.
- **Without a harness name**, `--root` infers it from the directory's own layout when exactly one
  harness is recognized, or from the only installation below it
  ([`mukade detect`](finding-sessions.md#mukade-detect) shows the evidence). When it recognizes
  none, it is refused (exit 1): `no harness store recognized in <dir>: state the harness explicitly`.

### Executables

1. An override points to the **launcher or executable**, not its installation directory.
2. Resolution order: the `--<harness>-exe` flag, then `MUKADE_*_EXE`, then `PATH` (`.cmd` launchers
   included), then the platform locations in [`catalog/harnesses.json`](../../catalog/harnesses.json),
   then the bare command name. [`mukade harnesses`](finding-sessions.md#mukade-harnesses) shows which
   one it resolves, and from where. It takes no `--<harness>-exe` flag (exit 1:
   `--claude-exe is supported only by hop, write, document, handoff and dump, where they start that harness (dump only to summarize); harnesses takes no options but --json`):
   it shows what the variable, `PATH` or the catalog gives.
3. A command takes the flag only for a harness it starts: the destination of `hop`, `write`,
   `document` and `handoff`, and the source of `dump` and `hop` with `--compaction summary` or
   `--intent`. Any other is refused (exit 1, `--pi-exe is not used here: this hop starts only codex`;
   [Rules for every command](commands.md#rules-for-every-command)).
4. An explicitly configured executable is also put into the returned resume command.
5. OpenCode as the **source**: its export reader uses `MUKADE_OPENCODE_EXE` or the default
   resolution, never the `--opencode-exe` flag. The flag names OpenCode as a destination, or the
   OpenCode that writes a `--compaction summary` of an OpenCode source; for a plain read of one it is
   refused, and the message says what is used: `(an OpenCode session is read with the opencode MUKADE_OPENCODE_EXE names, else the one on PATH)`.

### `--dest-root`: a hop into a named installation

The installation's executable — the launcher of a Vago portable folder (`vago-portable.json`), or
the executable [`scan`](finding-sessions.md#mukade-scan) reports beside the store — writes the
session and appears in the resume command. It wins over `MUKADE_*_EXE` and `PATH`; only an explicit
`--<harness>-exe` wins over it. Into a portable JanuraCode:

```powershell
mukade hop claude_code YOUR_CLAUDE_SESSION_ID opencode --dest-root 'D:\Apps\JanuraCode' --cwd 'C:\work\my-project'
```

- **Model and provider.** The destination's model and provider come from the installation's own
  configuration when it keeps one beside its store: an OpenCode database in an XDG data layout
  (`<root>\share\opencode\opencode.db`) is configured by `<root>\config\opencode\opencode.json`, a
  Codex home by its `config.toml`. When that file exists it alone answers; otherwise
  `OPENCODE_CONFIG` and `XDG_CONFIG_HOME` apply. `--model-provider` and `--model` win over both.
- **The first hop into a database.** A database with no session for the source's folder yet cannot
  name its project: pass `--project-id` for that first hop.
- **The import's environment.** Only `OPENCODE_DB` is set for the import itself, as for any OpenCode
  destination: the engine runs with the `XDG_*` configuration of the shell that runs mukade.

### Resume

- A `--resume-prompt` runs the destination with its store variable set to the root the session was
  written to, from the destination's working directory (`--cwd`, or the source's recorded one,
  which must exist on this machine). Antigravity CLI has no such variable: agy works in its own
  store ([Antigravity CLI](harnesses/antigravity.md)).
- A resume command you run later by hand does not inherit that: set the destination's variable in
  that shell first (for OpenCode also `XDG_*` and `OPENCODE_CONFIG` where needed: a database path
  alone does not isolate completely).
- Refused before anything is written (exit 2):
  - a resume prompt that starts with `-`, which every harness CLI would read as an option
    (`a resume prompt that starts with '-' would be read as an option by the destination`);
  - one with line breaks when the destination's executable is a `.cmd` launcher, which cannot take
    them.

### Deadlines

Every harness process mukade starts, except the desktop app's resume in a terminal, runs with a
deadline. One that outlives it is stopped **with everything it started** (an MCP server, a shell):
on Windows with `taskkill /T`, elsewhere by a walk of the process tree (`src/exe.rs` `kill_tree()`).

- A detached daemon is not found.
- A timeout too large for the clock sets no deadline.
- On Linux a harness process is also sent `SIGTERM` when the mukade that started it ends, so it
  does not outlive a mukade that was killed outright.

## Where its files go

On first start mukade copies the editable intent prompts to `intent-prompts` beside the executable
(an existing file is never replaced). Its other files go to `mukade-data` beside the executable,
made the first time something is written to it. `MUKADE_DATA_DIR` can select a different
**absolute** data folder for a host. An invalid override (empty or relative) is refused (exit 1,
`MUKADE_DATA_DIR must be absolute`) rather than redirected; a `chat` command refuses it as it
refuses any data folder (`data_folder_refused: MUKADE_DATA_DIR must be absolute`, exit 2).

| file | what for |
|---|---|
| `intent-prompts/*.md` | the editable summary prompts: `generic.md` is the default, every other file stem is an `--intent` name ([`mukade intents`](what-travels.md#mukade-intents)); copied on first start and never overwritten. A host may set an absolute `MUKADE_INTENT_DIR` to keep them elsewhere |
| `handoff-prompts/continue.md` | the editable template of the [handoff](work-and-handoff.md#mukade-handoff) note: written beside the executable the first time a handoff needs it, from the built-in default, and never overwritten |
| `mukade-data/handoffs/<harness>-<id>-<time>-<tag>.md` | the note a [handoff](work-and-handoff.md#mukade-handoff) wrote for that session, one file for each handoff |
| `mukade-data/cache/probes.json` | versions and OpenCode project IDs learned from harness binaries, keyed by the binary's path, size and modification time, so the next hop does not ask again; past 256 entries it starts over |
| `mukade-data/cache/claude-list-4-<hash>.json` | what `list claude_code` read from each session file (ID, title, cwd, time, why a read would refuse it), keyed by path, size and modification time, so only changed files are read next time; one per Claude Code `projects/` folder, rewritten whole; a file modified in the last 2 seconds is never kept in it. `list claude_code --children` keeps the same for the subagent transcripts (`claude-subagents-4-<hash>.json`) and their `meta.json` files (`claude-subagent-meta-1-<hash>.json`); `list deepseek_harness` keeps its own (`dsh-list-<hash>.json`) |
| `mukade-data/models/registry.db` and `models/sync.lock` | the private [models.dev registry](model-registry.md) and its writer lock. `MUKADE_MODELS_SYNC` controls automatic refresh. `MUKADE_MODELS_URL` selects a trusted mirror. `MUKADE_REGISTRY` controls only the hop registry |
| `mukade-data/registry/<harness>/source-<hash>.json` | the [hop registry](moving-sessions.md#the-hop-registry): each session written from that source session, where, and a fingerprint and the record ids of each block; at most 32 per source session; a `.lock` file of the same name beside it; `MUKADE_REGISTRY=off` keeps nothing |
| `mukade-data/tmp/mukade-import-*.json` | the document `opencode session import` needs as a file; private, and removed when the import ends, even when it fails |
| `mukade-data/tmp/mukade-hermes-*.jsonl` | the session `hermes sessions import` reads, as a file; private, and removed when the import ends, even when it fails |
| `mukade-data/tmp/summary-*/` | one folder per `--compaction summary` run: the file Codex writes its summary to, the session Pi forks; removed when the run ends, even when it fails |
| `mukade-data/tmp/mukade-resume-<uuid>.command` | macOS only: the script Terminal runs for the desktop app's resume in a terminal; it removes itself when Terminal runs it, and the next resume removes one over an hour old |
| `mukade-data/tmp/ask-*/` | one folder per [`mukade ask`](ask-and-models.md#mukade-ask): the file Codex writes its answer to, DeepSeek Harness's model patch, the session Pi forks for an ephemeral continuation; removed when the run ends, even when it fails |
| `.mukade-*.tmp` | beside the session being written, in the destination's store: the session as it is written, renamed into place when complete |
| `mukade-data/bus/` | the [local chat](chat.md#the-data-folder): its rooms and messages, the service's credential and `host-credential`, the launch adapters' state (`adapters`) and the backups `chat connect` keeps of the files it changes (`backups`) |
| `mukade-data/endpoints.json` | the [endpoint profiles](chat-remote.md#endpoint-profiles) of `mukade chat endpoints add`: protocol, base URL, model, the *name* of the key's variable, window and output limit; private, written whole. No key |
| `mukade-data/manifests/<harness>-<id>.json` | the manifest of each hop the [desktop app](../desktop.md) makes through [`mukade serve`](automation.md#mukade-serve) |
| `mukade-data/exports/<harness>-<id>.json` | a session's interchange document, when the desktop app exports one through `mukade serve` without naming a file |
| `mukade-data/portables.json` | the portable copies [`vago scan`](vago.md) registered (and the desktop app's **Scan folder**), until `vago forget` takes them out; `VAGO_PORTABLES_FILE` names another file. The list an earlier `vago` kept in the user profile is carried over into it once, and left in place |

Legacy `mukade-data/sandboxes.json` entries from earlier releases are no longer created or edited by
mukade; the desktop app migrates their existing folders once into its kept scan folders so they stay
listed until Vago adopts them (`vago scan <mukade-data>`).

- Nothing of mukade's own is written to the user profile, the application-data folders, the
  Windows registry or the system's temporary folder. `vago` only reads the list of portable copies an
  earlier release kept there, once, to carry it over.
- A temporary file a **killed** run left behind is removed by a later run once it is an hour old; a
  summary or ask folder, once it is an hour old and its process is gone.
- Yours stay yours: the sessions written into the harnesses' stores, what `--output` and
  `--manifest` ask for, and the harness configuration that [chat](chat.md#ways-into-a-room) changes
  when you ask it to: `chat connect` edits a harness's own configuration file, `chat trust codex`
  has Codex record its trust in its own `config.toml`, and `chat launch antigravity` adds a
  `mukade` entry to the project's `.agents/hooks.json`.
- To remove mukade, delete its folder. Harnesses are separate ([Stores and executables](#stores-and-executables)).

### When the data folder cannot be written

mukade looks for no other place:

- the cache is not kept: every hop asks the harness (slower, but it works);
- a hop to OpenCode or Hermes, a `--compaction summary` and a `mukade ask` stop with an error that
  names the folder, before anything is written (`mukade could not create its temporary directory …`,
  exit 4);
- on macOS, the desktop app's resume in a terminal fails with the same message, or with
  `mukade cannot determine its data directory: MUKADE_DATA_DIR must be absolute`: it writes its
  script nowhere else;
- the hop registry is not updated: a warning on stderr and `manifest.registry.error`, never a failed
  hop;
- in the desktop app, a hop or an import ends with the warning `the manifest was not saved: …` in
  its receipt (and the registry's, `the hop registry was not updated: …`), the session written.

Set `MUKADE_DATA_DIR` to an absolute writable folder, or run the executable from a writable
location.

### What it looks like

The executable copied alone into an empty folder, then two hops to Claude Code whose launcher
answers `--version`:

```text
1st hop   probe destination version   70.8 ms   total  78.6 ms
2nd hop   probe destination version    0.3 ms   total   9.4 ms     (answered from the cache)
probes.json: {"version|<dir>/claude.cmd|20|1793205746861450700":"2.9.9"}
```

Afterwards the folder holds `mukade.exe`, `intent-prompts\` and `mukade-data\cache\probes.json`,
and, with the hop registry on (the default), the record of the source session under
`mukade-data\registry\<source harness>\`.

A hop that has nothing to ask adds only its registry record under `mukade-data` (none with
`MUKADE_REGISTRY=off`). A test asserts that the sandbox around the real binary (its temporary,
home and application-data folders) stays empty ([`tests/portable.rs`](../../tests/portable.rs)).

## Mukade's own variables

The `MUKADE_*_EXE` variables, and the store variables mukade keeps for Antigravity CLI, Antigravity
IDE and VS Code Copilot, are in [the table above](#stores-and-executables). The others:

| variable | what it does | where it is explained |
|---|---|---|
| `MUKADE_DATA_DIR` | an absolute folder for every file mukade keeps, instead of `mukade-data` beside the executable | [Where its files go](#where-its-files-go), [chat's data folder](chat.md#the-data-folder) |
| `MUKADE_INTENT_DIR` | an absolute folder for the summary prompts, instead of `intent-prompts` beside the executable | [Choose what the summary emphasizes](what-travels.md#choose-what-the-summary-emphasizes) |
| `MUKADE_REGISTRY` | `off` (or `0`, `false`) keeps no hop registry | [The hop registry](moving-sessions.md#the-hop-registry) |
| `MUKADE_WORKSPACE_ROOTS`, `MUKADE_SYNC_ROOTS` | folders (separated as in `PATH`) where chat refuses a data folder | [chat's data folder](chat.md#the-data-folder) |

## See also

- [Finding and reading sessions](finding-sessions.md): `harnesses`, `scan` and `detect` show the stores and executables mukade finds.
- [Moving a session](moving-sessions.md): `hop` and `write`, and the hop registry.
- [Harnesses](harnesses/README.md): each harness on its own page, with its store and executable.
- [Automation and hosts](automation.md): `mukade serve` and the options a host uses.
- [Local chat](chat.md): the data folder chat needs.
- [Exit codes and troubleshooting](troubleshooting.md): a store that is not found, an executable that does not run.
- [Technical harness pages](../harnesses/): install, store layout and configuration of each harness.
