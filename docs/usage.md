# Using mukade — command-line guide

Use this page to run `mukade` from a shell. Mukade moves a coding-agent session from one harness to
another — Claude Code, Codex CLI, OpenCode, Pi, Hermes Agent, DeepSeek Harness, Antigravity CLI — and the destination
continues it **as one of its own sessions**.

- The desktop app browses, reads, hops, exports, imports and resumes sessions in a window: [desktop
  guide](desktop.md).
- Paths, session IDs, project IDs, model and provider names in the examples are **illustrative**:
  use the values of your installation.
- Examples are Windows PowerShell. On macOS or Linux use `/` paths and `export NAME=value` instead
  of `$env:NAME = 'value'`; a POSIX block is shown where more than that differs.

## Pick your task

**Find**

| I want to… | Run |
|---|---|
| see which harnesses are installed, and their stores | [`mukade harnesses`](#mukade-harnesses) |
| find every installation below a folder, portable ones too | [`mukade scan <dir>`](#mukade-scan) |
| know which harness a folder belongs to | [`mukade detect <dir>`](#mukade-detect) |
| find a session ID | [`mukade list <harness>`](#mukade-list) |
| see one session's title, project and time without reading it | [`mukade overview <harness> <id>`](#mukade-overview) |
| see the git work a session left in its folder, whose text I cannot read | [`mukade work <harness> <id>`](#mukade-work) |
| read a session of any size | [`dump --clip` and `dump --stream`](#a-session-of-any-size) ([guide](reading-large-sessions.md)) |

**Move**

| I want to… | Run |
|---|---|
| continue a session in another harness | [`mukade hop <from> <id> <to>`](#mukade-hop) ([Quick start](#2-quick-start)) |
| try a hop without touching the real store | [`hop` into a scratch store](#rehearse-first) |
| prepare a note and the command that starts Claude Code or Codex CLI on the folder of a session I cannot read (`--run` starts it) | [`mukade handoff <harness> <id> <dest>`](#mukade-handoff) |
| move a session to another machine or person | [`dump` there, `write` here](#move-a-session-to-another-machine) |
| get OpenCode's import document, writing nothing | [`mukade document opencode …`](#mukade-document) |
| run mukade on a machine I do not own | [copy the executable](#1-get-it) |

**Ask**

| I want to… | Run |
|---|---|
| know which harnesses can be asked, and how their models are listed | [`mukade harnesses --json`](#mukade-harnesses---json) (`ask`, `models`) |
| list the models a harness can be asked to use | [`mukade models <harness>`](#mukade-models) |
| send a harness one prompt from a script, with a model, an effort or a session of my choice, and read its answer | [`mukade ask <harness> <prompt>`](#mukade-ask) |

**Shape and check**

| I want to… | Use |
|---|---|
| carry a long session in less space | [`--compaction`, `--intent`](#make-a-long-session-smaller) |
| leave out half-done turns | [`--interrupted drop`](#a-session-with-interrupted-turns) |
| carry every branch of a rewound or branched session | [`--all-branches`](#a-session-that-was-rewound-or-branched) |
| carry the subagent sessions with their parent | [`--children`](#carry-the-subagent-sessions) |
| know exactly what a hop lost | [the receipt, `--manifest`](#4-reading-the-receipt-and-the-manifest) |
| understand an error | [exit codes](#11-exit-codes), [troubleshooting](#12-troubleshooting) |

## 1. Get it

Mukade is one command-line executable: no installer, no configuration file.

1. Build it and copy it anywhere (a folder, a USB stick):

   ```powershell
   cargo build --release                            # target\release\mukade.exe (target/release/mukade on macOS/Linux)
   Copy-Item target\release\mukade.exe D:\tools\
   D:\tools\mukade.exe --help
   ```

2. Run it from a shell, by its path or from a folder on `PATH`. In the examples `mukade` stands for
   whichever you use.
3. Install and configure the harnesses separately: mukade moves sessions; it installs no harness
   and transfers no credentials.

- The Windows executable has the C runtime built in: no Visual C++ redistributable.
- Its own files (editable intent prompts, a cache) go beside it: [section 10](#10-where-its-files-go).
- `mukade help`, `-h` or `--help` prints the usage text; `mukade --identity` prints
  `{"name","version","commit","target"}` as JSON.

**A machine you do not own:** run `mukade.exe` from the stick; deleting its folder leaves nothing on
the machine ([section 10](#10-where-its-files-go)).

## 2. Quick start

Continue a Claude Code session in Pi.

1. See what is installed and where the stores are: `mukade harnesses`.
2. Know the **existing project directory** the session belongs to: `--cwd` names the destination's;
   without it mukade uses the source's recorded one, when present.
3. Point both harnesses at their stores:

   ```powershell
   $env:CLAUDE_CONFIG_DIR   = Join-Path $HOME '.claude'
   $env:PI_CODING_AGENT_DIR = Join-Path $HOME '.pi\agent'
   ```

4. Find the session ID, then hop:

   ```powershell
   mukade list claude_code
   mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project'
   ```

5. Read the one JSON receipt it prints: `id` (the new session), `resume` (how to open it),
   `manifest.losses` (what did not travel). See [section 4](#4-reading-the-receipt-and-the-manifest).
6. Open the new session with the receipt's `resume` command, from the project folder:

   ```powershell
   Set-Location 'C:\work\my-project'
   pi -p --session 'C:\Users\you\.pi\agent\sessions\--C--work-my-project--\2026-10-28T16-00-00-000Z_a7b29d83-….jsonl' 'where were we?'
   ```

Always true:

- The destination session is **new**; the source is never touched.
- The order is the harness's **native order**, never timestamps.
- **No loss is silent**: whatever was left behind or changed is a line in the receipt's manifest.
- Without `--resume-prompt` mukade only writes the session and gives you the command; with it, mukade
  *runs* the destination harness, which may make a model/API call.

## 3. Commands

| command | does | prints |
|---|---|---|
| `mukade harnesses` | inventory of the supported harnesses on this machine | text |
| `mukade harnesses [<harness>] --json` | the executable, version and configuration folder of each harness, or of one | JSON |
| `mukade scan <dir> [--depth <n>]` | every installation below a folder | JSON |
| `mukade detect <dir>` | which harness stores a folder holds | JSON |
| `mukade list <harness> [options]` | the sessions, one per line | JSON lines |
| `mukade overview <harness> <session-id>` | one session's listing row, from the two ends of its file | JSON |
| `mukade work <harness> <session-id> [--json]` | the git work in the folder of a session, read-only | text, or JSON |
| `mukade handoff <harness> <session-id> <dest-harness> [--run]` | a note on that work, and the command that starts a harness on it | text and a JSON array |
| `mukade intents` | the editable summary prompts | JSON |
| `mukade dump <harness> <session-id> [options]` | export a session as one harness-neutral document | JSON document |
| `mukade dump <harness> <session-id> --clip <bytes>` | the document of a session of any size, long strings cut | JSON document |
| `mukade dump <harness> <session-id> --stream` | every entry of a session in full, one per line | JSON lines |
| `mukade write <harness> <document.json> [options]` | import a document as a new session | receipt |
| `mukade hop <src-harness> <session-id> <dst-harness> [options]` | read the source and write the destination in one process | receipt |
| `mukade document opencode <src-harness> <session-id> [options]` | OpenCode's import document, nothing written | JSON |
| `mukade models [<harness>] [--json] [--offline]` | the models a harness can be asked to use, or every installed harness's | text, or JSON |
| `mukade ask <harness> [<prompt> \| -] [options] [-- <args>]` | one prompt to a harness's own program, headless, and its answer | text, or JSON |
| `mukade serve` | the desktop window's work, request by request, until its input ends | JSON lines |

- Harness names: `claude_code`, `codex`, `opencode`, `pi`, `hermes`, `deepseek_harness`, `antigravity`. Store variables per harness:
  [section 7](#7-stores-and-executables).
- With `--root` the harness may be left out of `list`, `dump` and a hop's source. `write` always
  needs it.
- Options go anywhere after the command. An option a command does not take is refused (exit 1).
- `--timing` works with every command: see [Speed](#9-speed).

**Which options each command takes**

| option | commands | what |
|---|---|---|
| `--root <dir>` | list, dump, write, hop (source) | the store to use, and to infer the harness from |
| `--dest-root <dir>` | hop | the destination's store or installation folder |
| `--cwd <dir>` | write, hop, document | the project the destination files the session under (a relative path is resolved against where the command runs) |
| `--from-file <path>` | dump, hop, document | read the source from a file instead of its store |
| `--archived <true\|false>` | list | include (default) or leave out archived sessions |
| `--depth <n>` | scan | folder levels to descend (default 8) |
| `--output <path>` | dump | write the document to this file (UTF-8) instead of stdout |
| `--json` | work | print the work as one JSON object |
| `--run` | handoff | run the command in the session's folder |
| `--manifest <path>` | write, hop | also save the manifest there |

**What travels** ([section 5](#5-choose-what-travels))

| option | commands | what |
|---|---|---|
| `--compaction <mode>` | dump, hop (`native`: document, hop) | `none` (default), `portable`, `summary`, `native` |
| `--intent <name>` | dump, hop | summary prompt `intent-prompts/<name>.md`; implies `--compaction summary` |
| `--keep-turns <n>`, `--summary-model <id>`, `--summary-timeout <s>` | dump, hop | with `summary` only ([summary](#summary-the-sources-own-model-writes-one)) |
| `--context-window <n>`, `--max-output-tokens <n>`, `--text-token-factor <f>` | document, hop | with `native` only |
| `--interrupted keep\|drop` | write, hop, document | whether the work of unfinished turns travels |
| `--all-branches` | dump, hop, document | every branch of a Claude Code or Pi tree, a Codex thread's redone pages and rolled-back turns |
| `--without-tools` | write, hop, document | omit historical tool calls and results |
| `--reasoning <mode>` | write, hop, document | `drop_foreign` (default), `as_text`, `drop` |
| `--dest-protocol <p>` | write, hop, document | `anthropic-messages`, `openai-responses`, `openai-chat` |
| `--dest-shell <s>` | write, hop, document | `bash`, `sh`, `zsh`, `dash`, `ksh`, `posix`, `powershell`, `pwsh` (any case, a path to one too), `none`; default: the shell the destination runs |
| `--tool-map <path>` | write, hop, document | explicit source-to-destination tool bindings |

**The destination** ([section 6](#6-host-and-automation-options), [section 7](#7-stores-and-executables))

| option | commands | what |
|---|---|---|
| `--dest-version <v>` | write, hop, document | the destination's own version stamp |
| `--model-provider <id>`, `--model <id>` | write, hop, document | the destination's provider and model |
| `--project-id <id>` | write, hop, document | the destination's project (OpenCode requires one) |
| `--dest-id <id>`, `--dest-path <path>` | write, hop, document | a reserved session ID; a reserved file (file-based destinations) |
| `--dest-agent <name>`, `--metadata-file <path>` | write, hop, document | OpenCode only: primary agent; JSON session metadata |
| `--expect-sha256 <hash>` | hop | refuse when the source's fingerprint changed |
| `--resume-prompt <text>` | write, hop | resume in the destination and keep its reply in the receipt |
| `--claude-exe`, `--codex-exe`, `--opencode-exe`, `--pi-exe`, `--hermes-exe`, `--dsh-exe <path>` | write, hop, document, dump (summary), handoff (the destination's) | the binary to spawn |

### `mukade harnesses`

Lists every supported harness with the executable and store mukade finds, its version, session and
fork counts, and the lineage each format records. It prints text for a person; a program reads
[`--json`](#mukade-harnesses---json).

1. Optional: set the store variables or `MUKADE_*_EXE` ([section 7](#7-stores-and-executables)) for
   non-default locations.
2. Run `mukade harnesses`.
3. Read one block per harness:

| line | says |
|---|---|
| `<harness> (<name>) - <status>` | the executable is `configured` (`MUKADE_*_EXE`), `installed` (`PATH` or the catalog location) or `not found` |
| `binary:` | the **one** resolved executable, not every copy on disk, and where it came from |
| `version:` | its answer to `--version`; `unknown` otherwise |
| `store:` | the store path, its variable, and `environment` or `default` |
| `config:` | the folder the harness keeps its settings, plugins and MCP servers in, its variable, and `environment` or `default`; `unknown` where the catalog has not established it |
| `status:` | the store's state (below) |
| `sessions:`, `forks:`, `lineage:`, `layout:` | counts, lineage support and file layout; unknown is shown as unknown, never guessed |

`status:` says why a store that is there but unreadable is not an empty one:

| state | meaning |
|---|---|
| `recognized` | the store holds files in that harness's own layout and mukade listed them |
| `recognized, read error: <reason>` | the layout is right but counting failed |
| `present, layout not recognized` | the path exists but no file matches that harness's layout. An explicit store variable skips this check and is read directly (failures show as a read error). `mukade detect <dir>` prints the evidence |
| `read error: <reason>` | the harness reader could not be opened at all |
| `not found` | no store at the default or the configured path |
| `non-persistent (:memory:)` | OpenCode's `OPENCODE_DB` points at an in-memory database |

- It reads store files without modifying them and asks a discovered executable for its version.
- It is the only command that falls back to default store locations: `list`, `dump`, `write` and
  `hop` keep their explicit-root behavior.
- The locations it consults are the [harness catalog](reference/harness-catalog.md)
  (`catalog/harnesses.json`), which ships inside the executable.

#### `mukade harnesses --json`

The form for a program, with one harness (`mukade harnesses claude_code --json`) or all of them. It
opens no store, so it has no counts. A version is asked for once per executable file and kept in the
cache ([section 10](#10-where-its-files-go)).

```json
{
  "schema": "mukade.harnesses/1",
  "harnesses": [
    {
      "harness": "claude_code",
      "name": "Claude Code",
      "executable": { "path": "C:\\Users\\you\\.local\\bin\\claude.EXE", "source": "path" },
      "version": "2.1.332",
      "config": { "path": "C:\\Users\\you\\.claude", "source": "default", "default": "C:\\Users\\you\\.claude" },
      "ask": true,
      "models": "catalog"
    }
  ]
}
```

| key | says |
|---|---|
| `schema` | `mukade.harnesses/1`; a change that breaks a reader changes the number, a new key does not |
| `executable` | the one resolved executable; `source` is `environment` (`MUKADE_*_EXE`), `path` or `catalog`. `null` when none was found |
| `version` | `null` when there is no executable or it does not answer |
| `config` | the configuration folder in use, `source` `environment` or `default`, and the `default` folder; `null` where the catalog has not established it |
| `ask` | whether [`mukade ask`](#mukade-ask) can send it a prompt (a harness with a headless run) |
| `models` | where [`mukade models`](#mukade-models) gets its models: `harness` (its own command), `catalog` (mukade's, for Claude Code), `null` (no list) |

#### Every command on `PATH`

To enumerate `PATH` matches yourself: `Get-Command claude,codex,opencode,pi,hermes,dsh -All -ErrorAction
SilentlyContinue | Select-Object Name,Source` (POSIX: `command -v <name>`). For package-managed
installs use `npm prefix -g`, `npm root -g` or `brew --prefix`, then run each binary's `--version`.
Custom stores and executables: [section 7](#7-stores-and-executables). Per-OS procedure and native
locations: [Finding existing installations](reference/harness-catalog.md#finding-existing-installations).

### `mukade scan`

Finds **every** installation below a folder, portable and custom ones included. It takes only
`--depth`.

1. Scan: `mukade scan D:\` or `mukade scan D:\Apps --depth 4`.
2. Read the JSON: `path`, `depth`, `visited`, `truncated`, and `installations`, one entry each with
   `harness`, `store` (as the harness's variable names it), `exe` (the executable kept beside the
   store; `null` when there is none, and the standard resolution then applies) and `evidence`.
3. Pass a found folder as `--root` (source) or `--dest-root` (destination):

```powershell
mukade scan 'D:\Apps'
mukade list --root 'D:\Apps\JanuraCode'
mukade hop claude_code YOUR_CLAUDE_SESSION_ID opencode --dest-root 'D:\Apps\JanuraCode' --cwd 'C:\work\my-project'
```

A portable JanuraCode copy is an OpenCode installation: store `<app>\data\share\opencode\opencode.db`,
executable `<app>\resources\opencode-cli\opencode.exe`.

How it walks:

- 8 folder levels by default.
- It never follows links or junctions; it skips `node_modules`, `.git` and `target`, and does not
  enter a store's own session folders.
- It reads at most 100,000 folders; `"truncated": true` says the depth or that budget stopped it.
- An installation is recognized by its store: a copy never started has no sessions and is not reported.

### `mukade detect`

Prints which harness stores one folder holds, with the evidence.

1. Run `mukade detect 'D:\portable\pi\agent'`.
2. Read the JSON: `path` and `candidates`, each with `harness` and `evidence` (session records, Pi's
   `models.json`, or OpenCode's `opencode.db`).
3. Pass the harness explicitly to later commands when the answer is empty or ambiguous.

- It can return zero or several candidates. An empty folder tree infers nothing: a newly created
  store has no reliable session layout.
- `opencode.db` can be passed directly; other SQLite files (Codex's `state_*.sqlite`) are not OpenCode.
  For a nonstandard database filename, pass `opencode` and the file path explicitly.

### `mukade list`

Prints one JSON line per session.

1. Set the harness's store variable ([section 7](#7-stores-and-executables)) or pass `--root`: Claude
   Code, Codex, Pi, Hermes, DeepSeek Harness and Antigravity CLI need an explicit root, and `list opencode` needs `OPENCODE_DB` or `--root` (it
   never falls back to OpenCode's configured store). It reads the database read-only, without starting
   OpenCode.
2. Run `mukade list <harness>`.
3. Take the `id` of the session you want.

```powershell
$env:CODEX_HOME = Join-Path $HOME '.codex';   mukade list codex
mukade list --root 'D:\portable\pi\agent'                 # harness inferred from the folder
mukade list codex --archived false                        # without the archived threads
mukade list claude_code --children                        # with the subagent sessions
```

#### The list output

```json
{"id":"01a1a817-…","title":"Alpha work","cwd":"D:\\work\\alpha","timestamp":"2026-11-08T14:03:20.000+00:00","location":"C:\\Users\\you\\.codex\\sessions\\2026\\11\\08\\rollout-….jsonl","archived":false,"unreadable":null,"live":null}
```

| key | meaning |
|---|---|
| `id`, `title`, `cwd` | what the store records; any may be `null` |
| `timestamp` | the session's **last activity**: Claude Code and OpenCode from the store, Codex from its state database or else the rollout file's last write, Pi from the newest record time, Hermes from `last_activity_at` (else `ended_at`, `started_at`), DeepSeek Harness from the log file's last write; `null` when nothing says |
| `location` | the file (or database) the session is recorded in |
| `archived` | the harness marked it archived |
| `unreadable` | `null` when nothing is known against reading it; otherwise **why `dump` and `hop` refuse it** (exit 2, same words) |
| `live` | `true` when a process of the harness runs the session now; `false` when the store records running sessions and none runs it; `null` when the store does not say |
| `parent`, `kind` | only on a row with a parent: the session it came from (an id in every harness; for Pi the id in the origin file's header), and `spawn` (a subagent) or `fork` (a copy continued on its own). Without `--children` only a fork can have them: Claude Code (`forkedFrom`), Codex (`forked_from_id`), OpenCode, Pi, Hermes and DeepSeek Harness |

A harness forgets transcripts long before it forgets sessions, so `list` reports both. The
`unreadable` rows are how a caller sees every project:

| harness | an `unreadable` row is |
|---|---|
| Codex | a thread with a row in the home's newest `state_<n>.sqlite` whose rollout file is gone. `location` is the path the row records. Subagent and guardian threads are listed with `--children` only |
| Codex, a chat hosted by ChatGPT | a chat the Codex desktop app lists whose conversation is on ChatGPT, when its project has a local folder: `cwd` is that folder, `location` is `sqlite/codex.db`, and `unreadable` is `hosted by ChatGPT: the conversation is not on this machine; the work it left is in its folder`. A hosted chat with no local folder is not listed. [`work`](#mukade-work) and [`handoff`](#mukade-handoff) work on it ([Codex page](harnesses/codex.md#chats-hosted-by-chatgpt)) |
| Claude Code | a session `history.jsonl` still has prompts for, whose session file is gone (`location` is `history.jsonl`; `title` is its first prompt); or a running session that has not written its transcript yet |
| OpenCode | a session in another `opencode*.db` beside the selected one (read it by selecting that file), or one only in the legacy `session` table, which OpenCode cannot export |

A project is the distinct `cwd` of the rows. To count only what can be hopped, drop the rows with an
`unreadable` reason; to count every project a harness remembers, keep them all:

```powershell
mukade list codex | ConvertFrom-Json | Where-Object { -not $_.unreadable } | Select-Object -ExpandProperty cwd -Unique
mukade list claude_code | ConvertFrom-Json | Where-Object { $_.live } | Select-Object id, cwd
```

```bash
mukade list codex | jq -r 'select(.unreadable == null) | .cwd' | sort -u
mukade list claude_code | jq -c 'select(.live == true) | {id, cwd}'
```

**`live`** is Claude Code's: it keeps `sessions/<pid>.json` while a process runs a session. The check
also compares the process start time, so a reused process ID is not the session: Windows creation
time, Linux `/proc/<pid>/stat` (verified with Claude Code 2.1.322 on 2026-11-11). macOS does not
compare it, so a reused ID reads as live. Codex, OpenCode and Pi keep no such record, so their `live`
is `null`: **a cleaner must read `null` as "not known", not as "not running".**

#### Subagent sessions

`--children` lists every session the store holds, subagent sessions included (Hermes and DeepSeek Harness too). `dump` and `hop` take
it too ([Carry the subagent sessions](#carry-the-subagent-sessions)); any other command given it is a
command-line mistake (exit 1). `dump` and `hop` read a child by its `id` as listed.

| harness | `--children` adds | child `id` | `parent` |
|---|---|---|---|
| Claude Code | each `subagents/agent-<agentId>.jsonl` (a meta.json without a transcript is not listed); `title` is its meta.json `description` | `<parent-id>.<agentId>`, matched exactly (no prefix) | the spawning session, or the spawning subagent for a child of a child |
| Codex | the subagent and guardian threads of `state_<n>.sqlite` | the thread id | the thread that spawned it (`thread_spawn_edges`); none for a guardian review |
| OpenCode | the child sessions (`parent_id`) | the session id | the spawning session |
| Pi | nothing: no subagents | | |
| Hermes | the `delegate_task` sessions (`model_config._delegate_from`, `source = subagent`); a `/branch` copy is listed anyway, as a fork | the session id | the spawning session |
| DeepSeek Harness | the logs whose header has `origin: "subagent"` | the log's id | its header's `parentSession` |

What `parent_kind` holds per harness: [spec §3.1](session-interchange-spec.md#31-the-librarys-own-model-session).
What a child reported to its parent travels in the parent as a user turn
([Choose what travels](#subagents-and-what-they-reported)); the children themselves travel only
with `--children`.

#### Archived sessions

`--archived <true|false>` works the same for every harness:

| value | rows printed |
|---|---|
| `true`, or the flag left out (the default) | every session, the archived ones included |
| `false` | only the rows whose `archived` is `false` |

Any other value, or `--archived` on another command, is a command-line mistake (exit 1). It combines
with `--root`.

| harness | `archived` is `true` when |
|---|---|
| Codex | the rollout is in `<CODEX_HOME>/archived_sessions/` (where `codex archive` moves it), or its row in `state_<n>.sqlite` says `archived`. Found with or without that database; `dump` and `hop` read it |
| OpenCode | the session has a `time_archived` (top-level sessions) |
| Claude Code, Pi | never: their stores record no archived flag, so `--archived false` leaves nothing out |

```powershell
mukade list opencode --root 'C:\path\to\opencode.db' --archived false      # an OpenCode database named directly
mukade list codex | ConvertFrom-Json | Where-Object { $_.archived } | Select-Object id, title, location
mukade list codex --archived false | ConvertFrom-Json | Select-Object -ExpandProperty cwd -Unique   # projects with work not archived
```

```bash
mukade list codex | jq -c 'select(.archived) | {id, title, location}'
mukade list codex --archived false | jq -r '.cwd' | sort -u
```

### `mukade overview`

Prints the [`list`](#the-list-output) row of **one** session, without listing the others and without
reading the conversation: the file is opened at its first 128 KiB and last 384 KiB, so the cost does
not grow with the session. Use it to resume or name a session whose size you do not want to pay for.

```powershell
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
mukade overview claude_code c45db7bc-542c-4201-89de-b590c6fdb797
```

```json
{"id":"c45db7bc-542c-4201-89de-b590c6fdb797","title":"H27-T3 after compaction","cwd":"C:\\Users\\you\\work","timestamp":"2026-10-27T15:29:05.240Z","location":"C:\\Users\\you\\.claude\\projects\\work\\c45db7bc-….jsonl","archived":false,"unreadable":null,"live":null}
```

- The id is the **whole id** a listing shows; a prefix is refused like a missing session (exit 2); an unreadable session is exit 5, as for `dump`.
  A subagent session is named by its qualified id, `<parent>.<agent>`.
- The row has the keys of a `list` row, and the same values: `overview` equals the row `list` prints
  for that id (a subagent's row, with `--children`, too).
- It does not take `--from-file`. Claude Code, Codex and Pi read the one file; the other harnesses
  list their store and pick the row.

### `mukade work`

Prints what git knows about the folder of a session, **read-only**, whether or not the session can be
read. It is for the work a session left that exists nowhere else: commits on no remote and paths not
committed. It never reads the conversation and takes the id as `overview` does.

```powershell
$env:CODEX_HOME = Join-Path $HOME '.codex'
mukade list codex | Select-String Daodan
mukade work codex 6b00c623-2d08-83eb-a3cc-df6dadef8474
```

```text
daodan: branch develop, upstream origin/develop, in sync, 1 uncommitted path
imago: branch develop, upstream origin/develop, clean
stack-analyser: branch feature/stack-detection, no upstream, 133 uncommitted paths
(remote state as of the last fetch)
```

The id is the whole id a listing shows, here the Codex chat "Capire lo stack di Daodan", hosted by
ChatGPT. The repositories and counts are those found on the author's machine on 2026-11-21 and the
wording is what `work` prints, not a recorded run.

- **Which repositories.** The session's folder when it is a git repository. When it is a subfolder of one,
  that repository (its top level, as `git rev-parse --show-toplevel` prints it) and only that one. Else each
  direct child of the folder that is one, by name, and at most the first 20: with more, the line
  `only the first 20 of <N> repositories were read` comes first. A ChatGPT project folder is the last
  case. Nothing deeper is searched.
- **One line per repository**: `<name>: branch <branch>, upstream <upstream>` or `no upstream`, then what
  it says: `in sync` (with uncommitted paths), `N commits ahead`, `N commits on no remote`,
  `N uncommitted paths`, or `clean`. A detached head reads `detached at <commit>`. Another worktree or
  branch with something to say gets its own line below, indented by two spaces.
- **Commits on no remote** are the commits reachable from the branch and from no remote-tracking ref. They
  are counted without an upstream, so a branch that never had one still shows its work. With an upstream
  the commits ahead of it are shown too. **Uncommitted paths** are tracked changes and untracked files
  in a worktree, ignored files left out.
- **It never fetches.** What it says about a remote is as of the last fetch, and the last line says so. It
  sets `GIT_OPTIONAL_LOCKS=0` and runs only `git rev-parse --show-toplevel`, `git worktree list`,
  `git status`, `git for-each-ref` and `git rev-list --count`, each with a 10 second deadline: no command
  that changes a repository. The folder comes from session data, so git is run with `core.fsmonitor` and
  `core.untrackedCache` off and without `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE` and similar
  variables of the environment. This does not make an untrusted folder safe to read: a repository's own
  filters (`filter.<name>.clean`) still run during `git status`, as in any `git status` there. The
  commits ahead of an upstream come from `git for-each-ref` itself.
- **A repository git refuses** prints `<name>: <what git said>` and the others still print. A linked
  worktree that git cannot read prints `  <worktree>: <what git said>` below its repository, with its
  count taken as 0, and the repository's other worktrees and its branches are kept. When there is
  nothing to show the line is the reason: `<folder> does not exist`, `<folder> is not a folder`,
  `no git repository in <folder>` or `git is not installed`.
- `--json` prints the same as one JSON object: `folder`, `repositories` (each with `path`, `worktrees`
  with `path`, `branch`, `head`, `uncommitted` and `error`, `branches` with `name`, `upstream`, `ahead` and
  `unpushed`, and `error`) and `note`.
- A session with no folder is refused (exit 2): `unsupported: this session has no folder on this machine:
  there is nothing local to continue from`. It does not take `--from-file`.

### `mukade handoff`

Prepares a note on what a session left in its folder and the command that starts another harness there,
for a session whose conversation cannot be read. It prints the note and the command. With `--run` it
also starts the harness in the folder. It writes a **new** session in no harness: there is no history to
write. The destination gets one first prompt that points at the note.

```powershell
mukade handoff codex 6b00c623-2d08-83eb-a3cc-df6dadef8474 claude_code
```

```text
This continues a session that can no longer be used: "Capire lo stack di Daodan" (Codex CLI, id 6b00c623-2d08-83eb-a3cc-df6dadef8474, last active 2026-11-20T09:15:00.000+00:00).
Its conversation is not available here: hosted by ChatGPT: the conversation is not on this machine; the work it left is in its folder.

Work it left in C:\Users\<you>\Documents\ChatGPT\Daodan:
- daodan: branch develop, upstream origin/develop, in sync, 1 uncommitted path
- imago: branch develop, upstream origin/develop, clean
- stack-analyser: branch feature/stack-detection, no upstream, 133 uncommitted paths
(remote state as of the last fetch)

Start by reading the state of these repositories. Do not push, discard or overwrite anything before asking.

note: C:\tools\mukade\mukade-data\handoffs\codex-6b00c623-2d08-83eb-a3cc-df6dadef8474.md
["claude","Read C:\\tools\\mukade\\mukade-data\\handoffs\\codex-6b00c623-2d08-83eb-a3cc-df6dadef8474.md and continue from it."]
```

The output is the note, a blank line, `note: <path>`, then the command as one JSON array line. Run the
command from the session's folder, or add `--run`. The time and the work are illustrative, as above.

- **The note** is made from the template `handoff-prompts/continue.md` beside the executable. The
  default is built in and written there once, so you can edit it: a file that is empty is ignored and
  never overwritten. Its tokens are `{title}`, `{harness}`, `{id}`, `{updated}`, `{reason}`, `{folder}`
  and `{work}`. The note is saved even when the destination is not started.
- **The note file** is `mukade-data/handoffs/<harness>-<id>.md`, where `<harness>` is the session's
  harness and `<id>` its id with anything but letters, digits, `.`, `_` and `-` turned into `_`. It is in
  mukade's data folder ([section 10](#10-where-its-files-go)), never in the project folder, and a second
  run for the same session replaces it.
- **The destinations** are the harnesses whose catalog entry has `interactive_start`: Claude Code and
  Codex CLI today ([catalog](reference/harness-catalog.md#what-an-entry-holds)). Another harness is added
  when its way of starting with a prompt has been seen to work. The destination's executable is resolved
  as for a hop (`--claude-exe`, `--codex-exe`, then the variable, `PATH` and the catalog).
- **The prompt is one line**, `Read <path> and continue from it.`, because a multi-line argument does not
  survive `wt new-tab` and the `.cmd` launchers.
- **`--run`** starts the command in the session's folder with this terminal's input and output, waits,
  and exits with its status. The folder must exist (`not found: <folder> does not exist`, exit 2). Without
  `--run` nothing is started.
- **Refusals** exit 2 and are printed with the prefix the command line uses for them: a session with no
  folder (`unsupported: …`, as for `work`), a destination that cannot be started this way
  (`unsupported: pi cannot be started with a first prompt yet (verified: claude_code, codex)`), no data
  folder (`unsupported: no data folder for the note: set MUKADE_DATA_DIR to an absolute folder`), a
  session that is not there (`not found: …`). A destination name that is no harness at all exits 1, as
  `hop` does. The destination is checked first, so a refused one writes nothing.
- It does not take `--from-file`.

**Not verified.** No run of `handoff` on a Windows build has been recorded: CI builds on Ubuntu and
macOS. That the one-line prompt reaches the harness whole through Windows Terminal is not seen yet. The
two commands have no tests of their own, only the library behind them ([`work`](#mukade-work), the note,
the catalog field). The owner's live check settles these.

### `mukade intents`

Lists the editable summary prompts as JSON, without reading a session or starting a harness. It
takes no options.

1. Run `mukade intents`.
2. Read `directory`, `default`, and every prompt with `name`, `path`, `builtin` (the name ships with
   mukade) and `custom` (a file in the folder supplies it).
3. Use a name with `--intent` ([Choose what the summary emphasizes](#choose-what-the-summary-emphasizes)).

```json
{
  "directory": "D:\\tools\\intent-prompts",
  "default": "generic",
  "prompts": [
    {"name": "generic", "path": "D:\\tools\\intent-prompts\\generic.md", "builtin": true, "custom": true},
    {"name": "security", "path": "D:\\tools\\intent-prompts\\security.md", "builtin": false, "custom": true}
  ]
}
```

### `mukade serve`

The machine interface the desktop window uses: `mukade-ui` links nothing of Mukade and asks the `mukade`
beside it for everything it shows and does ([desktop](desktop.md)). Any program can use it the same way.
It takes no options; the stores, the data folder and the executables come from the variables, as for
every command.

1. Start `mukade serve` with its standard input and output as pipes.
2. Read the first line: `{"schema": "mukade.serve/1", "version": "<mukade's version>"}`. A change that
   breaks a reader changes the number; a new operation or a new key does not.
3. Write one request a line: `{"id": <number>, "op": "<operation>", "args": {…}}`.
4. Read the answers, one a line, each with the id of its request, in the order the work ends:
   `{"id": 1, "ok": true, "result": …}` or `{"id": 1, "ok": false, "error": {"kind", "message", "exit_code"}}`.
   `kind` is `refused` (nothing changed), `not_found`, `failed` or `unreachable` (the chat service);
   `exit_code` is the one the command line would have exited with, where there is one.
5. Close its input when done: it finishes every request it has, a hop or an import included, and exits 0.

The process keeps what it listed and the session it read last, so a large session is read once for its
transcript, its turn limits and its raw pages; requests run at the same time, each on a thread of its
own. A line that is not a request is answered with the id `null`. An argument an operation does not take
is refused before anything is done. The arguments are the operation's, by name; the forms of the results
are the window's (`apps/desktop/src/types.ts`).

| operation | arguments | answers |
|---|---|---|
| `installations` | `scan`: folders to scan | the standard store of each harness, then what the folders and the sandboxes hold, each with its session count or why it could not be listed; `scans`: what each folder added. It reads every store again |
| `sessions` | `installation`: a key `installations` gave | the sessions it listed, children and forks included |
| `transcript` | `installation`, `id`, `turns` (0: all), `fresh` (read the file again) | the conversation as rows, the last `turns` user turns |
| `session_stamp` | `installation`, `id` | `size:modified-ms` of the session's file, or null |
| `raw` | `installation`, `id`, `offset`, `limit` (at most 200) | the native records of those entries |
| `hop_options` | `source`, `id` | the destinations, compactions, intents, subagents and forks of a hop |
| `hop` | `args`: `source`, `id`, `dest`, `compaction` and the options of the hop dialog | the receipt; the manifest is saved under `mukade-data/manifests/` |
| `export` | `installation`, `id`, `to` (none: `mukade-data/exports/`) | the path and the message count |
| `import` | `document`, `into`, `prompt` | the receipt |
| `resume` | `installation`, `id` | opens the interactive resume in a new terminal; with a refusal, the command that continues it instead |
| `work` | `installation`, `id` | [`mukade work`](#mukade-work) as JSON |
| `handoff_options` | `installation`, `id` | the destinations and the composed note, or why not |
| `handoff` | `installation`, `id`, `dest`, `note` | saves the note and starts the destination in a new terminal |
| `harness_inventory` | none | each harness's binary, version, store, variables and install commands |
| `system_roots` | none | the folders a system scan reads |
| `scan_folder` | `dir` | the installations found below it |
| `install_system` | `harness` | runs the harness's own installer in a new terminal |
| `sandboxes` | none | the sandboxes recorded in `mukade-data/sandboxes.json` |
| `sandbox_install` | `harness`, `name` | installs the harness with npm into a sandbox; answers when npm is done |
| `sandbox_forget`, `sandbox_run` | `root` | unlists a sandbox; opens one in a new terminal |
| `sandbox_restore` | `sandbox`: a record `sandboxes` gave | lists it again |
| `chat_status` | none | the chat service: `running`, `stopped` or `unreachable` |
| `chat_rooms`, `chat_members`, `chat_ledger` | `cursor`; `room_id`; `room_id`, `cursor`, `since`, `text` | a page of the service's answer |
| `chat_write` | `operation` (open, close, reopen, delete, join, rejoin, leave, send), `args` | the service's answer, written as the room's host |
| `chat_start`, `chat_stop` | none | starts the service with this `mukade`, or stops it |
| `chat_launch` | `harness`, `room`, `role`, `listen`, `cwd` | runs `mukade chat launch` in a new terminal; answers its command |

```text
{"schema":"mukade.serve/1","version":"0.0.1"}
{"id":1,"op":"sessions","args":{"installation":"codex"}}
{"id":1,"ok":true,"result":[{"id":"01a17e07-…","path":"C:\\Users\\you\\.codex\\sessions\\…","archived":false}]}
{"id":2,"op":"transcript","args":{"installation":"nowhere","id":"x","turns":0}}
{"id":2,"ok":false,"error":{"kind":"not_found","message":"no installation nowhere: reload the list","exit_code":2}}
```

### `mukade dump`

Exports a session as one harness-neutral JSON document (**export**; the desktop app's Export).

1. Set the source's store variable, or pass `--root`.
2. Run `mukade dump <harness> <session-id> --output <file>`. Use `--output`, not a shell pipe:
   PowerShell re-encodes piped text with the console code page and garbles non-ASCII text.
   `--output` writes UTF-8.
3. Protect the file like the original session: it holds the conversation.

```powershell
mukade dump claude_code YOUR_CLAUDE_SESSION_ID --output C:\work\session.json
mukade dump pi YOUR_PI_SESSION_ID --root 'D:\portable\pi\agent' --output 'C:\work\session.json'
mukade dump codex --from-file 'C:\path\rollout.jsonl' --output C:\work\session.json   # no ID with --from-file
```

- **`dump` converts nothing.** Every tool call keeps its name, its arguments and the canonical form
  mukade read it as; reasoning keeps its text and opaque part. Conversion happens when the document
  is **written**, so one document written into any of the six harnesses gives the result a hop
  would.
- It exports the session as it is, interrupted turns included; what is left out is decided at write.
- It takes `--compaction portable|summary` and `--intent`; `native` is refused, because the document
  is harness-neutral. It does not take `--interrupted` or `--without-tools`.
- `--children` adds the session's subagent sessions to the document, in `children`
  ([Carry the subagent sessions](#carry-the-subagent-sessions)).

### A session of any size

`dump` reads the whole session and holds about five times its size. For a session you cannot afford
that for, two options of `dump` never refuse it for its size. They read one session of the store by
id and do not take `--from-file`, `--children`, `--all-branches` or a compaction.
[The guide](reading-large-sessions.md) says which one to use and shows the library calls.

**`mukade dump <harness> <session-id> --clip <bytes>`**: the document `dump` prints, with every
string longer than `<bytes>` cut to a prefix (at least 1024; a smaller number is raised to it). Up to
16 MiB the file is read whole and clipped; above it, it is decoded one record at a time and never
held. The messages are the full dump's, in its order. A `clipped` key says what was cut.

```powershell
mukade dump claude_code YOUR_ID --clip 4096 --output C:\work\view.json
```

```json
{"meta":{…},"library":{…},"messages":[…],
 "clipped":{"max_string_bytes":4096,"strings":81,"bytes_dropped":189497,"streamed":false}}
```

`write` refuses a document with a `clipped` key: its strings are cut, so it is not a session to put
in a harness.

**`mukade dump <harness> <session-id> --stream`**: the entries of the session in full, in the order
of a full read, **one JSON object per line** (`id`, `kind`, `raw`: the source records), then a last
line `{"meta": …}`. The session is not held whole: each entry is written as soon as it is built.
Use it to search or export every word of a huge session. `--output <file>` writes the lines to a
file.

```powershell
mukade dump claude_code YOUR_ID --stream --output C:\work\entries.jsonl
```

```json
{"id":"row-0","kind":{"meta":{"kind":"internal"}},"raw":[{"type":"queue-operation",…}]}
{"id":"fa9e158b-…","kind":{"user":{"text":"H27-TOOLS read alpha.txt and beta.txt","attachments":[]}},"raw":[{…}]}
{"meta":{"harness":"claude_code","id":"c45db7bc-…","source_sha256":"…"}}
```

- `--clip` and `--stream` go with `dump` only, and not with each other.
- Both work for every harness; Claude Code, Codex and Pi do it without holding the session, the
  others read it whole first.
- A bad line in the middle of the file is an error naming it (`<file>:<line>`); a last line cut off
  by a hard kill is kept as text. Neither is a size refusal.

### `mukade write`

Imports a document as a **new** session of any harness (**import**; the desktop app's Import).

1. Set the **destination's** store variable. The destination needs its own configuration and
   credentials: mukade does not transfer them.
2. Run `mukade write <harness> <document.json> --cwd <project>`. The harness is always required: a
   destination store can legitimately be empty.
3. Read the receipt ([section 4](#4-reading-the-receipt-and-the-manifest)).

```powershell
$env:CLAUDE_CONFIG_DIR = 'D:\portable\claude\config'
mukade write claude_code 'C:\work\session.json' --cwd 'C:\work\my-project' --claude-exe 'D:\portable\claude\bin\claude.exe'

```

- `--root` names the destination store; the executable kept beside it imports into it.
- It takes `--without-tools`, `--interrupted drop` and the destination options like `hop`; it refuses
  `--compaction` and `--intent` (chosen by `dump`) and imports the summary a document already holds.
- A document saved with a UTF-8 byte-order mark is accepted.
- With `--children` it writes the document's subagent sessions too (the `children` list `dump --children`
  made), each after the session, with the same links and `manifest.children` as `hop --children`
  ([Subagents](#subagents-and-what-they-reported)). A child `dump` could not read (`children_lost`), or
  a child document that cannot be read, is a line in `losses`, and so is each child below it.
  Without the flag the session is imported alone and `write` says so on stderr.

#### Move a session to another machine

1. Machine A: `mukade dump claude_code YOUR_CLAUDE_SESSION_ID --output C:\work\session.json`.
2. Move the file.
3. Machine B: set the destination's store variable (`$env:CODEX_HOME = 'D:\codex\home'`), then
   `mukade write codex C:\work\session.json --cwd 'D:\work\my-project'`.

### `mukade hop`

Reads the source and writes the destination in one process: `dump` and `write` without the file.

1. Set **both** harnesses' store variables ([section 7](#7-stores-and-executables)); Claude Code,
   Codex and Pi need an explicit root.
2. Find the ID: `mukade list <src-harness>`.
3. Run `mukade hop <src-harness> <session-id> <dst-harness> --cwd <project>`.
4. Read the receipt; open the session with its `resume` command, with the destination's store
   variable still set.

Any pair works:

```powershell
mukade hop claude_code YOUR_CLAUDE_SESSION_ID codex --cwd 'C:\work\my-project'
mukade hop pi YOUR_PI_SESSION_ID opencode --cwd 'C:\work\my-project' --project-id YOUR_PROJECT --model-provider YOUR_PROVIDER --model YOUR_MODEL
```

- Tool calls are translated to what the destination offers; one it cannot express travels as text and
  is counted (`tools_text_form`; [section 5](#tool-calls-and-reasoning-what-is-converted-and-when)).
- `--resume-prompt 'continue'` also runs the destination once and keeps its reply in the receipt
  (`resume_output`).
- `--root` selects the **source**, even when both ends are the same harness; the destination takes its
  variable or `--dest-root` ([section 7](#7-stores-and-executables)).
- With `--from-file` the source is that file; the `<session-id>` position is still written.
- `--children` also writes the session's subagent sessions
  ([Carry the subagent sessions](#carry-the-subagent-sessions)).
- A hop is repeatable: each run writes another new session and changes nothing else.

#### Rehearse first

Point the **destination's** store variable at an empty scratch folder to see what a hop would do.

1. Set the source's real store and a scratch destination:

   ```powershell
   $env:CLAUDE_CONFIG_DIR   = Join-Path $HOME '.claude'      # the real source
   $env:PI_CODING_AGENT_DIR = 'C:\work\rehearsal\pi'         # an empty scratch destination
   mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --manifest C:\work\rehearsal\manifest.json
   ```

2. Read the manifest ([section 4](#4-reading-the-receipt-and-the-manifest)); when it is right, set the
   variable to the real store and run it again.

### `mukade document`

Builds the OpenCode import document for a session and prints it with a report. **Nothing is
written.** OpenCode is the only destination it supports.

1. Set the source's store variable (or use `--from-file`).
2. Run `mukade document opencode <src-harness> <session-id>` with the OpenCode facts
   (`--project-id`, `--model-provider`, `--model`) and `--cwd` when the source records none.
3. Read the JSON: `document`, `native_compaction` (or `null`), `turns`, `interrupted_last_turn`,
   `counts` (`messages_in`, `messages_out`, `tools_translated`, `tools_text_form`, `tools_omitted`)
   and `losses`.

```powershell
mukade document opencode claude_code YOUR_CLAUDE_SESSION_ID --project-id YOUR_OPENCODE_PROJECT_ID --interrupted drop
```

- It needs a working directory and one complete turn at least (else `noCompleteTurn`); the plan is
  held to the provider rules first, and a violating document is refused.
- The session ID is `ses_preview` unless `--dest-id` gives one.
- `native_compaction` reports `keep_id`, `summary_chars`, `estimated_tokens`, `projected_tokens`,
  `summarized_messages`, `summarized_user_messages`, `budget`, `context_window` and `fits`; an
  example with `--compaction native` is in [section 5](#native-keep-everything-add-a-native-boundary).

### `mukade models`

Lists the models a harness can be asked to use, one per line: the value [`mukade ask --model`](#mukade-ask)
takes. Codex, OpenCode and Pi are asked through their own command, so the list is what their catalog and their
credentials make usable; Claude Code has none, and the aliases it documents come from mukade's catalog. A note
on stderr says where the list came from.

```powershell
mukade models pi                 # mock/mock-model, openrouter/anthropic/claude-haiku-5.5, ...
mukade models codex --offline    # Codex's bundled catalog, no network
mukade models                    # every installed harness: <harness><TAB><model> per line
mukade models codex --json       # name, efforts, context window of each
```

| harness | asked with | the list | `--offline` |
|---|---|---|---|
| Claude Code | nothing: mukade's catalog | `default`, `best`, `fable`, `opus`, `sonnet`, `haiku`, `opus[1m]`, `sonnet[1m]`, `opusplan`; a full model name (`claude-sonnet-5-5`) is taken too | |
| Codex CLI | `codex debug models` | its catalog's models; one Codex's picker hides is left out of the text and marked `hidden` in JSON | `--bundled`: the catalog it ships with |
| OpenCode | `opencode models --standalone` | `provider/model` for every provider it has credentials or a configuration for | `OPENCODE_DISABLE_MODELS_FETCH=1` |
| Pi | `pi --list-models` | `provider/model` for every provider it has credentials or a `models.json` entry for | `--offline` |
| Hermes, DeepSeek Harness, Antigravity | refused, exit 2 | Hermes chooses in an interactive picker, DeepSeek Harness in its profile; name one with `--model` and `--provider` | |

- `--json` prints `{"schema": "mukade.models/1", "harnesses": [...]}`: per harness `ok`, `harness_version`,
  `source` (`harness` or `catalog`), `command`, `note` and `models`, each with `spec`, `id`, `provider`, `name`,
  `description`, `efforts` (always there: `[]` when the harness names none), `default_effort`, `context_window`,
  `max_output_tokens`, `reasoning`, `images`, `alias` and `hidden`; or `ok: false` and an `error` (`kind`,
  `message`).
- Without a harness, every installed harness is listed at the same time; one without a list, or whose listing
  failed, is named on stderr (in JSON, an entry with `ok: false`), and the command still exits 0.
- `--root <store>` and `--<harness>-exe` go with one harness; `--timeout <seconds>` (default 120, `0` none)
  bounds a listing that refreshes its catalog first.

### `mukade ask`

Sends one prompt to a harness's own program, headless, and prints its answer. The harness answers with its own
credentials, configuration, tools and permissions, as its print mode would; mukade holds no key and calls no
model. One `ask` is one turn: `--session` continues a session, the one a previous `ask` named included.

```powershell
mukade ask claude_code "Which files define the CLI?"
mukade ask codex --model gpt-6.2-sol --effort high --json "Review the last commit"
Get-Content .\prompt.md -Raw | mukade ask pi --provider openrouter --model anthropic/claude-haiku-5.5 -
mukade ask opencode --session ses_1a2b --ephemeral "And the tests?"      # continue it, keep nothing
mukade ask hermes --provider custom --model my-model "hi" -- --base-url http://127.0.0.1:8080/v1
```

The prompt is the argument, else `--prompt-file <path>`, else what is piped in (`-` reads stdin too). It must be
UTF-8 text: a file or a pipe that is not (a UTF-16 file saved by an editor) is refused with exit 2 and
`kind: invalid`; a file that cannot be read is exit 1. It reaches the harness on stdin, whatever its length, lines or
characters, and is never shown in an error or a process list; Antigravity CLI alone takes it as an argument (then
it may not start with `-`, and a `.cmd` launcher takes only one plain line). A prompt that starts with `-` goes
through stdin or a file.

| option | what |
|---|---|
| `--model <id>` | the model, as the harness names it ([`mukade models`](#mukade-models)) |
| `--provider <id>` | the provider, for a harness that takes it apart from the model |
| `--effort <level>` | the reasoning effort or thinking level, in the harness's own words (`low`, `high`, `xhigh`) |
| `--session <id>` | continue this session instead of starting one, from any folder (Pi: its id or its file) |
| `--ephemeral` | keep nothing in the harness's store, a continued session included |
| `--no-tools` | offer the model no tools, MCP servers' included: it can only answer |
| `--cwd <dir>` | the folder the harness runs in (a relative path is resolved against where the command runs) |
| `--timeout <seconds>` | stop the run, and every process it started, after this long (default 600; `0` none) |
| `--json` | print one JSON object (below), a failure too |
| `--root <store>`, `--<harness>-exe <path>` | the harness's store (its variable is set for the run) and executable; relative, both are resolved against where the command runs, not `--cwd` |
| `-- <args>...` | handed to the harness as they are, after mukade's own: any setting mukade has no option for |

An option the harness cannot honour is refused before it starts (exit 2), never dropped:

| harness | `--provider` | `--effort` | `--ephemeral` | `--no-tools` |
|---|---|---|---|---|
| Claude Code | refused: its environment chooses (`CLAUDE_CODE_USE_BEDROCK`, `ANTHROPIC_BASE_URL`, ...) | `--effort` | `--no-session-persistence` | `--tools "" --strict-mcp-config`: no built-in tool, no MCP server |
| Codex CLI | `-c model_provider=…` | `-c model_reasoning_effort=…` | `--ephemeral`; a continued session is forked (`exec fork --ephemeral`) | refused: limit them with `-- -c sandbox_mode="read-only"` |
| OpenCode | with `--model`, as `provider/model` | with `--model`, as its `#variant` | the session the run made, or its fork, is deleted after; `-c`, `-s`, `--session` or `--continue` after `--` is refused | every tool denied, MCP tools included, in an agent of mukade's (`OPENCODE_CONFIG_CONTENT`, merged into the caller's own); `--agent` after `--` is refused |
| Pi | with `--model` | `--thinking` | `--no-session`; a continued session is forked into the run's folder | `--no-tools` |
| Hermes Agent | `--provider` | `--reasoning` | refused: every run is kept | refused: `-- -t <toolsets>` |
| DeepSeek Harness | with `--model`: both go in a patch of the run's own | refused | refused: every run is kept | refused: `-- --permission-mode <preset>` |
| Antigravity CLI | refused (with `--model`): mukade knows no switch for them **[U]** | refused | refused | refused |

Antigravity IDE and VS Code Copilot have no headless run: they cannot be asked (exit 2). Antigravity CLI keeps its
conversations in its own store and no variable moves it: `--root` or `MUKADE_AGY_HOME` naming another store is
refused (exit 2) rather than ignored.

`--session` is checked where the harness would not say: OpenCode makes a new session for an id its store lacks, so
an id that is in none of its databases is refused (exit 2) instead of answered in a new conversation; Pi is given
the session's file, so it continues it from any folder instead of asking on stdin whether to fork it. DeepSeek
Harness refuses a session recorded in another folder: run it with the session's `--cwd`.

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
| `text` | the harness's final answer (Codex: the whole last message it wrote) |
| `session_id` | the session the answer was kept in, for `--session` next time; `null` with `--ephemeral` |
| `model`, `provider` | what was asked for; `null` for the harness's default |
| `reported_model`, `reported_provider` | what the harness says answered, where it says (Claude Code: the model; Pi: both; Hermes: the model) |
| `usage` | `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`, `cost_usd`: only those the harness counted, for this run alone; `null` when it counted none. `input_tokens` is the input read neither from nor into the cache, for every harness (Codex counts both in its input: mukade takes them off) |
| `leftover` | the command that removes what an ephemeral run could not (OpenCode's session); also said on stderr |

A failure is `{"schema": "mukade.ask/1", "ok": false, "harness": ..., "error": {"kind", "message", "leftover"}}`,
the message on stderr too:

| `kind` | exit | when |
|---|---|---|
| `unsupported`, `invalid` | 2 | an option the harness cannot honour, an empty prompt or one that is not UTF-8, a value that would be read as an option, a `--cwd` that is not a folder, a session the store lacks; nothing was started |
| `spawn` | 4 | the executable could not be started (not installed: `mukade harnesses`) |
| `timeout` | 4 | no answer by the deadline; the harness and what it started were stopped |
| `interrupted` | 4 | mukade was stopped (Ctrl+C, `SIGTERM`, `SIGHUP`) while the harness ran; it and what it started were stopped |
| `failed` | 4 | the harness exited with an error: the message is what it said, then its stderr |
| `answer` | 4 | it exited cleanly but reported a failure (Pi's `stopReason: error`) or gave no answer; what it said on stderr follows, in brackets |
| any of the above, with `leftover` | 5 | and the run left a session to remove: the command is in `leftover` |

- Without `--json` the answer is printed as it is, nothing else on stdout.
- A command-line mistake (an unknown option, a harness that does not exist, a prompt given twice) is exit 1 with
  the reason on stderr, and no JSON: the command was never understood.
- Every run uses a folder of its own under `mukade-data/tmp` ([section 10](#10-where-its-files-go)), removed when
  it ends.
- A harness may retry an unreachable provider for minutes (Codex without end): `--timeout` bounds it.
- **Continued sessions count the run alone.** Codex and Hermes report what the whole session has used; mukade
  reads what the session had counted before the run (Codex's rollout, Hermes's `state.db`) and takes it off. When
  it cannot read it, `usage` is `null` rather than the session's total. Claude Code counts the run's tokens but
  the session's cost and models: a continued session has no `cost_usd`, and `reported_model` only when the
  session has used one model.
- **Stopping mukade stops the harness.** On Linux and macOS, `SIGINT`, `SIGTERM` or `SIGHUP` stops the harness
  and every process it started, cleans up as after any run (an ephemeral OpenCode session is deleted) and ends
  with `kind: interrupted`; a second signal ends mukade at once. On Linux a harness also dies with mukade killed
  outright (`SIGKILL`). On Windows Ctrl+C reaches the harness's console as it reaches mukade, but a caller that
  ends mukade some other way stops the process tree itself (`taskkill /T /PID <pid>`) or relies on `--timeout`
  **[U]**.
- What each harness prints, and how it was checked live: [the record](verification/ask-and-models-live.md); the
  design: [ask and models](superpowers/specs/2026-12-08-ask-and-models-design.md).

## Local chat between harness instances

`mukade chat` runs one local MCP server that harness instances use to talk to each other.
Design: [chat specification](superpowers/specs/2026-11-11-mcp-chat-design.md), [ADR-0003](adr/ADR-0003-local-mcp-chat.md) (Proposed).

Three ways to put an instance in a room, all described below:

| way | use it when | what you run |
|---|---|---|
| launch | you want the quickest start; Claude Code, Codex, OpenCode, Pi, Antigravity CLI (it writes hooks into the project) | `mukade chat launch <harness> --room <name> --listen 300` |
| connect | you want the chat tools in every session of a harness | `mukade chat connect <harness>` once; the model then calls `chat_join` |
| by hand | the harness only runs shell commands (Hermes Agent, DeepSeek Harness), or a script takes part | `mukade chat join`, `send`, `wait` |
| remote | a model reached over an API takes part, with no tools: OpenAI, Anthropic, OpenRouter, a local vLLM, llama.cpp or Ollama server ([remote members](#remote-members)) | `mukade chat remote <endpoint> --room <name>` |

**Built from source? Move the data folder first.** Chat keeps its rooms in `<data folder>/bus/`. The
data folder is `mukade-data` beside the executable ([where its files go](#10-where-its-files-go)),
and chat refuses one that is:

- inside a git checkout, at any depth: `target/release/` and the `release/` folder the build scripts
  assemble are both inside the clone, so chat run from either answers
  `Chat data directory is inside a project; set an external MUKADE_DATA_DIR`;
- inside a harness's own store;
- inside a synchronized or workspace folder: OneDrive (on Windows 11 often the Desktop and
  Documents), Dropbox, Google Drive, or a folder named in `MUKADE_WORKSPACE_ROOTS` or
  `MUKADE_SYNC_ROOTS`;
- a link or a junction, or not on a local drive.

Copy the executables to a folder that is none of these (for example `C:\tools\mukade`), or point
`MUKADE_DATA_DIR` at one:

| shell | for this terminal | for every process started from now on, the desktop app included |
|---|---|---|
| cmd | `set MUKADE_DATA_DIR=C:\mukade-data` | `setx MUKADE_DATA_DIR C:\mukade-data` |
| PowerShell | `$env:MUKADE_DATA_DIR = 'C:\mukade-data'` | `[Environment]::SetEnvironmentVariable('MUKADE_DATA_DIR', 'C:\mukade-data', 'User')` |
| sh | `export MUKADE_DATA_DIR="$HOME/mukade-data"` | the same line in your shell profile |

- The desktop app started from Explorer does not see a variable set in a terminal: use the last
  column, then start the app again.
- On sh, `$HOME` must not be a git checkout itself (a dotfiles repository is one).
- The variable moves every file mukade keeps, not only chat's: the [hop registry](#the-hop-registry),
  the cache and the temporary files. Each data folder has its own chat service, port and credential.
- Every `mukade` command, and every copy of the executable, finds the service through the data
  folder: give them all the same one. `mukade chat status` prints the `data_dir` it looked at.

| command | what it does |
|---|---|
| `mukade chat start [--port <n>]` | start the background service; prints its endpoint as JSON. A command that needs the service starts it the same way. It is detached from the terminal (its own process group on Linux and macOS, no console on Windows): a Ctrl-C there, or closing it, does not stop it |
| `mukade chat status` | `running`, `stopped` or `unreachable`; writes no file |
| `mukade chat stop` | stop it; rooms and messages stay |
| `mukade chat tools` | every operation with its argument schema |
| `mukade chat <operation> [--<argument> <value>]…` | call one operation on the running service |

Roles of a room member:

| role | may |
|---|---|
| `observer` | read the room; follow another member's bound session in a reduced view (prompts, replies, which tool ran on what; no file contents, no command output) |
| `peer` | read and send messages |
| `lead` | read and send; address instructions to workers |
| `worker` | read; answer an instruction only with `done` or `blocked` |

Operations: `open close reopen delete rooms join rejoin leave members candidates bind unbind send
signal read peek wait ack observe ledger export`. An argument is the field name with dashes
(`room_id` is `--room-id`); a boolean is a bare flag; `--text-file <file|->` reads a message.

### The host

A program that runs a room for a person (Shinatama does) is the room's **host**. It has two credentials
beside the service's: `credential`, which every agent is given, and `host-credential`, which only
`mukade chat` reads, when it runs one of these, and which no agent is given:

- `mukade chat join … --host` marks the member it creates as the host's. What a host member sends is
  delivered to the others under its own heading, `From the user, through <name>:`, and outside the
  sentence that tells a model other members' text is not the user's. `members` and every event's
  `actor` carry `host`. A `rejoin` keeps the mark.
- `mukade chat rejoin … --host` recovers a host member (new handle, as any `rejoin`). The new handle writes
  as the user, so a request with the member credential that names a host member is refused (`not_host`)
  before anything changes: the old handle keeps working and nothing is written. `--host` on a `rejoin`
  of any other member changes nothing; the mark stays the member's own.
- `mukade chat set-role --room-id <id> --member-handle <a host member's> --member-id <id> --role <role>`
  changes the role of a member that already joined. The member's next delivery starts with
  `Your role is now <role>.` and what that role may do.
- `mukade chat retire --room-id <id> --member-handle <a host member's> --member-id <id>` removes a
  member: it is marked as left and its handle stops working.

A request without the host credential is told that `set_role` and `retire` do not exist and that
`host` is an unknown field of `join` and of `rejoin`, and the tools the service lists to an agent leave
all four out.
`set_role` and `retire` also need the handle of a host member (`not_host`), and a host member is not set or retired this way
(`host_member`). The credential file is private to the user, as `credential` is: it keeps an agent from
presenting itself as the user through the tools it is given, not from a program running as the same user
that reads the file.

A first exchange:

1. `mukade chat start`
2. `mukade chat open --name design` prints a `room_id`.
3. `mukade chat join --room-id <id> --harness claude --role peer` prints a `member_handle`; do the same for the other instance.
4. `mukade chat send --room-id <id> --member-handle <handle> --text "what do you think? @codex-1"`
5. The other instance: `mukade chat wait --room-id <id> --member-handle <its handle>` prints the
   unread events. The command line acknowledges them once they are printed, so the next `wait`
   gives only newer ones. Through MCP a client acknowledges by itself, with `chat_ack` and the
   `batch_id`; until it does, its next read gives the same batch again.

A lead and a worker: join one with `--role lead` and the other with `--role worker`. The worker
cannot `send`. It answers a message the lead addressed to it with its `event_id`:

```text
mukade chat signal --room-id <id> --member-handle <handle> --instruction-event-id <event_id> --signal done
mukade chat signal --room-id <id> --member-handle <handle> --instruction-event-id <event_id> --signal blocked --reason "no access to the store"
```

`mukade chat members --room-id <id>` shows each member's last command time and last signal;
`mukade chat ledger --room-id <id>` the room's events. This exchange, with `wait`, `signal done` and
`members`, was run by hand on Windows on 2026-11-16 with a release build of 2026-11-15.

The quickest way: start each instance already in the room.

```text
mukade chat launch claude_code --room design --listen 300
mukade chat launch claude_code --room design --role worker --listen 600
mukade chat launch opencode --room design --listen 300
mukade chat launch pi --room design --listen 300 -- --model sonnet
```

| option | what it does |
|---|---|
| `--room <name>` | the room to join; opened when there is none. The service is started when it is not running |
| `--role <role>` | `peer` (default), `lead`, `worker` or `observer` |
| `--listen <seconds>` | after each turn the instance waits, spending no tokens, up to that long for a message or signal addressed to it, and goes on when one comes (at most 3600) |
| `--max-wakes <n>` | how many times listening may restart it in one session (default 10), so two listening agents cannot answer each other for ever |
| `-- <arguments>` | passed to the harness as they are, e.g. `-- -p --model haiku "…"` |

What the launched instance gets, without any setting of yours changing:

1. The launch kit, in the service's own folder and removed when the instance exits:
   - Claude Code: a plugin for that session only (`claude --plugin-dir`).
   - Codex: `-c` overrides for that run only (the MCP entry and three hooks), the credential in the environment.
   - OpenCode: a server plugin and the MCP entry, in `OPENCODE_CONFIG_CONTENT`, which OpenCode reads as one more configuration document on top of yours. The instance runs its own private server (`--standalone`, placed after `run` or `mini` when you pass one): the shared background service would not have the room in its environment. `--server` is refused. A value you set in `OPENCODE_CONFIG_CONTENT` is kept, with the two added to it.
   - Pi: one extension for that run (`pi -e`), which registers the MCP entry for the session.
   - OpenCode and Pi get the credential in the environment only: the plugin files hold none.
   - **Antigravity CLI is the exception to "without any setting of yours changing".** mukade adds a
     `mukade` entry to the project's `.agents/hooks.json`, beside the project's own hooks. It holds
     the mukade executable's path and no credential, **stays after the instance exits**, and does
     nothing outside a room (agy 1.5.20 also ignores it when the executable is gone, in print
     mode). Delete the `mukade` key to undo it; keep it out of commits. The room's tools come from
     `mukade chat connect antigravity`: without it the member receives and cannot send. In print
     mode agy denies a tool that needs approval: allow mukade's with
     `-- --settings <file>` holding `{"permissions":{"allow":["mcp(mukade/*)"]}}`.
2. At session start it joins the room; its name, role, `member_handle` and the rules of its role are given to the model. OpenCode has no session-start hook: it joins with its first prompt.
3. At each prompt, what the room wrote since is given to the model: Claude Code and Codex as hook context, OpenCode as a synthetic message ahead of the prompt, Pi as a message with the turn. A batch is acknowledged only at the next hook call, so a batch the session never took comes again.
4. With `--listen`, at the end of a turn the Stop hook waits (OpenCode: before the session goes idle; Pi: before the run settles); a message addressed to the instance restarts it with the messages. One written to the whole room does not restart it: it comes with the next addressed one, or at the next prompt. In OpenCode and Pi a prompt you type ends the wait at once, and so does Escape in Pi.
5. The instance writes with the MCP tools (`chat_send`, `chat_signal`, `chat_observe`), never `chat_read` or `chat_wait`: its hooks are its reader.
6. Only the launched session is a member: an OpenCode subagent's child session is not.

| harness | adapter | first launch |
|---|---|---|
| `claude_code` | hooks of a plugin | nothing to do |
| `codex` | hooks as overrides | Codex runs a hook only once it is trusted. Run `mukade chat trust codex` once (below). Until then the instance does not join |
| `opencode` | server plugin (OpenCode 2) | nothing to do |
| `pi` | extension | nothing to do |

Trust Codex's hooks once:

```text
mukade chat trust codex --dry-run
mukade chat trust codex
```

1. `--dry-run` lists mukade's three hooks as Codex sees them (`untrusted`, `trusted` or `modified`) and writes nothing.
2. Without it, Codex's own server (`codex app-server`) records trust for exactly those three, in `~/.codex/config.toml` under `[hooks.state]`. Your other hooks and plugins' hooks are not touched.
3. The hooks name the mukade executable by its path. After mukade moves to another path, run it again; until then Codex shows them as `modified` and skips them.
4. `claude_code`, `opencode`, `pi` and `antigravity` answer `not_needed`; a harness without an adapter is refused (exit 2).

Seen working: two launched Claude Code instances asking and answering while listening, and a launched Codex answering a launched Claude Code, real models ([record](verification/2026-11-12-chat-live.md)). Codex on Windows runs hooks with PowerShell; the hooks mukade writes for it use PowerShell's call form there. The OpenCode plugin and the Pi extension follow the plugin APIs of OpenCode 2.2.7 and Pi 1.5.2 and run, under Node, against a real service in the test suite. Launched OpenCode 2.2.5 and Pi 1.4.0 instances have joined, answered and woken while listening on Windows ([run 10](verification/2026-11-12-chat-live.md#run-10-a-launched-opencode-pi-and-claude-code-real-models-on-windows)); the releases the kits were written against have not been run live **[U]**.

Connect a harness as an MCP client, with the service running:

| command | what it does |
|---|---|
| `mukade chat connect <harness> --dry-run` | show the file and the entry, credential hidden; write nothing |
| `mukade chat connect <harness>` | add the entry `mukade` to the harness's user-scope MCP servers |
| `mukade chat disconnect <harness>` | take it out again |

| harness | file written |
|---|---|
| `claude_code` | `~/.claude.json` (`$CLAUDE_CONFIG_DIR/.claude.json` when set), `mcpServers` |
| `codex` | `~/.codex/config.toml` (`$CODEX_HOME`), `[mcp_servers.mukade]` |
| `opencode` | `~/.config/opencode/opencode.json` (`$XDG_CONFIG_HOME`), `mcp.servers` |
| `pi` | `~/.pi/agent/mcp.json` (`$PI_CODING_AGENT_DIR`), `mcpServers` |

- Everything else in the file stays; the earlier file is kept in `<data folder>/bus/backups/` (five per harness).
- Refused, with the file untouched: an entry `mukade` that mukade did not write or that was changed since; a JSON file with comments; `--project` (the credential would sit in a file that can be committed).
- Restart the harness session to load the entry. By hand instead: an HTTP server at the `endpoint`, with the headers `Authorization: Bearer <content of <data folder>/bus/credential>` and `X-Mukade-Service-Id: <service_id>`.
- Seen live: a Claude Code and a Codex instance exchanging a tagged question and answer through these entries ([record](verification/2026-11-12-chat-live.md)). The OpenCode and Pi entries follow each harness's documented format and are not yet tried live **[U]**.
- A harness without an MCP entry can run the same operations as shell commands.

| limit | detail |
|---|---|
| idle instance | an instance launched with `--listen` waits after each turn for that long; any other instance gets a message only when it calls `read` or `wait`, or (launched) at its next prompt. Nothing wakes one that sits at its prompt after that |
| security | one user account: any process of that user can read the credential and the harnesses' own session files. Messages and observed text are checked for secrets, which reduces the risk and does not remove it |
| data | in `<data folder>/bus/`, never in a project or a harness store; nothing expires |

### Remote members

A room's members may be local or remote: a model reached over an API joins as one more member
([ADR-0007](adr/ADR-0007-remote-room-members.md), Proposed). It has no tools, no files and no shell:
it reads the room and answers with messages. It is a reviewer or a second opinion, not an agent that
edits; for that, move the session into OpenCode or Pi, which can point at any endpoint. Moving a session
(`hop`, summaries, native compaction, export, import) never calls a remote model.

First describe the endpoint once. The key stays in an environment variable: the profile holds its
name, never its value.

```text
mukade chat endpoints add gpt --protocol openai-chat --base-url https://api.openai.com/v1 --model gpt-5-mini --key-env OPENAI_API_KEY --context-window 400000
mukade chat endpoints add claude --protocol anthropic --base-url https://api.anthropic.com/v1 --model claude-sonnet-4-5 --key-env ANTHROPIC_API_KEY --context-window 200000 --max-output 2048
mukade chat endpoints add local --protocol openai-chat --base-url http://127.0.0.1:8000/v1 --model qwen3-32b --context-window 32768
```

| command | what it does |
|---|---|
| `mukade chat endpoints` | every profile, one JSON line each; `key_set` says whether its variable is set in this terminal, never its value |
| `mukade chat endpoints add <name> …` | add a profile (`--replace` changes one); the name is also the member's default name in a room |
| `mukade chat endpoints remove <name>` | take one out |

| option of `add` | rule |
|---|---|
| `--protocol` | `openai-chat` (Chat Completions: OpenAI and any OpenAI-compatible server, Ollama's `/v1/` included), `openai-responses` (the Responses API) or `anthropic` (Messages). Never guessed from the model's name |
| `--base-url` | the address the protocol's path is joined to, e.g. `https://api.openai.com/v1`; a `/` is added at its end. A credential in it is refused, and not repeated in the error: a user or a password, a key in a known format, a JWT, or a query parameter such as `key`, `api_key`, `token`, `code`, `subscription-key` or `sig`, or one whose value looks like a token. An account, gateway or deployment id in the host or the path (Cloudflare's AI Gateway, Vertex AI, an Azure deployment) is taken. With a key, plain `http` is accepted only to this computer (`localhost`, `127.0.0.1`, `::1`). An `anthropic` base takes no `?query` |
| `--model` | the provider's id for the model. A name ending in `-zero`, `-none`, `-low`, `-medium`, `-high`, `-xhigh`, `-max` or `-minimal`, or holding `::`, is refused: the provider library would send it under another name (`o3-mini-high` would go out as `o3-mini` with a reasoning setting) |
| `--key-env` | the name of the variable that holds the key (`OPENAI_API_KEY`, not `$OPENAI_API_KEY`); leave it out for a server that takes none. `anthropic` needs one. A value that looks like a key (a key's shape, more than 64 characters, or lowercase letters and digits over 24) is refused. `--key`, `--api-key` and `--token` are refused; no error repeats a value typed on the command line |
| `--context-window` | the model's window in tokens, as its provider documents it: mukade never guesses one |
| `--max-output` | the most output tokens of one answer: 1024 by default, at most half the window. A reasoning model spends part of it before it writes: give it several thousand |
| `--output-field` | `openai-chat` only: the name the request gives the output limit, `max_tokens` or `max_completion_tokens`. Left out, the provider library picks `max_completion_tokens` for a model named `gpt-5…`, `gpt-6…`, `o1…`, `o3…` or `o4…` and `max_tokens` otherwise; a gateway's or Azure's alias of a reasoning model (`gpt5-prod`) needs `max_completion_tokens`, or OpenAI answers 400 |

Then put the model in a room, from a terminal where its variable is set:

```text
mukade chat remote gpt --room design
mukade chat remote claude --room design --name critic --role lead --max-replies 3 --listen 600
```

| option | what it does |
|---|---|
| `--room <name>` | the room to join; opened when there is none. The service is started when it is not running |
| `--name <name>` | its name in the room; by default the profile's, or the same with `-2` … `-9` when the room used it already. A room never gives a name twice, so a member started again has a new name: address the one its `joined` line shows. After `-9`, choose one with `--name` |
| `--role <role>` | `peer` (default) or `lead`: a remote member answers with messages, so it is never a worker or an observer |
| `--max-replies <n>` | the answers it gives before it leaves (10 by default) |
| `--max-tokens <n>` | the output limit of one answer (the profile's `--max-output` by default, at most half the window) |
| `--listen <seconds>` | it leaves after this long with nothing addressed to it (3600 by default) |

What it does:

1. It joins with harness `remote`, so `members`, the join event and an export show it as remote,
   and with the member credential, never the host's: what it writes is never the user's.
2. It waits for a message or a signal addressed to it (`@gpt …`). One written to the whole room is
   no reason to call the model: it is read with the next addressed one.
3. It sends the model the room as one conversation: its own earlier messages as its turns, the
   others' as the user's, each headed with the sender, `(the user)` for the host, `to you` when
   addressed to it. It fits the declared window, less the output limit and a margin, counted on an
   estimate measured to be at least what the common tokenizers count (OpenAI's, Qwen, DeepSeek,
   Llama 3, Mistral Nemo, Gemma 3, GLM, gpt-oss): a token for each digit, at least one for each
   word or run of punctuation, a little under half a token for each letter, a token for each
   character of a long word mixing letters and digits (an id, a hash, base64), and what its script
   takes for a character outside ASCII. It counts about 1.8 times what OpenAI counts for English
   and code, more for some scripts: the model then reads less of the history, never more than fits.
   The newest
   message addressed to it is always there (its start cut if it alone is too long), then what came
   after it, then what came before it, newest first; the oldest are left out. Its own answer comes
   right after what it answered, even when another question arrived during the call; its notices
   are not part of it. Every text is masked (`[masked: …]`) where it looks like a credential, and
   loses its control characters. Reasoning the model writes before its answer
   (`<think>…</think>`) is left out, whatever the protocol.
4. It answers the senders with one message, and prints one JSON line on standard output: the event
   it sent, the events it answered, the range of events the model read with the estimate of their
   tokens, and the usage the provider reported (prompt, completion, cached and reasoning tokens).
   mukade computes no cost. A `warning` says when the provider counted fewer than half the prompt
   tokens it counted before for as much text (on the first answer, fewer than an eighth of the
   estimate): the server may have cut the context (Ollama does it silently: raise its context
   length). An answer the provider stopped at the output limit (`"truncated":true`) reaches the room
   with `[the model stopped at its output limit: this answer may be incomplete]` at its end.
   An answer that looks like a credential is not posted (`"status":"withheld"`): the senders get a
   notice. One the room refused otherwise is still reported (`"status":"unsent"`).
5. A 408, 409, 429, 5xx, a timeout or a lost connection is tried again up to three times in all,
   after the `Retry-After` the provider asked for (at most 30 s), else after 2 s and 4 s. When a
   batch cannot be answered, the senders read `<name> could not answer: <reason>`, with the HTTP
   status and never the provider's text. A 400, 413 or 422 for a conversation of at least 512
   estimated tokens may mean it is longer than the model takes: the batch is asked again with half
   of it, at most twice, and the member keeps that limit (`context_limit` and a `warning` on the
   `replied` line: declare the window the model really has). Any other 4xx, a redirect (never
   followed), or three batches in a row that failed, end it (exit 4, `provider_failure`). A call the provider answered
   with no text was paid for: its line has the `usage`, and it counts against `--max-replies`. When
   the model spent the whole output limit before writing (`"reason":"output_limit"`), the senders
   read that `--max-tokens` must be raised.
6. It leaves the room at `--max-replies`, after `--listen`, on Ctrl-C, SIGTERM or SIGHUP (on Windows
   also Ctrl-Break, closing the console, logging off and shutting down). It listens for these from
   its start: one that comes while it joins makes it leave as soon as it has joined. Started with
   SIGHUP ignored (`nohup`) or SIGINT ignored (a background job of a script), it keeps ignoring
   them. A stop that comes within a second of the first is the same one told twice (a closing
   terminal sends SIGHUP twice); a later one does not wait for the leave, and neither does a room
   that does not answer it within 10 seconds. The last line is `{"status":"done","reason":…,"left":…}`:
   `max_replies`, `listen`, `stopped`, `room_closed`, `retired` (the host retired it) or
   `role_changed` (the host made it a worker or an observer: it checks before every call and
   spends nothing then) exit 0; `provider_failure` exits 4; `error`, when the room itself failed,
   exits with that error's code. `"left":false` says it could not leave (the service was stopped
   first): it stays listed in `members` until the host retires it or the room is closed.

| limit | detail |
|---|---|
| what leaves the machine | the room's text, masked, goes to the provider of every remote member in it: everyone in the room should know. The room's members see the `remote` harness in `members` |
| one call per answer | no streaming, no tools, no response format, no temperature, no reasoning setting |
| proxy | `HTTPS_PROXY` and `NO_PROXY` are honoured for a remote host. An endpoint on this computer is reached directly, never through a proxy, so a key sent over plain `http` stays on the machine. The Windows system proxy is not read |
| desktop | the desktop app does not start remote members yet; it shows one in the room like any member |
| verified | an in-process service with a mock provider in the test suite, and the command run on Linux against a mock server. A real provider, the Windows build and a corporate proxy are not yet tried **[U]** |

## 4. Reading the receipt and the manifest

`hop` and `write` print one JSON object. This one is a real run: the Claude Code fixture hopped into
Pi with `--compaction portable` (long paths shortened):

```json
{
  "id": "a7b29d83-3e83-4c9a-87fd-b136eba01dfa",
  "location": "<PI_CODING_AGENT_DIR>/sessions/--…--/2026-10-28T16-00-00-000Z_<id>.jsonl",
  "resume": ["pi", "-p", "--session", "<that file>"],
  "manifest": {
    "source": { "harness": "claude_code", "version": "2.1.311",
                "session_id": "c45db7bc-…", "content_sha256": "df8f8f84d7fd3d21…" },
    "dest":   { "harness": "pi", "version": "1.2.0", "session_id": "a7b29d83-…", "location": "…" },
    "options": { "compaction": "portable", "summary": null, "reasoning": "drop_foreign", "resume_prompt": false,
                 "without_tools": false, "interrupted": "keep" },
    "counts": { "messages_in": 5, "messages_out": 5, "tool_calls": 0, "tools_text_form": 0,
                "reasoning_dropped": 0, "dropped_off_branch": 0, "dropped_interrupted_steps": 0, … },
    "losses": [
      "interrupted_last_turn",
      "the source's compaction summary travels as one user message",
      "the source's own compaction is in the session (kept 49 entries after the boundary, from 5237bfb4-…)"
    ],
    "strict": { "checked": true, "violations": [] }
  },
  "resume_output": null
}
```

| field | what it tells you |
|---|---|
| `id`, `location`, `resume` | the new session's ID, where it was written, and the destination's command to continue it (keep its store variable set when you run it by hand) |
| `resume_output` | the destination's reply, when you passed `--resume-prompt` |
| `counts` | every kind of loss as a number (all of them: [spec §6.3](session-interchange-spec.md#63-manifest-written-with-every-hop)); every number above zero also has a line in `losses` |
| `strict` | the plan was held against the rules a provider API enforces (every tool call answered once, IDs in the allowed pattern, …) **before** writing; a plan that would be refused is not written (exit 4) |
| `source.content_sha256` | the SHA-256 of the **source file's own bytes** |
| `children` | only with `hop --children`: one entry per subagent session written ([Carry the subagent sessions](#carry-the-subagent-sessions)) |

**Audit the loss.**

1. Save the manifest with `--manifest <file>` (the receipt prints it anyway).
2. Read `counts` and `losses`: what was dropped, rewritten, or written as text.
3. Compare `source.content_sha256` with `Get-FileHash -Algorithm SHA256 <file>` (or `sha256sum <file>`)
   to know which exact file was carried.

What the `losses` lines mean:

| line | what happened |
|---|---|
| `interrupted_last_turn` | the source ended on a turn it never finished (the harness was killed, or the turn was interrupted). With no reply at all it travels as a user message alone; what the agent had done before the interruption travels too, unless `--interrupted drop`. Normal |
| `steps of interrupted turns omitted by request, with their tool results (n)` | `--interrupted drop`: the work of the turns the source never finished was left out; their prompts travelled |
| `tool calls and their results omitted by request (n)` | `--without-tools` |
| `reasoning dropped: <reason> (n)` | thinking is replayed only to a provider of the same protocol whose format can hold its signature or encrypted payload; otherwise one line per reason: *the destination's provider protocol is not known; name it with --dest-protocol* (OpenCode, Pi), *made by another provider protocol*, *no signature or encrypted payload to replay it with*, *the destination's format has no place for its payload*, *not carried, as --reasoning drop asks*, *encrypted only, no visible text to write as text*. `--reasoning as_text` keeps it as labelled text instead |
| `reasoning written as labelled text, no longer replayable by a provider (n)` | `--reasoning as_text`: the destination's model can read it, its provider cannot replay it |
| `tool calls written as text, not translated (n, Tool, …)` | the destination has no equivalent tool, or an argument had no counterpart; the call and its result travel as text. Nothing is invented |
| `unanswered tool calls carried as text (n)` | the source never recorded a result for a call (a killed tool); a provider refuses a call without its result, so it travels as text |
| `orphan tool results dropped (n)` · `duplicate tool results dropped, the first answer kept (n)` | a result with no call, or a second answer to one call; a provider would refuse either |
| `tool call ids rewritten to the destination's id pattern (n)` | Anthropic accepts only `[a-zA-Z0-9_-]` IDs; the call and its result were rewritten together |
| `records of an abandoned branch … left behind (n)` | a rewind, an edited prompt, or the earlier file of a Codex paginated thread: only the resumed branch travelled. `--all-branches` carries them as branches (Claude Code, Codex, Pi sources) |
| `messages between a subagent and its parent with no readable text (encrypted by the source), not carried (n)` | Codex keeps most `agent_message` rows encrypted: no text to write. The readable ones travel as user turns |
| `compaction summaries with no readable text (encrypted by the source's provider), not carried (n)` | Codex 0.165 keeps its compaction summary encrypted: no text to write, so it is left out rather than written as an empty message. The history before and after it travels |
| `an unfinished last line of the source left unread (n)` | a hard kill cut the last line mid-write; the rest of the session was read |
| `steps the source aborted or that failed, written as ordinary replies (n)` | the destination cannot mark a step as aborted (Pi can, and does). To leave them out, use `--interrupted drop` |
| `empty steps dropped (n)` · `user attachments dropped (n)` · `structured tool-result blocks flattened to text (n)` | content the destination cannot hold (a PDF, an image toward a text-only result) is counted, never silently dropped. Images are rewritten into each harness's own shape |
| `the source's compaction summary travels as one user message` | `--compaction portable` |
| `the resume prompt did not complete: …` | the session was written but `--resume-prompt` failed (exit 5): see [troubleshooting](#12-troubleshooting) |
| `child <id>: <reason>` | `hop --children`: a subagent session was not carried (`<id>` is the source's), or carried with a loss of its own (the child's own line, prefixed). See [Carry the subagent sessions](#carry-the-subagent-sessions) |

## 5. Choose what travels

### Make a long session smaller

| `--compaction` | the destination receives | model call | commands |
|---|---|---|---|
| `none` (default) | the whole history | none | all |
| `portable` | one handoff message holding the **source's own compaction summary**, then the tail that compaction kept | none | dump, hop |
| `summary` | a summary the source's model writes now; `--keep-turns n` adds the last n user turns verbatim | one, on the source's account | dump, hop |
| `native` | the whole history, plus the destination's own compaction record with a deterministic summary | none | document, hop |

#### `portable`: reuse the source's compaction

*The history is huge but only the recent turns matter.*

```powershell
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --compaction portable
```

- The source must have compacted at least once (a Claude `/compact`, a Pi compaction, a Hermes
  summary row, a dsh `compaction/summary`, …); otherwise
  the hop is refused with a reason, nothing written (exit 2). A Codex 0.165 summary is encrypted, so
  it is refused too.
- The manifest keeps the line `the source's compaction summary travels as one user message` and how
  many entries were kept.

#### `native`: keep everything, add a native boundary

*The imported history is larger than the destination model's useful budget, but nothing should be
removed.* Mukade keeps the whole session and appends the destination's own compaction record with a
deterministic, free summary of the earlier user requests; the destination sends that summary plus the
recent tail, and the older rows stay readable.

```powershell
mukade document opencode codex YOUR_CODEX_THREAD_ID --from-file 'C:\path\rollout.jsonl' --cwd 'C:\work\my-project' --project-id YOUR_PROJECT --model-provider YOUR_PROVIDER --model YOUR_MODEL --compaction native --context-window 1000000 --max-output-tokens 64000 --text-token-factor 1.3333
mukade hop codex YOUR_CODEX_THREAD_ID claude_code --cwd 'C:\work\my-project' --compaction native --context-window 200000
```

| destination | the record written |
|---|---|
| OpenCode | `compaction` with `metadata.keepID` |
| Pi | `compaction` with `firstKeptEntryId` |
| Codex | `compacted` with `replacement_history` |
| Claude Code | `compact_boundary` followed by an `isCompactSummary` row |
| Hermes, DeepSeek Harness, Antigravity | none: `--compaction native` toward them is refused (exit 2); use `portable` or no compaction |

- `--context-window` is required (above zero); `--max-output-tokens` defaults to 16000;
  `--text-token-factor` is optional (a positive number; default chars/3).
- The budget is the smaller of half the window and OpenCode's automatic-compaction ceiling minus room
  for the next turn (`src/native_compaction.rs` `import_budget()`).
- `document` reports the boundary under `native_compaction`; `hop` puts `"compaction": "native"` in
  the manifest. No model is called; `dump` refuses this mode.

#### `summary`: the source's own model writes one

*The session is long, it never compacted, or its summary is encrypted (Codex).* The source harness
summarizes it with its own model, login and configuration, in a run that saves nothing in its store;
the destination starts from that summary.

```powershell
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --compaction summary

# export the summary and import it later, or elsewhere
mukade dump codex YOUR_CODEX_SESSION_ID --compaction summary --output 'C:\work\summary.json'
mukade write opencode 'C:\work\summary.json' --cwd 'C:\work\my-project'
```

| option | effect |
|---|---|
| `--keep-turns 2` | also keep the last two user turns verbatim after the summary |
| `--summary-model <id>` | a cheaper model (default: the session's own) |
| `--summary-timeout <s>` | bounds the run, in seconds above zero (default 300); a value too large for the clock sets no bound |

- Cost: one model call on the source's account. The manifest's `options.summary` says which model
  wrote it, which intent prompt, how long it is and, for Claude Code, what it cost.
- A summary that cannot be written (error, empty reply, deadline) writes nothing (exit 4).
- Refused (exit 2): with `--all-branches` (the summary stands for the branch the source resumes), and
  with `--from-file` unless the source is Pi (only Pi forks a session from a file). A Hermes or
  DeepSeek Harness **source** is refused with its reason: neither has a run that leaves the session
  as it was (`hermes chat --resume` and `dsh --session-id` append the question to it). Use `portable`
  or `native` for those two, or any other source's summary. An Antigravity **source** is refused too
  (`agy -p` always records a conversation) and has no summary of its own for `portable`: hop it
  whole, or use `native`.
- If OpenCode's fork could not be deleted, `dump` prints on stderr
  `the summarizing run left a fork in the source store: run <command>`.

#### Choose what the summary emphasizes

`--intent <name>` selects a prompt for the source model. It implies `--compaction summary`, so the
destination receives the summary alone unless `--keep-turns` adds turns. It changes only the summary
prompt. `dump` and `hop` take it.

1. See the prompts: `mukade intents`.
2. Pick one:

   ```powershell
   mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --intent review
   mukade dump codex YOUR_CODEX_SESSION_ID --intent analyze --output 'C:\work\summary.json'
   ```

3. To add your own, save `<name>.md` in `intent-prompts`: `security.md` is `--intent security`.

- Shipped: `generic`, `continue`, `execute`, `review`, `analyze`, `brainstorm`, `plan`. `generic.md`
  is used when `--intent` is omitted.
- The prompts are plain `.md` files in `intent-prompts` beside the executable ([section 10](#10-where-its-files-go));
  edited or added files are picked up by the next run. A host may set an absolute `MUKADE_INTENT_DIR`
  to keep them elsewhere.
- A prompt is plain text, its whitespace folded to one line.
- A Windows `.cmd` launcher can receive only ASCII letters, digits, spaces and `.,;:()`; any other
  prompt is refused before the harness starts. Name the harness's native executable to use accents
  or richer punctuation.

### A session with interrupted turns

*You stopped the agent mid-answer, or the harness was killed, and the session holds half-done work.*
A session whose turns were **all** interrupted is exported like any other, with every prompt and
whatever the agent had written or run before each interruption.

| `--interrupted` | what is written |
|---|---|
| `keep` (default) | every turn as the source holds it |
| `drop` | finished turns whole; of an interrupted turn, the prompt alone (it is yours, and complete) |

`hop`, `write` and `document` take it; another value, or another command, is refused before a store
is read (exit 1).

```powershell
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --interrupted drop
# start the last request again in the destination, without the half-written answer
mukade hop codex YOUR_CODEX_THREAD_ID claude_code --cwd 'C:\work\my-project' --interrupted drop --resume-prompt 'Start again from my last request.'
```

| a turn in the source | `keep` | `drop` |
|---|---|---|
| finished | prompt, replies, tool calls and results | the same |
| interrupted while the model was answering | prompt and the cut-off reply. Pi marks it `aborted`; another destination writes an ordinary reply, counted in `aborted_steps_as_replies` | the prompt |
| interrupted after tools had run | prompt, calls and results | the prompt |
| interrupted before anything was written | the prompt | the prompt |

**How a turn is known to be interrupted.** Mukade does not guess: it reads the sign the source wrote.

| source | the sign |
|---|---|
| Claude Code | the user row `[Request interrupted by user]`, or `[Request interrupted by user for tool use]` beside a tool result |
| Codex | the `<turn_aborted>` message and the `turn_aborted` event |
| OpenCode | an assistant row with no `finish`, or `finish: "aborted"` |
| Pi | an assistant message with `stopReason: "aborted"` |

These markers are the harness's words: never written into the destination as a prompt, in either mode.

**Check what was left out.** The manifest states the mode, counts the steps and adds a loss line (a
hand-made Codex rollout of two interrupted turns, hopped with `--interrupted drop --manifest <file>`):

```json
"options": { "compaction": "none", "summary": null, "reasoning": "drop_foreign",
             "resume_prompt": false, "without_tools": false, "interrupted": "drop" },
"counts":  { "messages_in": 5, "messages_out": 2, "dropped_interrupted_steps": 2, … },
"losses":  [ "steps of interrupted turns omitted by request, with their tool results (2)",
             "interrupted_last_turn" ]
```

`messages_out` is the two prompts. `interrupted_last_turn` is still stated: the source did end on a
turn it never finished.

What it does not do:

- **A process killed while the model was answering leaves no sign** in a Claude Code or Codex file:
  that reply reads as an ordinary one, and `drop` keeps it. (A turn killed before anything was
  written is a prompt alone.)
- **A document made by `dump` keeps each reply's end but not the markers**, so `write --interrupted
  drop` sees the turns whose last reply was cut, not those interrupted right after a tool answered.
  `hop` reads the source itself and sees both: prefer it.
- **A summary is not rewritten**: turns folded into the summary (`--compaction portable` or
  `summary`) are the summary's; the option acts on the turns that travel as they are.
- It is not a `dump` or `list` option; the desktop app's hop dialog has it as Unfinished turns.

### A session that was rewound or branched

*You rewound in Claude Code, edited a prompt, or navigated back in Pi's `/tree`.* By default Mukade
reads the selected branch: abandoned turns do not become history in the destination, stay in the source
untouched, and are counted (`dropped_off_branch`); `--all-branches` carries them (below). Pi's `branch_summary`, `bashExecution`,
`custom_message` and `context_edit` entries reach the destination the way Pi shows them to its model.

**Claude Code: how the branch is chosen.** By the `last-prompt.leafUuid` checkpoint when present
(a later continuation or a new user branch can supersede it), else the last non-sidechain user or
assistant row; parent links and compaction metadata give the order. Missing parents, cycles,
duplicate UUIDs, contradictory compaction metadata and ambiguous records are refused, not assigned
to a branch. Rules and refusals: [spec §2.1](session-interchange-spec.md#21-claude-code-21311) and
[the Claude Code page](harnesses/claude-code.md#how-mukade-reads-it). Real automatic compaction and
rewind are still to be verified against Claude Code itself ([next.md](../next.md)).

**Codex Desktop 0.165: a thread over several files.** Such a thread is an earlier file plus a page
that continues from part of it (redone again, a further page continues from the previous one). Mukade
reads it as Codex resumes it: each earlier file up to the point the next continues from, then the
latest page; what the earlier files hold past those points is left behind and counted. A
`thread_rolled_back` event (a backtrack in the TUI) is read as Codex replays it: the last `num_turns`
user turns, with what followed them, are an abandoned branch, left behind and counted.

**Carry every branch: `--all-branches`.** On `dump`, `hop` or `document`, for a Claude Code, Codex or Pi
source (any other source is refused, exit 2). The session's `entries` stay the path the harness resumes;
each abandoned branch travels as a **branch** that names the entry it left from. What each source calls one:

| source | a branch is |
|---|---|
| Claude Code | rows off the resumed path of the `parentUuid` tree (a rewind, an edited prompt) |
| Pi | entries off the resumed path of the `parentId` tree (`/tree`) |
| Codex | the turns a rollback dropped, and what an earlier file of a redone thread holds past the cut |

`dump` writes them in the document: `branches: [{from, messages}]`, `from` the id of the message the
branch leaves from (`null`: before the first), absent when there are none; `write` reads them back.
What a destination does with them:

| destination | branches |
|---|---|
| Claude Code | one file, every row naming its `parentUuid`; each branch is written right after the row it leaves from, and the resumed path ends the file, so `last-prompt` and "newest row" name the same leaf |
| Pi | one file, `id` / `parentId` entries laid out the same way; the last entry is the leaf, so a branch that leaves after the resumed path's last message is left out (written last, it would be the one Pi resumes) |
| Codex | the branch is written, then undone by a `thread_rolled_back` of its user turns, so Codex resumes the path. Only a branch that starts at a user turn can be undone that way; another is left out |
| OpenCode, Hermes, DeepSeek Harness, Antigravity | none: one conversation, every branch left out |

A branch is written only if, with the path it shares, it would pass the same checks as the whole
conversation (every call answered once, no foreign reasoning). One that would not, or that leaves
from a record the session does not hold, is left out. The manifest counts them:
`counts.branches_kept` and `counts.branches_dropped`, with one loss line when any is dropped.
Without `--all-branches` nothing changes: the records of an abandoned branch are
`dropped_off_branch`. `--compaction native` and `summary` do not go with branches (native writes
none; summary refuses the flag).

```powershell
mukade dump claude_code YOUR_CLAUDE_SESSION_ID --all-branches --output C:\work\tree.json
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --all-branches
mukade hop codex YOUR_CODEX_THREAD_ID claude_code --cwd 'D:\Projects\my-project' --all-branches
```

**A fork** (a session copied from another: Claude Code `/branch`, Codex fork, OpenCode fork, Pi
`/fork`) is a session of its own: `list` shows its origin (`parent`, `kind: fork`), a hop writes a
self-contained copy and the manifest names the origin (`source.parent`, `source.parent_kind`). The
fork is linked to its origin's copy when the origin was hopped into the same destination store
first (the [hop registry](#the-hop-registry)):

| destination | link written |
|---|---|
| Claude Code | `forkedFrom: {sessionId, messageUuid}` on every row the fork shares with the origin's copy, naming that copy and its row, as `/branch` writes it |
| Pi | the header's `parentSession`: the origin copy's file, as `/fork` writes it |
| Codex, OpenCode, Hermes, DeepSeek Harness, Antigravity | none yet: the manifest names the origin |

The shared rows are found by content: the blocks of the fork's plan that are the same, from the
first, as those of the origin's copy. `manifest.dest.parent` names the copy linked to. A fork whose
origin was not hopped there (or was hopped after it) is not linked, and `losses` says so; a written
session is never changed later to add a link.

### Subagents and what they reported

*The agent started subagents (Claude Code `Agent`, Codex `spawn_agent`, OpenCode `subagent`).* A hop
carries the session itself: its spawn calls travel as text, and each report the parent's model
received travels where it was received — a call's result stays its result, a report that arrived
on its own is a user turn:

| harness | the report in the parent |
|---|---|
| Claude Code | the `Agent` call's result (a foreground subagent); the `<task-notification>` that announces a background one, a plain row or an `attachment` row |
| Codex | an `agent_message` with readable text; an encrypted one is counted (`dropped_subagent_messages`) |
| OpenCode | the `synthetic` message with `metadata.source: "subagent"` |

A report on an abandoned branch (a rewind) is left behind with that branch and counted in
`dropped_off_branch`. A subagent's own transcript is a session of its own: `list --children` finds
it, `dump` and `hop` take it by its id ([Subagent sessions](#subagent-sessions)). The desktop app does not
resume a Claude Code subagent: Claude Code resumes sessions, not their subagents; it names the
parent to resume instead.

#### Carry the subagent sessions

`--children` on `dump` and `hop` carries every readable subagent session of the session, at any
depth. Without it nothing changes. The desktop app's hop dialog has it as Subagents (carry or leave), offered
when the session has subagent sessions ([desktop guide](desktop.md)).

| | |
|---|---|
| `dump --children` | the document gets `children`: one full document per child, nested as the children hang (a child's own children sit in its `children`). A child that could not be read is named in `children_lost`, one `<id>: <reason>` each. `--from-file` cannot go with it: children are found in the store |
| `hop --children` | the session is written first, then each child as a session of its own, parents before children, in the order their spawn calls came in the parent; a spawn call unknown comes after those known |

What `hop --children` writes, per destination:

| destination | each child is | link to the parent |
|---|---|---|
| OpenCode | an imported session | `info.parentID`: the parent is imported first |
| Claude Code | `subagents/agent-<agentId>.jsonl` and its `.meta.json` in the folder of the parent's id; layout and fields: [Claude Code page, "Writing subagent sessions"](harnesses/claude-code.md) | the folder; its id is `<parent-id>.<agentId>`, the id `list --children` shows |
| Codex | a rollout of its own | none: Codex records no link a writer can make; the manifest is the only record |
| Pi | a session file of its own | none: Pi's `parentSession` means fork, not spawner |
| Hermes | an import of its own (about a minute each) | none: the import has no field for a spawner |
| DeepSeek Harness | a log of its own | none |
| Antigravity | a conversation of its own | none |

- **Same pipeline, same options.** A child is read, planned and written like the session:
  `--reasoning`, `--without-tools`, `--tool-map`, the destination facts. `--dest-id`, `--dest-path`,
  `--metadata-file`, `--resume-prompt` and `--expect-sha256` are the session's alone; a child gets a
  new id every run, so a repeated hop writes its children again (a new copy of the session takes new
  copies of its children; the session's notice names the earlier copy).
- **Compaction.** `--compaction native` applies to each child (it is deterministic); `portable` and
  `summary` are the session's alone, and a child travels whole (`compaction: "none"` in its entry).
- **The session names its children.** A spawn call written as text gets one more line, `→ <id>`:
  the destination session of the child it started. A call written as a tool call of the destination
  (`--tool-map`) names it through Claude Code's `toolUseId` instead.
- **A child that cannot be read** (a Claude meta.json with no transcript, a Codex thread whose rollout
  is gone, a Claude child that continues a sibling's transcript) is a `child <id>: <reason>` line in
  `losses`; the hop goes on.
- **A child that cannot be written** stops the children there: the session stays written, the later
  children are lost lines (`not written, an earlier child failed`), the receipt is printed, `--manifest`
  is saved and the exit code is 5.
- **A child that inherits context** (a Claude `fork` agent, a Codex thread forked from its parent)
  is written with what its own file holds; its entry has `inherits_context: true`.

`manifest.children`, one entry per child written:

| key | holds |
|---|---|
| `source_id` | the child's id in the source |
| `dest_id`, `dest_path` | its id and file (or database) in the destination |
| `link` | `native` (OpenCode, Claude Code) or `none` (Codex, Pi, Hermes, DeepSeek Harness, Antigravity) |
| `depth` | 1 for a child of the session, 2 for a child of a child, … |
| `compaction` | how it was written: `none` or `native` |
| `inherits_context` | `true` when the child starts from its parent's conversation, which its file does not hold |

The receipt on stdout is unchanged; one line per child goes to stderr:
`child <source id> -> <destination id> (linked to its parent)`.

```powershell
mukade hop claude_code YOUR_CLAUDE_SESSION_ID opencode --children --cwd 'C:\work\my-project' --project-id YOUR_PROJECT --model-provider YOUR_PROVIDER
mukade dump codex YOUR_CODEX_THREAD_ID --children --output C:\work\session.json
```

### Leave out tool calls

`--without-tools` on `hop`, `write` or `document` omits the historical calls and their results; the
manifest records `options.without_tools`, `tools_omitted` and the loss. `dump` and `list` do not take it.

### Tool calls and reasoning: what is converted, and when

**Tool calls** are translated to the destination's own tool when a session is written (`write`,
`hop`, `document`), by the rules of [`tool-conversion-tables.md`](tool-conversion-tables.md). One with
no equivalent travels as text, with its arguments, and is counted (`tools_text_form`).

**Shell calls** keep their dialect: the command is never rewritten (`src/tools.rs` `other_dialect()`).

- Toward Codex, OpenCode, Pi and DeepSeek Harness a shell call is translated only when the destination runs a shell of
  its dialect: the one `--dest-shell` names (`bash`, `sh`, `zsh`, `dash`, `ksh` or `posix` for
  POSIX, `powershell` or `pwsh` for PowerShell), else the one the destination's own configuration or
  platform names for the project the session is filed under
  ([per destination](tool-conversion-tables.md#41-shell)). `--dest-shell none` names no dialect:
  every such call travels as text. DeepSeek Harness runs `pwsh` on Windows and `bash` elsewhere.
- Toward Hermes no call is translated: its import keeps no tool call, so every call travels as text with
  its arguments and its result.
- Toward Claude Code a POSIX call becomes `Bash`, a PowerShell call `PowerShell` where the
  installation runs that tool ([how mukade tells](harnesses/claude-code.md#the-powershell-tool)),
  else text. That is the offered set, not a dialect: `--dest-shell` does not change it, `none`
  included.

**Reasoning (chain of thought) is not converted**, because it cannot be: a block has visible text
and an opaque part (a signature over the text, or a provider-encrypted payload) that only the
protocol that produced it can read back, and mukade never edits or makes up. `--reasoning` decides
what happens to each block:

| `--reasoning` | what happens |
|---|---|
| `drop_foreign` (default) | kept **natively** when the destination speaks the same protocol and its format has a place for the opaque part; otherwise dropped and counted (`reasoning_dropped`), with the reason in `losses` |
| `as_text` | written as visible text before the answer it led to, labelled `[earlier reasoning, not replayable]`: the destination's model can read it, but it is no longer reasoning to its provider; counted (`reasoning_as_text`). A block with no visible text (encrypted only) is dropped |
| `drop` | never carried |

Where the opaque part fits (`src/policy.rs` `payload_fits()`):

| destination | takes |
|---|---|
| Claude Code | a signature (`thinking`) or an encrypted payload (`redacted_thinking`) |
| Codex | an encrypted payload only |
| Pi | a signature, or an Anthropic encrypted payload, written as a `redacted: true` thinking block |
| OpenCode | either |
| Hermes, DeepSeek Harness, Antigravity | nothing: reasoning text is carried (dsh) or dropped (Hermes's import and Antigravity's writer have no place for it, unless `--reasoning as_text`); a signature or encrypted payload never |

**OpenCode, Pi, Hermes and DeepSeek Harness** speak whatever provider they are configured with, so their protocol is unknown and
**by default every reasoning block toward them is dropped**. Name the protocol to keep blocks of the
same protocol:

```powershell
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --dest-protocol anthropic-messages
```

- `--dest-protocol` is `anthropic-messages`, `openai-responses` or `openai-chat` (also accepted:
  `anthropic`, `claude`; `openai`, `responses`, `codex`; `chat`, `chat-completions`,
  `openai-completions`). Without it, Claude Code is `anthropic-messages` and Codex `openai-responses`.
- Name the protocol the destination's provider really uses: mukade takes it on trust. The strict
  check refuses a block of one protocol carried into another (exit 4) but compares against this value,
  so it cannot tell that the value itself is wrong.

## 6. Host and automation options

**Use it from a program.** Mukade is a library first: `mukade::hop(&HopRequest { … })` does what the
command does, with typed errors (`HopError::ResumeFailed` carries the written session's receipt).
`HopRequest.all_branches` is `--all-branches` (refused with a summary from the source's model, as
the CLI refuses it); `mukade::hop::reads_all_branches(harness)` says whether a source can take it,
without reading anything, so a host offers the option only there: the desktop app's `all_branches` on each
installation.
A host that shows or searches a session it cannot afford to hold whole asks the reader for less:
`Reader::overview` (one session's listing row, from the two ends of its file), `Reader::read_clipped`
(the full read with every string longer than a limit cut, never refused for size; past 16 MiB the file
is decoded one record at a time) and `Reader::read_streamed` (the full entries, one at a time).
Claude Code, Codex and Pi have their own; the others read whole. The chat service is the cargo feature
`chat` (default on), its [remote members](#remote-members) the feature `remote` (default on, with
`genai` and the operating system's TLS); `default-features = false` leaves the readers and writers.
[ADR-0004](adr/ADR-0004-size-agnostic-session-reads.md).
See the [README](../README.md#rust-library).

| option | rule |
|---|---|
| `--expect-sha256 <hash>` | `hop` only; 64 hex digits. Checks the captured source fingerprint before writing or starting a source-model summary; a mismatch is refused (exit 2). It covers the selected source in its entirety: an appended file changes it |
| `--dest-id <id>` | reserves the destination session ID: `ses_<id>` for OpenCode, a UUID for Claude Code, Codex, Pi and Antigravity (one its store does not hold), `session-<uuid>` (or a UUID) for DeepSeek Harness. Hermes refuses it: Hermes allocates the id |
| `--dest-path <path>` | reserves the destination file itself, for the file-based destinations (Claude Code, Codex, Pi). Hermes (a database), Antigravity (named by its id) and DeepSeek Harness (found by id and project folder) refuse it (exit 2). Absolute, inside the destination root, free of `..`. OpenCode refuses it (exit 2): its native import allocates the file. `hop` checks it before reading the source, so a refused path runs nothing, a summarizing model included |
| `--dest-agent <name>` | OpenCode only: the primary agent (every other destination refuses it) |
| `--metadata-file <path>` | OpenCode only: a JSON object stored as session metadata; at most 1 MiB; protect it like the session |
| `--tool-map <path>` | explicit bindings instead of the destination catalog's defaults (below) |
| `--dest-shell <s>` | the shell the destination runs, over the one mukade reads from its configuration; `none`: no dialect (shell calls into Codex, OpenCode and Pi as text; Claude Code's offered set unchanged). Decides whether shell calls are translated ([section 5](#tool-calls-and-reasoning-what-is-converted-and-when)), and is recorded where the destination records one |

- **OpenCode IDs and metadata.** When supplied, `OPENCODE_DB` must name the destination explicitly:
  mukade checks the resulting ID and metadata there after the native import. If the process fails or
  the check cannot confirm the write, exit 5 reports an uncertain result and its ID; inspect the
  destination before retrying.
- **Retrying safely.** State both `--dest-id`/`--dest-path` and `--expect-sha256`, so the second run
  lands on the same destination, and only while the source is unchanged.
- **Tool map file.** A JSON array of `[source, destination, original, mapped]` tuples: two tool names
  (1 to 256 characters) and the two JSON objects the conversation holds and the destination should
  receive. At most 4096 entries and 1 MiB; a malformed map is refused before anything is written.

## 7. Stores and executables

| Harness | CLI name | Store/config variable | Executable flag | Executable environment variable |
|---|---|---|---|---|
| Claude Code | `claude_code` | `CLAUDE_CONFIG_DIR` | `--claude-exe` | `MUKADE_CLAUDE_EXE` |
| Codex CLI | `codex` | `CODEX_HOME` | `--codex-exe` | `MUKADE_CODEX_EXE` |
| OpenCode | `opencode` | `OPENCODE_DB` (database file), plus its applicable `XDG_*` settings | `--opencode-exe` | `MUKADE_OPENCODE_EXE` |
| Pi | `pi` | `PI_CODING_AGENT_DIR` | `--pi-exe` | `MUKADE_PI_EXE` |
| Hermes Agent | `hermes` | `HERMES_HOME` (the folder holding `state.db`) | `--hermes-exe` | `MUKADE_HERMES_EXE` |
| DeepSeek Harness | `deepseek_harness` | `DSH_HOME` (the folder holding `sessions/`) | `--dsh-exe` | `MUKADE_DSH_EXE` |
| Antigravity CLI | `antigravity` | `MUKADE_AGY_HOME`, mukade's own (the folder holding `conversations/`; agy has no variable) | `--agy-exe` | `MUKADE_AGY_EXE` |

**Stores.**

- Claude Code, Codex, Pi, Hermes, DeepSeek Harness and Antigravity CLI require an explicit root, even for standard
  installations (an empty variable is no root). Hermes's own home is `%LOCALAPPDATA%\hermes` (Windows) or `~/.hermes`; dsh's is `~/.dsh`.
- OpenCode: `list opencode` needs an explicit `OPENCODE_DB` or `--root`; without one it refuses with
  `OPENCODE_DB is not set: no OpenCode store to list`. The OpenCode processes mukade starts
  (`session export`, the import, a resume) get `OPENCODE_DB` when set, and otherwise run with the
  variable removed, against OpenCode's own configured store: supply the database and environment
  when isolation matters.
- `--root` changes the selected harness's store for `list`, `dump` or `write`. For `hop` it applies to
  the **source**, including when both ends use the same harness; the destination is its variable, or
  `--dest-root`.
- For OpenCode, an existing directory passed as `--root` means its `opencode.db`; a file path is used
  as-is.
- `--root` and `--dest-root` take a store, or a folder that holds one installation: a path that is
  not a store is scanned as `mukade scan` would and must hold exactly one installation (of the
  harness named, when one is); several are refused with the list of their stores. A path that holds
  nothing is still used as the store of a named harness: a destination store can be empty.
- Without a harness name, `--root` infers it from the directory's own layout when exactly one
  harness is recognized, or from the only installation below it.

**Executables.**

1. An override points to the **launcher or executable**, not its installation directory.
2. Resolution order: the `--<harness>-exe` flag, then `MUKADE_*_EXE`, then `PATH` (`.cmd` launchers
   included), then the platform locations in [`catalog/harnesses.json`](../catalog/harnesses.json),
   then the bare command name. `mukade harnesses` shows which one it resolves.
3. An explicitly configured executable is also put into the returned resume command.
4. OpenCode as the **source**: its export reader uses `MUKADE_OPENCODE_EXE` or default resolution,
   not the `--opencode-exe` flag. The flag applies to OpenCode as a destination.

**`--dest-root`: a hop into a named installation.** Its executable, the one `scan` reports beside the
store, writes the session and appears in the resume command; an explicit `--<harness>-exe` still wins
over it (and over `MUKADE_*_EXE` and `PATH`). Into a portable JanuraCode:

```powershell
mukade hop claude_code YOUR_CLAUDE_SESSION_ID opencode --dest-root 'D:\Apps\JanuraCode' --cwd 'C:\work\my-project'
```

- The destination's model and provider come from the installation's own configuration when it keeps
  one beside its store: an OpenCode database in an XDG data layout (`<root>\share\opencode\opencode.db`)
  is configured by `<root>\config\opencode\opencode.json`, a Codex home by its `config.toml`. When
  that file exists it alone answers; otherwise `OPENCODE_CONFIG` and `XDG_CONFIG_HOME` apply.
  `--model-provider` and `--model` win over both.
- A database with no session for the source's folder yet cannot name its project: pass `--project-id`
  for that first hop.
- Only `OPENCODE_DB` is set for the import itself, as for any OpenCode destination: the engine runs
  with the `XDG_*` configuration of the shell that runs mukade.

**Resume.**

- A `--resume-prompt` runs the destination with its store variable set to the root the session was
  written to, from the destination's working directory (`--cwd`, or the source's recorded one, which
  must exist on this machine).
- A resume command you run later by hand does not inherit that: set the destination's variable in
  that shell first (for OpenCode also `XDG_*` and `OPENCODE_CONFIG` where needed: a database path
  alone does not isolate completely).
- Refused before anything is written: a resume prompt that starts with `-` (every harness CLI would
  read it as an option), and one with line breaks when the destination's executable is a `.cmd`
  launcher, which cannot take them.

**Deadlines.** Every harness process mukade starts, except the desktop app's resume in a terminal, runs with
a deadline; one that outlives it is stopped **with everything it started** (an MCP server, a shell):
Windows `taskkill /T`, elsewhere a walk of the process tree (`src/exe.rs` `kill_tree()`). A detached
daemon is not found. A timeout too large for the clock sets no deadline.

## 8. Per-harness notes

A harness kept in a folder of its own (`D:\portable\…`, a USB stick) needs its store variable and
`--<harness>-exe` (that concerns the **harness**; mukade needs only its executable). Each harness
has a reference page (install, store, compaction, tools, hooks): [`docs/harnesses/`](harnesses/). The
examples above work for any pair; what changes per harness:

| harness | store variable, resume | destination flags | also |
|---|---|---|---|
| Claude Code | `CLAUDE_CONFIG_DIR`, kept set for `resume` | `--claude-exe` | mukade sets up no install or authentication |
| Codex CLI | `CODEX_HOME`, kept set for `resume` | `--codex-exe`, `--dest-version` | `list` includes archived threads |
| OpenCode | `OPENCODE_DB` plus `XDG_*`, kept set for `resume` | `--opencode-exe`, `--project-id`, `--model-provider`, `--model` | reads a source with `opencode session export … --standalone`; imports with `--standalone` |
| Pi | `PI_CODING_AGENT_DIR`, kept set for `resume` | `--pi-exe` (a `.cmd` launcher works) | a separate agent directory does not prove every resource Pi reads is isolated |
| Hermes Agent | `HERMES_HOME`, set for the import and for `resume` | `--hermes-exe` | a destination only through `hermes sessions import`: tools travel as text, the id is Hermes's, the import takes about a minute |
| DeepSeek Harness | `DSH_HOME` | `--dsh-exe` (a `.cmd` launcher works) | the log is written by mukade; resume from the session's own folder |
| Antigravity CLI | `MUKADE_AGY_HOME`, set to agy's own `~/.gemini/antigravity-cli` | `--agy-exe`, `--dest-id` | tools travel as text; resume from the project folder ([harness page](harnesses/antigravity.md)) |

**Every harness is a destination.** How each is written:

| destination | written by | id | tools | native compaction | resume in the receipt |
|---|---|---|---|---|---|
| Claude Code | mukade, a JSONL file | UUID | translated | ✅ | `claude -p --resume <id>` |
| Codex CLI | mukade, a rollout file | UUID | translated (`exec_command` only) | ✅ | `codex exec resume <id>` |
| OpenCode | `opencode import` of an interchange document | `ses_…` | translated | ✅ | `opencode run --standalone --session <id>` |
| Pi | mukade, a JSONL file | UUID | translated | ✅ | `pi -p --session <file>` |
| Hermes Agent | `hermes sessions import` of a Claude-shaped file | Hermes's own | text form only | ❌ refused | `hermes chat -Q --resume <id> -q` |
| DeepSeek Harness | mukade, a zstd log | `session-<uuid>` | translated (files, search, fetch, shell) | ❌ refused | `dsh --profile headless --session-id <id>` (add a task) |
| Antigravity CLI | mukade, a SQLite conversation | UUID | text form only | ❌ refused | `agy --conversation <id> --output-format json -p` (add a prompt) |

A harness in its own folder, as destination:

```powershell
$env:CLAUDE_CONFIG_DIR = 'D:\portable\claude\config'
$env:PI_CODING_AGENT_DIR = 'D:\portable\pi\agent'
mukade hop pi YOUR_PI_SESSION_ID claude_code --cwd 'C:\work\my-project' --claude-exe 'D:\portable\claude\bin\claude.exe'
```

### Claude Code

Claude Code names a project's folder by its own rule (every character outside `[a-zA-Z0-9]` becomes
`-`; a name past 200 characters is cut and suffixed with a hash); mukade follows it
([Claude Code page](harnesses/claude-code.md)).

### Codex CLI

- `list codex` marks the threads archived with `codex archive` (rollouts in
  `$env:CODEX_HOME\archived_sessions`) `"archived": true` ([Archived sessions](#archived-sessions));
  `dump` and `hop` read them like any other.
- Codex requires a destination CLI version in its session metadata. Mukade asks the chosen
  executable's `--version`; if that cannot be done or parsed, supply it: `--dest-version 0.164.0`
  (your version).
- Mukade reads `model_provider` from `$env:CODEX_HOME\config.toml` when available; `--model-provider`
  states it explicitly. Only the top-level `model_provider` key counts, not a profile's or a provider
  table's.
- **Chats hosted by ChatGPT.** The desktop app also lists chats whose conversation lives on ChatGPT. Those
  whose project has a local folder are listed `unreadable`: `dump` and `hop` refuse them (exit 2), and
  [`work`](#mukade-work) and [`handoff`](#mukade-handoff) are how you get at what they left. Their text
  is not read ([Codex page](harnesses/codex.md#chats-hosted-by-chatgpt)).

**Threads of the Codex Desktop app (0.165).** The ID in a `codex://threads/<id>` link is the thread ID
mukade takes: `mukade hop codex 01a181e2-4cd9-7c63-82b8-f75e3d6bb172 claude_code --cwd 'D:\Projects\daodan'`.
What to expect:

- **Several files**: read as Codex resumes it; `--all-branches` carries the earlier files' abandoned turns as
  branches ([rewound or branched](#a-session-that-was-rewound-or-branched)).
- **Encrypted compaction**: `--compaction portable` is refused (exit 2) and a whole-history hop leaves
  the summaries out, counted. A long thread is therefore carried whole: a 17.8 MB thread became a
  4.1 MB Claude Code session of several hundred thousand tokens, which only a model with a very large
  context can resume. Every message in a resumed session reads the whole context first: the first one
  costs that much, or makes Claude Code compact before answering.
- **Code mode**: most tool calls are one `exec` script each. A script of only literal
  `text(await tools.<name>(<literal>));` statements is read as the calls it made, each translated like
  any other (`split_code_mode()`; `apply_patch` becomes a write or edit); any other script stays one
  call in text form. On 34 real rollouts (Codex 0.167), 725 of 981 scripts were split
  ([verification](verification/2026-11-11-codex-code-mode.md), [rule](tool-conversion-tables.md#5-reading-codex-desktop-code-mode-exec)).
- **PowerShell shell calls**: such rollouts declare PowerShell, so their shell calls translate only
  toward a destination that runs PowerShell, Codex on Windows included
  ([section 5](#tool-calls-and-reasoning-what-is-converted-and-when)).
- **Reasoning** is OpenAI's: dropped toward any other provider, counted.
- **Subagents**: their messages to the main agent are left out on purpose (encrypted, readable only by
  OpenAI); the main agent's messages to them travel as text with that content replaced by
  `<encrypted by the source's provider, N chars>` ([Codex page](harnesses/codex.md#how-mukade-reads-it)).
- **Model warning in Claude Code**: resuming prints `Session model gpt-… could not be restored …
  using claude-…`: the rows name the model that wrote each reply, which Claude Code does not know.
  Expected; nothing to fix.

### OpenCode

`list opencode` needs the database via `OPENCODE_DB` or `--root`, reads it without starting OpenCode,
and includes top-level archived sessions (`--archived false` leaves them out). Set the `XDG_*`
variables your installation uses in the shell as well, if applicable.

**A custom OpenCode destination.** The database, configuration, XDG directories and executable must
belong to the intended installation; the project ID, provider and model must already be valid for it.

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
  are faster ([Speed](#9-speed)).
- The receipt's `location` names the database the session was imported into (`OPENCODE_DB`), or
  says it went to OpenCode's configured store: use the returned ID with that store.
- **A custom OpenCode source:** set `MUKADE_OPENCODE_EXE` ([section 7](#7-stores-and-executables)).

### Pi

- The new session goes below `PI_CODING_AGENT_DIR\sessions`, in the folder Pi itself would use for the
  project; the receipt's `resume` holds the chosen launcher and the session file path.
- Verify that Pi installation's provider credentials and configuration separately.
- Sessions written this way were run against Pi 1.2.0 and 1.4.0
  (`docs/verification/pi-session-and-reasoning-verification.md`).

### Hermes Agent

- **Source.** `list hermes` reads `<HERMES_HOME>/state.db` read-only, without starting Hermes; it
  lists what Hermes's own `sessions list` lists: the sessions of the sources `oneshot`, `tool` and `kanban`
  (finite runs, integrations, workers) are left out, and `list --children` and the desktop app add them; any
  is readable by id. A store older than schema 32 is refused, naming it.
- **Destination.** mukade runs `hermes sessions import --from claude` on a file it writes, then deletes
  the file. That keeps user and assistant text only: every tool call and result is text inside the
  turns, no model or reasoning is recorded, and an image is `[image]`. Refused: `--dest-id`,
  `--dest-agent` and `--metadata-file` (exit 1, a command-line mistake: the same as for any destination
  that does not take them); `--dest-path` and `--compaction native` (exit 2, unsupported).
- **Resume.** The receipt's command is `hermes chat -Q --resume <id> -q`; interactively `hermes --resume <id>`.
  `--resume-prompt` runs it with `HERMES_HOME` set to the store written to.
- **Slow.** The import starts Hermes's gateway: about a minute per session, and per child with `--children`.
  An import that failed or did not confirm may still have written: exit 5 names `state.db`; look with
  `hermes sessions list` before retrying.

```powershell
$env:HERMES_HOME = "$env:LOCALAPPDATA\hermes"
mukade list hermes
mukade dump hermes YOUR_HERMES_SESSION_ID --output C:\work\session.json
mukade hop hermes YOUR_HERMES_SESSION_ID claude_code --cwd 'C:\work\my-project'      # out of Hermes
mukade hop claude_code YOUR_CLAUDE_SESSION_ID hermes --cwd 'C:\work\my-project'      # into Hermes
```

Details and verification: [Hermes Agent page](harnesses/hermes-agent.md).

### DeepSeek Harness

- **Source.** `list deepseek_harness` walks `<DSH_HOME>/sessions/**/session.v4.jsonl[.zstd]`, decoding
  the zstd frames itself (no `dsh` needed). Only format 4 is read; a torn tail is dropped and noted.
- **Destination.** mukade writes a v4 log in the folder `dsh` derives from the id and the cwd. The id
  is `session-<uuid>` (`--dest-id` takes that or a UUID); `--cwd` must be an absolute folder. Refused:
  `--dest-agent` and `--metadata-file` (exit 1), `--dest-path` and `--compaction native` (exit 2).
- **Resume.** `dsh` has no terminal UI, so the receipt's command is headless and needs a task:
  `dsh --profile headless --session-id <id> "<task>"`, run from the session's cwd. The desktop app says so
  instead of opening it.

```powershell
$env:DSH_HOME = "$HOME\.dsh"
mukade list deepseek_harness
mukade dump deepseek_harness YOUR_DSH_SESSION_ID --output C:\work\session.json
mukade hop deepseek_harness YOUR_DSH_SESSION_ID claude_code --cwd 'C:\work\my-project'   # out of dsh
mukade hop claude_code YOUR_CLAUDE_SESSION_ID deepseek_harness --cwd 'C:\work\my-project' # into dsh
cd 'C:\work\my-project'; dsh --profile headless --session-id NEW_SESSION_ID "continue"
```

Details and verification: [DeepSeek Harness page](harnesses/deepseek-harness.md).

## 9. Speed

Measured on this repository's release build, hopping a Claude Code session of that size (mostly tool
output, like real ones) into Pi, Claude or Codex:

| source session | time (Pi, Claude or Codex as destination) | peak memory |
|---|---|---|
| 1 MB | 30–35 ms (`dump` alone: 24 ms) | not measured |
| 10 MB | 185–240 ms (`dump` alone: 150 ms) | about 100 MB |
| 30 MB | 440–630 ms (`dump` alone: 420 ms) | about 300 MB |

Before the work on speed the same hops took 83, 556 and 1657 ms. The time is proportional to the size
of the session, because every record is read and decoded once.

`--timing` prints the phases on stderr (a real run, `hop claude_code … pi --compaction portable` on
the 5-message fixture). A phase prints when it ends, so a nested one comes first: `serialize + write
file` is inside `write files`; `resumed branch`, `entries`, `finish` inside `build entries`;
`fingerprint (parallel)` runs on a second thread while the file is parsed:

```text
read file                          0.5 ms
parse json lines                   2.5 ms
resumed branch                     0.2 ms
entries                            0.4 ms
finish                             0.0 ms
fingerprint (parallel)             3.4 ms
build entries                      1.8 ms
probe destination version          0.6 ms
select                             0.8 ms
plan                               0.0 ms
strict check                       0.0 ms
serialize + write file             5.2 ms
write files                        5.8 ms
total                             16.2 ms
```

A session too large for that is read with [`dump --clip` or `--stream`](#a-session-of-any-size). Measured
on a synthetic Claude Code session of 229 MiB, release build, one process per read: the whole read 1.1 s
and 612 MiB; `--clip 4096` 1.0 s and 70 MiB; `--stream` 1.4 s and 50 MiB
([measurements](reading-large-sessions.md#measured)).

What makes it fast, and what you can do:

- **The file formats are not the cost.** Claude Code, Codex and Pi store JSON Lines and OpenCode
  SQLite; mukade reads and writes them as they are. Decoding is spread over up to 8 threads for large
  files; the fingerprint is hashed on another thread.
- **Asking the destination its version is the real cost for small sessions.** Pi's `--version` takes
  about half a second (it starts Node), so mukade reads the version from the npm package the launcher
  starts. A native binary is asked once; the answer is remembered by path, size and modification time
  in `mukade-data/cache` ([section 10](#10-where-its-files-go)).
- **To skip the question, state the facts:** `--dest-version`, and for OpenCode `--project-id`,
  `--model-provider`, `--model`. A `--resume-prompt` starts the destination and a model: that time is
  not mukade's.

## 10. Where its files go

On first start mukade copies the editable intent prompts to `intent-prompts` beside the executable (an
existing file is never replaced). Its other files go to `mukade-data` beside the executable, made the
first time something is written to it. `MUKADE_DATA_DIR` can select a different **absolute** data
folder for a host; an invalid override is refused (exit 1) rather than redirected.

| file | what for |
|---|---|
| `intent-prompts/*.md` | the editable summary prompts: `generic.md` is the default, every other file stem is an `--intent` name; copied on first start and never overwritten |
| `handoff-prompts/continue.md` | the editable template of the [handoff](#mukade-handoff) note: written beside the executable the first time a handoff needs it, from the built-in default, and never overwritten |
| `mukade-data/handoffs/<harness>-<id>.md` | the note a [handoff](#mukade-handoff) wrote for that session, replaced by the next one for it |
| `mukade-data/cache/probes.json` | versions and OpenCode project IDs learned from harness binaries, keyed by the binary's path, size and modification time, so the next hop does not ask again |
| `mukade-data/cache/claude-list-<hash>.json` | what `list claude_code` read from each session file (ID, title, cwd, time), keyed by path, size and modification time, so only changed files are read next time; one per Claude Code `projects/` folder, rewritten whole; a file modified in the last 2 seconds is never kept in it |
| `mukade-data/registry/<harness>/source-<hash>.json` | the [hop registry](#the-hop-registry): each session written from that source session, where, and a fingerprint and the record ids of each block; at most 32 per source session; `MUKADE_REGISTRY=off` keeps nothing |
| `mukade-data/tmp/mukade-import-*.json` | the document `opencode session import` needs as a file; private, and removed when the import ends, even when it fails |
| `mukade-data/tmp/summary-*/` | one folder per `--compaction summary` run: the file Codex writes its summary to, the session Pi forks; removed when the run ends, even when it fails |
| `mukade-data/tmp/ask-*/` | one folder per [`mukade ask`](#mukade-ask): the file Codex writes its answer to, DeepSeek Harness's model patch, the session Pi forks for an ephemeral continuation; removed when the run ends, even when it fails |
| `.mukade-*.tmp` | beside the session being written, in the destination's store: the session as it is written, renamed into place when complete |
| `mukade-data/endpoints.json` | the [endpoint profiles](#remote-members) of `mukade chat endpoints add`: protocol, base URL, model, the *name* of the key's variable, window and output limit; private, written whole. No key |

- Nothing is written to the user profile, the application-data folders, the Windows registry or the system's
  temporary folder.
- A temporary file, summary or ask folder a **killed** run left behind is removed by a later run once it
  is an hour old and its process is gone.
- Yours stay yours: the sessions written into the harnesses' stores, and what `--output` and
  `--manifest` ask for.
- To remove mukade, delete its folder. Harnesses are separate ([section 7](#7-stores-and-executables)).

**When the data folder cannot be written**, mukade looks for no other place: the cache is not kept
(every hop asks the harness: slower, but works), and a hop to OpenCode stops with an error that names
the folder, before anything is written. Set `MUKADE_DATA_DIR` to an absolute writable folder, or run
the executable from a writable location.

**What it looks like.** The executable copied alone into an empty folder, then two hops to Claude Code
whose launcher answers `--version`; afterwards the folder holds `mukade.exe`, `intent-prompts\` and
`mukade-data\cache\probes.json`:

```text
1st hop   probe destination version   70.8 ms   total  78.6 ms
2nd hop   probe destination version    0.3 ms   total   9.4 ms     (answered from the cache)
probes.json: {"version|<dir>/claude.cmd|20|1793205746861450700":"2.9.9"}
```

A hop that has nothing to ask adds only its registry record under `mukade-data` (none with
`MUKADE_REGISTRY=off`). A test asserts the sandbox around the real binary stays empty
([README](../README.md)).

### The hop registry

Every `hop` and `write` remembers what it wrote, under the session it came from, in
`mukade-data/registry`. It is what lets a later hop:

1. **link a fork to its origin's copy** in the same destination store ([forks](#a-session-that-was-rewound-or-branched));
2. **say a session was written before**: when the same, unchanged session (the same fingerprint) is
   hopped again into the same destination store and the earlier copy is still there, mukade writes a
   new copy as always and prints `mukade: this session was already written here, unchanged, as <id>
   (<location>, <time>); this is a new copy`. The manifest names it in `earlier`.

- A record is used only while its destination file is still there: a deleted copy is forgotten.
- It is best effort: a registry that cannot be written is a warning on stderr and `manifest.registry.error`,
  never a failed hop.
- `MUKADE_REGISTRY=off` (or `0`, `false`) turns it off: nothing is read or written, no fork is linked.
- It holds ids and paths of sessions on this machine, nothing of their content but fingerprints.

## 11. Exit codes

| code | meaning |
|---|---|
| 0 | done |
| 1 | a command-line mistake (unknown option, a flag without its value, an unexpected argument, an option the command does not take, a bad value), or another error outside the codes below (a document that cannot be read or parsed, a `MUKADE_DATA_DIR` that is not absolute) |
| 2 | refused with a reason; nothing was written: the session is not there, the store is not configured, the ID is ambiguous, the source changed (`--expect-sha256`), the request is not supported (a resume prompt starting with `-`, `--compaction portable` on a source that never compacted, `--all-branches` on a harness other than Codex, …), or an endpoint profile refuses what was asked (a rule of `chat endpoints add`, a remote member's `--max-tokens` above half the profile's window) |
| 4 | failed and nothing changed: the plan would be refused by a provider, the source's model could not write the summary, the write failed before starting the destination import, or a [remote member](#remote-members)'s provider refused it (`provider_failure`) |
| 5 | recovery is needed: the source could not be read, an external import has an uncertain outcome, the session was written but the resume failed, or `--children` wrote the session but not all its subagent sessions. A failed resume or child still prints its receipt and saves `--manifest`; an uncertain import names its destination ID |

[`mukade ask`](#mukade-ask) and [`mukade models`](#mukade-models) use the same codes: 2 an option the harness
cannot honour or a harness without a list, nothing started; 4 the run or the listing failed, ran out of time or
was interrupted; 5 (`ask`) failed and left a session in the harness's store, the command that removes it named.

## 12. Troubleshooting

**Finding the session or the harness**

| symptom | cause and fix |
|---|---|
| No store or session found (exit 2) | check the variable, `--root`, source ID and whether the project/store holds that session; `mukade detect <path>` prints evidence |
| Detection ambiguous or empty | name the harness explicitly; a newly created empty store has no layout to infer |
| Cannot run the executable | verify the launcher path, runtime and permissions. A custom OpenCode source needs `MUKADE_OPENCODE_EXE`; a destination uses its flag or variable |
| Codex version or OpenCode project/model missing | pass `--dest-version`, `--project-id`, `--model-provider`, `--model` |

**Work and handoff**

| symptom | cause and fix |
|---|---|
| "this session has no folder on this machine: there is nothing local to continue from" (exit 2) | the session's row has no folder, so there is nothing local to read or start on |
| "<dest> cannot be started with a first prompt yet (verified: claude_code, codex)" (exit 2) | only a destination whose catalog entry has `interactive_start` is offered. Hop into the other harness instead, if the session can be read |
| `no git repository in <folder>` where the work should be | the folder is inside no repository and its direct children hold no `.git`: a repository two levels down is not looked for |
| a hosted chat is missing from `list codex` | its project has no local folder, or `sqlite/codex.db` or `state_<n>.sqlite` is missing, locked or laid out by another Codex version: nothing is listed from it, and the rest of the listing is as it was |

**Writing**

| symptom | cause and fix |
|---|---|
| "mukade could not create its temporary directory" (exit 4, hop to OpenCode) | the data folder cannot be written; nothing was imported. Set `MUKADE_DATA_DIR` to an absolute writable folder |
| External OpenCode import uncertain (exit 5) | the error names the attempted session ID: check it and its provenance in the selected database before retrying; a zero exit from the underlying command does not prove the import |
| A child write failed (`hop --children`, exit 5) | the session and the children before the failed one are written; the receipt on stdout and `--manifest` list them, and each later child is a `not written, an earlier child failed` loss line. Fix the cause the error names, then hop again with a fresh `--dest-id`: the id of the session already written is refused, so reusing it never overwrites. Without `--dest-id` a repeated hop writes the session and its children again under new ids |
| Manifest could not be saved | the session was still written, its receipt is on stdout: save the receipt's `manifest` field, do not run again |
| Path problem on Windows | Pi files a session under a folder named after the whole project path, which can pass 260 characters: use a shorter `--cwd` |

**Summary**

| symptom | cause and fix |
|---|---|
| "summary failed: …" (exit 4) | nothing was written. The message names the command (prompt shown as `<summary prompt v1>`), its exit status and output: a login or quota problem of the source harness, an unreachable model (`--summary-model`), a run past `--summary-timeout`, or a model that called a tool. If OpenCode's fork could not be deleted, it ends with the command that removes it |
| "the summary prompt cannot be passed through the batch launcher …" (exit 2) | `intent-prompts/<name>.md` holds a line break or a character a `.cmd` shim cannot carry ([charset](#choose-what-the-summary-emphasizes)): name the harness's native executable |

**Resume and interrupted turns**

| symptom | cause and fix |
|---|---|
| Resume fails after a successful write (exit 5) | the session exists; its receipt is on stdout and `--manifest` is saved: use its `id` and `location`, since retrying creates another session. Check configuration and credentials in the process environment |
| The destination carries on from a half-written answer | the interrupted turn's work travelled (the default): hop again with `--interrupted drop`; the first session stays ([interrupted turns](#a-session-with-interrupted-turns)) |
| `--interrupted drop` kept a reply that was cut | no sign of the interruption in the source, or the document came from `dump`: hop from the source itself, check `dropped_interrupted_steps` |
| "unknown --interrupted …" (exit 1) · "--interrupted is supported only by hop, write and document" | the mode is `keep` or `drop`; `dump` and `list` do not take it |

**Chat**

| symptom | cause and fix |
|---|---|
| "Chat data directory is inside a project; set an external MUKADE_DATA_DIR" | the data folder is inside a git checkout, typically `target/release/mukade-data` or `release/mukade-data` of a source build: copy the executables out of the clone, or set `MUKADE_DATA_DIR` to an absolute folder outside it, the same for every command ([chat](#local-chat-between-harness-instances)) |
| "Chat data directory is inside a native harness store" | the data folder is inside a harness's own store: move it out |
| "Chat data directory is inside a configured workspace or synchronized folder" | the data folder is under OneDrive, Dropbox, Google Drive, or a folder of `MUKADE_WORKSPACE_ROOTS` or `MUKADE_SYNC_ROOTS`. On Windows 11 the Desktop and Documents are often in OneDrive: use a folder such as `C:\mukade-data` |
| "Cannot safely access chat storage; select an owned local MUKADE_DATA_DIR …" | the data folder or its `bus` folder is a link or a junction, is not on a local drive, or cannot be read: pick a plain folder on a local drive |
| "Chat storage entry … is unknown, a link, or not private to this user …" | the data folder is fine, but one entry inside its `bus` folder failed its check: a file or folder Mukade does not keep there, a link or junction, a file with more than one name, or one owned by another user. Mukade's own `adapters` (hook state, launch files) and `backups` folders are accepted at every depth. Remove the entry named, or give it back to your user |
| `chat status` says `stopped` while another terminal started the service | the two use different data folders: different `MUKADE_DATA_DIR` values or, with the variable unset, two copies of the executable, each with its own `mukade-data` beside it. Compare the `data_dir` each `chat status` prints |
| A launched Codex never joins the room | Codex has not trusted mukade's hooks: run `mukade chat trust codex` once, and again after the executable moves |
| `not_host` | `set-role` or `retire` was given the handle of a member the host did not create; or a `rejoin` with the member credential named a member the host created: the host recovers it with `rejoin … --host` |
| `host_member` | `set-role` or `retire` named a member the host created |
| `stale_member` | the member left the room, or a `rejoin` gave it a new handle (a `join` never replaces a handle: it makes a new member). `mukade chat rejoin --room-id <id> --member-id <member_id>` gives a new handle; add `--session-id <id>` to keep the member's session binding, which a rejoin otherwise clears. For a launched instance, launch it again instead: its hooks do not learn a handle given by hand |
| `key_missing: environment variable … is not set` (exit 2) | `mukade chat remote` reads the key from the variable the profile names, in its own terminal: set it there (`set`, `$env:`, `export`) and start it again. `mukade chat endpoints` shows `key_set` |
| `invalid_endpoint` | the profile was refused before anything was written: the message says which rule (a key over plain `http` to another computer, a credential in the URL, a key given to `--key-env` instead of its variable's name, a model name the library would rename, a window or limit out of range, `--output-field` on a protocol other than `openai-chat`) |
| `endpoints_unreadable` | `endpoints.json` was edited by hand and no longer reads, or holds a profile that does not check (perhaps written by another version of mukade): `mukade chat endpoints add <name> … --replace` writes it again and `mukade chat endpoints remove <name>` takes it out; the list and `chat remote` refuse the file until then |
| `member_name_taken` from `chat remote` | the room already used the profile's name and `-2` … `-9`: a room never gives a name twice. Choose another with `--name` |
| A remote member answers nothing | a message must address it (`@gpt …`); one to the whole room is not answered. Started again, it has a new name (`gpt-2` …): address the one its `joined` line shows. It also left once it gave `--max-replies` answers, or after `--listen` with nothing for it: see its last JSON line |
| `<name> could not answer: the provider answered HTTP 401` (exit 4) | the key is wrong or lacks access to the model; 404 is often a wrong `--base-url` or model id. A 400 is a request the model refuses: a context larger than its real window, when half of it was refused too (declare the window it really has), or a reasoning model reached through an alias that needs `--output-field max_completion_tokens`. The provider's own text is never shown: try the key with the provider's console |
| The `replied` line has a `warning` about the context | the server counted far fewer prompt tokens than it did before for as much text: it cut the room's history. Raise the server's context length (Ollama's `num_ctx`), or declare the window it really has. With `context_limit`, the provider refused a longer context and the member now sends at most that much: declare the window it really has (`endpoints add … --replace --context-window`) |
| An instance does not see a message | only a message addressed to a listening instance wakes it; one written to the whole room comes at its next prompt. It is not listening when it was launched without `--listen`, when the `--listen` time after its last turn ran out, or after `--max-wakes` restarts (10 by default). An instance added with `connect` sees messages only when its model calls `chat_read` or `chat_wait` |

**Speed and memory**

| symptom | cause and fix |
|---|---|
| Slower than the [Speed](#9-speed) table | run with `--timing`: a large `probe …` line is a harness started to ask its version or project; pass `--dest-version` (and `--project-id`) |
| "The paging file is too small" / "memory allocation failed" | out of memory (a 30 MB session needs about 300 MB): close other programs and retry; nothing is half-written, because a session is written to a temporary file and renamed into place |
