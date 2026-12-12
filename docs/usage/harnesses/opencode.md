# OpenCode

The open-source coding agent made by Anomaly, which keeps its sessions in a SQLite database. Mukade
reads that database and runs OpenCode's own export and import, but never writes the database itself.
This page is for a person who uses OpenCode with mukade; install, store and how mukade reads and
writes it are on the [technical page](../../harnesses/opencode.md).

## At a glance

| | |
|---|---|
| CLI name | `opencode` |
| Source, destination | both |
| Store | `OPENCODE_DB`, the database file, plus the `XDG_*` variables your installation uses. `--root` selects another database or a directory containing `opencode.db`. Without a selection, native exports and ordinary imports use OpenCode's configured store. `list`, `overview`, `work` and `handoff` require a selected database (exit 2). The inventory command falls back to `%USERPROFILE%\.local\share\opencode\opencode.db` on Windows or `~/.local/share/opencode/opencode.db` on macOS and Linux, with `$XDG_DATA_HOME/opencode/opencode.db` taking precedence |
| Configuration | `~/.config/opencode` (`$XDG_CONFIG_HOME/opencode`), or the file `OPENCODE_CONFIG` names; for a store in an XDG data layout, the configuration beside it |
| Executable | as a destination: `--opencode-exe <path>`, else `MUKADE_OPENCODE_EXE`, else `opencode` on `PATH`, else `%APPDATA%\npm\node_modules\@opencode\cli\bin\opencode.exe`, `%APPDATA%\npm\opencode.cmd` or `%USERPROFILE%\.opencode\bin\opencode.exe` (Windows), `~/.opencode/bin/opencode`, else the bare name `opencode`. As a source, the same without the flag ([A custom OpenCode source](#a-custom-opencode-source)) |
| Read by | `list` and `overview`: the database. `dump` and `hop`: `opencode session export <id> --standalone` |
| Written by | `opencode session import --standalone` of an interchange document mukade writes; it needs a project ID, a provider and a model ([A custom OpenCode destination](#a-custom-opencode-destination)) |
| Session id | `ses_…`. To import with `--dest-id` or `--metadata-file`, select a persistent database with `OPENCODE_DB`, `hop --dest-root` or `write --root`. A missing selection, `:memory:` or an existing ID is refused before import (exit 2). An import that runs but cannot be confirmed exits 5. OpenCode allocates the file, so `--dest-path` is refused (exit 2) |
| Destination only | `--dest-agent` (the primary agent) and `--metadata-file` (JSON session metadata) |
| Tool calls | translated; one with no OpenCode equivalent travels as text, counted. The shell OpenCode runs: [technical page](../../harnesses/opencode.md#how-mukade-writes-it) |
| Reasoning | a signature or an encrypted payload. OpenCode speaks whatever provider it is configured with, so without `--dest-protocol` every reasoning block toward it is dropped |
| Native compaction | ✅ `compaction` with `metadata.keepID` (`--compaction native`) |
| Resume | the receipt's `opencode run --standalone --session <id>`, with a prompt added; interactive, as mukade's desktop app opens it: `opencode mini --standalone --session <id>`. Run it from the project folder with `OPENCODE_DB`, the `XDG_*` variables and `OPENCODE_CONFIG` still set where your installation needs them |
| Subagents | `list --children` adds the child sessions; `hop --children` into OpenCode imports each with `info.parentID`, the parent first |
| Chat | `launch`: a server plugin (OpenCode 2) and the MCP entry in `OPENCODE_CONFIG_CONTENT`, for that run only, nothing to do first. `connect`: `~/.config/opencode/opencode.json` (`$XDG_CONFIG_HOME`), key `mcp.servers`. `trust`: not needed (`not_needed`) |
| Ask, models | `ask`: yes, through `opencode run --standalone --format json`. `models`: `opencode models --standalone` (`--offline`: `OPENCODE_DISABLE_MODELS_FETCH=1`) |
| Handoff | not a destination: refused (exit 2, `unsupported: opencode cannot be started with a first prompt yet …`) |

## Examples

```powershell
# Select the store: the database file
$env:OPENCODE_DB = "$HOME\.local\share\opencode\opencode.db"
# The sessions, archived ones included
mukade list opencode
# Another database named directly, without the archived sessions
mukade list opencode --root 'C:\path\to\opencode.db' --archived false
# One session's row, and the session as one harness-neutral document
mukade overview opencode YOUR_OPENCODE_SESSION_ID
mukade dump opencode YOUR_OPENCODE_SESSION_ID --output C:\work\session.json
# Out of OpenCode: continue it in Pi
$env:PI_CODING_AGENT_DIR = Join-Path $HOME '.pi\agent'
mukade hop opencode YOUR_OPENCODE_SESSION_ID pi --cwd 'C:\work\my-project'
# Into OpenCode: preview the import document (nothing is written), then hop
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
mukade document opencode claude_code YOUR_CLAUDE_SESSION_ID --cwd 'C:\work\my-project' --project-id YOUR_OPENCODE_PROJECT_ID --model-provider YOUR_PROVIDER --model YOUR_MODEL
mukade hop claude_code YOUR_CLAUDE_SESSION_ID opencode --cwd 'C:\work\my-project' --project-id YOUR_OPENCODE_PROJECT_ID --model-provider YOUR_PROVIDER --model YOUR_MODEL
# Resume what was written, from the project folder, OPENCODE_DB still set
Set-Location 'C:\work\my-project'
opencode run --standalone --session ses_RETURNED_ID 'where were we?'
# Start OpenCode already in a chat room
mukade chat launch opencode --room design --listen 300
# Continue a session with one question and keep nothing; list the models it can use
mukade ask opencode --session ses_1a2b --ephemeral "And the tests?"
mukade models opencode
```

## Notes

`list opencode` needs the database via `OPENCODE_DB` or `--root`, reads it without starting OpenCode,
and includes top-level archived sessions (`--archived false` leaves them out). Set the `XDG_*`
variables your installation uses in the shell as well, if applicable. Without a database `list`
refuses with `not found: OPENCODE_DB is not set: no OpenCode store to list` (exit 2). A database
file that does not exist lists nothing (exit 0), and `overview` of it answers
`not found: no opencode session with id "<id>"` (exit 2).

The OpenCode processes mukade starts (the export, the import, a resume) get `OPENCODE_DB` when it is
set, and otherwise run with the variable removed, against OpenCode's own configured store
([Stores](../configuration.md#stores)).

### A custom OpenCode destination

The database, configuration, XDG directories and executable must belong to the intended
installation; the project ID, provider and model must already be valid for it.

```powershell
$env:CLAUDE_CONFIG_DIR = 'D:\portable\claude\config'
$env:OPENCODE_DB = 'D:\portable\opencode\data\opencode.db'
$env:XDG_DATA_HOME = 'D:\portable\opencode\data'
$env:XDG_CONFIG_HOME = 'D:\portable\opencode\config'
$env:XDG_STATE_HOME = 'D:\portable\opencode\state'
$env:XDG_CACHE_HOME = 'D:\portable\opencode\cache'
$env:OPENCODE_CONFIG = 'D:\portable\opencode\config\opencode.json'
mukade hop claude_code YOUR_CLAUDE_SESSION_ID opencode --cwd 'C:\work\my-project' --opencode-exe 'D:\portable\opencode\opencode.exe' --project-id YOUR_OPENCODE_PROJECT_ID --model-provider YOUR_PROVIDER --model YOUR_MODEL
```

- OpenCode's import needs a project ID and a complete provider/model reference. Mukade can discover
  the project from OpenCode's existing sessions (asked of the store the session will be written to),
  and the provider and model from its configuration. Explicit values avoid relying on discovery and
  are faster ([Speed](../troubleshooting.md#speed)).
- When one is neither given nor found, nothing is imported and the error names the option. From
  `hop` (exit 4):
  ``write failed: OpenCode needs the destination's provider id (`--model-provider`): its interchange format refuses a model reference without one``,
  or `` write failed: OpenCode needs the destination's project id (`--project-id`): its interchange format refuses a document without `info.projectID` ``.
  From `document`, which writes nothing, the same message without `write failed:` (exit 1).
- A first hop into a database that has no session for the folder yet cannot discover the project:
  pass `--project-id` ([`--dest-root`](../configuration.md#--dest-root-a-hop-into-a-named-installation)).
- The receipt's `location` names the database the session was imported into (`OPENCODE_DB`), or
  says it went to OpenCode's configured store: use the returned ID with that store.
- An `opencode` that cannot be started at all (missing, not executable) writes nothing:
  `write failed: the OpenCode executable <exe> could not be started: <reason>` (exit 4), `<exe>`
  the path given or found, or `opencode` when none was found. An import that started and then
  failed, or that cannot be confirmed, is exit 5.

### A custom OpenCode source

Set `MUKADE_OPENCODE_EXE` ([Stores and executables](../configuration.md#stores-and-executables)): an
OpenCode source is read with the executable that variable, or the default resolution, finds.
`--opencode-exe` applies to OpenCode as a destination, or to the OpenCode that writes a
`--compaction summary` of the source; for a plain read of an OpenCode source it is refused
(exit 1), and the message names what is used:
`(an OpenCode session is read with the opencode MUKADE_OPENCODE_EXE names, else the one on PATH)`.

## OpenCode on the other pages

The rules shared by every harness stay on their topic pages. What they say about OpenCode:

- **Inventory.** `mukade harnesses` says `non-persistent (:memory:)` for an in-memory database.
  A database under a custom filename is `recognized` when its session table can be read, even
  when it is empty ([`mukade harnesses`](../finding-sessions.md#mukade-harnesses)).
- **Detection.** An `opencode.db` can be passed directly; Codex's `state_*.sqlite` is not OpenCode; for
  a nonstandard filename pass `opencode` and the file path ([`mukade detect`](../finding-sessions.md#mukade-detect)).
- **Portable copies.** A portable JanuraCode is an OpenCode installation: store
  `<app>\data\share\opencode\opencode.db`, executable `<app>\resources\opencode-cli\opencode.exe`
  ([`mukade scan`](../finding-sessions.md#mukade-scan)).
- **Unreadable rows.** A session in another `opencode*.db` beside the selected one, or one only in the
  legacy `session` table, which OpenCode cannot export ([The list output](../finding-sessions.md#the-list-output)).
- **Child sessions and archived ones** ([Subagent sessions](../finding-sessions.md#subagent-sessions),
  [Archived sessions](../finding-sessions.md#archived-sessions)).
- **Large sessions.** `dump --clip` and `dump --stream` work for OpenCode but read the session whole
  first ([A session of any size](../finding-sessions.md#a-session-of-any-size)).
- **The import document**, printed without writing anything
  ([`mukade document`](../moving-sessions.md#mukade-document)).
- **Ask and models.** A model is `provider/model`, an effort its `#variant`; `--ephemeral` deletes the
  session the run made (or its fork of the one continued), and one it leaves is exit 5 with the
  command that removes it; `--no-tools` runs an agent of mukade's
  with every tool denied (after `--` only `--title`, `--file`, the logs' options, `--thinking` and
  `--archived`; `--agent`, `--server` or `--auto` refused). It first reads OpenCode's configuration
  (`opencode debug config --standalone`, with the run's inline configuration) and refuses the run
  (exit 2) when a plugin would load (a file named `.js` too), when a provider the run may use, one
  of its models or a variant gives the request a body or has a setting mukade does not know to be
  harmless (OpenRouter's `plugins`, Alibaba's `enableSearch`), when a configuration file defines
  `mukade-no-tools`, or when
  `OPENCODE_MODELS_PATH` or `OPENCODE_MODELS_URL` is set. To continue a session, select the database holding its ID
  ([`mukade ask`](../ask-and-models.md#mukade-ask), [`mukade models`](../ask-and-models.md#mukade-models)).
- **Chat.** The launched instance runs its own private server (`--standalone`; `--server` is refused),
  joins with its first prompt, and gets the room's messages as a synthetic message
  ([Local chat](../chat.md)).
- **Compaction.** A summary by OpenCode's model runs a deny-all fork that is deleted afterwards, and
  says so when it could not be ([`summary`](../what-travels.md#summary-the-sources-own-model-writes-one));
  `native` writes the record above ([`native`](../what-travels.md#native-keep-everything-add-a-native-boundary)).
- **Interrupted turns.** The sign is an assistant row with no `finish`, or `finish: "aborted"`
  ([A session with interrupted turns](../what-travels.md#a-session-with-interrupted-turns)).
- **Branches and forks.** OpenCode keeps one conversation: every branch is left out; a fork is not
  linked yet ([rewound or branched](../what-travels.md#a-session-that-was-rewound-or-branched)).
- **Subagents.** A report is the `synthetic` message with `metadata.source: "subagent"`
  ([Subagents](../what-travels.md#subagents-and-what-they-reported)).
- **Shell calls and reasoning** ([Tool calls and reasoning](../what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when)).
- **Files.** The import document is written to `mukade-data/tmp/mukade-import-*.json` and removed;
  project IDs are cached in `mukade-data/cache/probes.json`; a data folder that cannot be written stops
  a hop to OpenCode before anything is written (exit 4) ([Where its files go](../configuration.md#where-its-files-go)).
- **Troubleshooting.** An uncertain import (exit 5), the temporary folder (exit 4)
  ([Troubleshooting](../troubleshooting.md#writing)).

## Not verified

From the [technical page's open points](../../harnesses/opencode.md#open-points), its versions, and
[Local chat](../chat.md):

- Versions: reader, writer and mukade's discovery of the project were verified end to end on 2.1.4.
  On 2.4.2 every harness's fixture was imported and read back, and OpenCode's fixture hopped out to
  the other five, with the project ID given and no model
  ([live runner, 2026-11-28](../../verification/2026-11-28-live-runner.md)). The releases between
  were not run end to end (2.2.5 only for a native compaction hop and the listing) **[U]**.
- The `connect` entry for OpenCode follows its documented format and has not been tried live **[U]**.
- The launch plugin follows the plugin API of OpenCode 2.2.7 and runs, under Node, against a real
  service in the test suite; a launched OpenCode 2.2.5 has joined, answered and woken while listening
  on Windows ([run 10](../../verification/2026-11-12-chat-live.md#run-10-a-launched-opencode-pi-and-claude-code-real-models-on-windows)),
  and a launched 2.4.2 joined its room against a mock model ([live runner](../../verification/2026-11-28-live-runner.md)),
  but 2.2.7 itself has not been run live **[U]**.
- Signed reasoning toward OpenCode's own `anthropic` provider, OpenAI encrypted reasoning through
  OpenRouter, and the replay of a kept `reasoningDetails` array to the provider **[U]**.
- The web access of a headless turn, and OpenCode's managed configuration (`%ProgramData%\opencode`),
  which mukade does not read **[U]**.

## See also

- [Harnesses](README.md): every harness side by side.
- [Moving a session](../moving-sessions.md): `hop`, `write`, `document` and the receipt.
- [Host and automation options](../automation.md#host-and-automation-options): `--dest-id`, `--dest-agent`, `--metadata-file`.
- [Stores, executables and files](../configuration.md): `OPENCODE_DB`, `XDG_*`, `--dest-root`, resume.
- [Technical page](../../harnesses/opencode.md): install, store, how mukade reads and writes it.
