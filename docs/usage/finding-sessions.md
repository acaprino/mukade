# Finding and reading sessions

Use this page to find which harnesses are installed and where their stores are, to find a session's
id, and to read a session: as one listing row, as a whole document, or piece by piece when it is too
large to hold. These commands read stores without changing them.

Examples are Windows PowerShell; [How to read the examples](README.md#how-to-read-the-examples) says
what changes on macOS and Linux.

## Examples

```powershell
# Which harnesses are installed, with their executables and stores
mukade harnesses

# Every installation below a folder, portable and custom ones included
mukade scan 'D:\Apps' --depth 4

# Which harness a folder belongs to
mukade detect 'D:\portable\pi\agent'

# The sessions of a store, one JSON line each: take the id you want
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
mukade list claude_code

# One session's title, project and time, without reading its conversation
mukade overview claude_code YOUR_CLAUDE_SESSION_ID

# Export a session as one harness-neutral JSON document
mukade dump claude_code YOUR_CLAUDE_SESSION_ID --output C:\work\session.json

# Read a session too large to hold, with every long string cut
mukade dump claude_code YOUR_CLAUDE_SESSION_ID --clip 4096 --output C:\work\view.json
```

## `mukade harnesses`

Lists every supported harness (the nine of the catalog) with the executable and store mukade finds,
its version, its session and fork counts, and the lineage each format records. It prints text for a
person; a program reads [`--json`](#mukade-harnesses---json).

1. Optional: set the store variables or `MUKADE_*_EXE` ([Stores and
   executables](configuration.md#stores-and-executables)) for non-default locations.
2. Run `mukade harnesses`.
3. Read one block per harness:

```text
mukade harnesses - local inventory; store reads are read-only (catalog mukade.harness-catalog/1, 9 supported)

codex (Codex CLI) - installed
  binary:   C:\Users\you\AppData\Roaming\npm\codex.cmd [PATH]
  version:  0.164.0
  store:    C:\Users\you\.codex [CODEX_HOME; environment]
  config:   C:\Users\you\.codex [CODEX_HOME; environment]
  status:   recognized
  sessions: 42
  forks:    0
  lineage:  recorded: forked_from_id, parent_thread_id
  layout:   sessions/<yyyy>/<mm>/<dd>/rollout-<stamp>-<thread-id>.jsonl | session_index.jsonl
```

| line | says |
|---|---|
| `<harness> (<name>) - <status>` | the executable is `configured` (`MUKADE_*_EXE`), `configured, no such file` (the variable names a file that is not there, nor a command on `PATH`), `installed` (`PATH` or the catalog location) or `not found` |
| `binary:` | the **one** resolved executable, not every copy on disk, and in brackets where it came from: the `MUKADE_*_EXE` variable, `PATH`, `catalog location`, or `not on PATH, no catalog location` (then only the plain command name is shown) |
| `version:` | the version it reports: the version of the npm package a launcher starts, else the first `x.y.z` of its answer to `--version`; `unknown` otherwise |
| `store:` | the store path, its variable, and `environment` (the variable is set) or `default` |
| `config:` | the folder the harness keeps its settings, plugins and MCP servers in, its variable where it has one, and `environment` or `default`; `unknown` where the catalog has not established it |
| `status:` | the store's state (below) |
| `sessions:`, `forks:` | counts; `unknown` when they could not be counted (for forks, `unknown (<reason>)` when counting failed), `unknown (not recorded)` for forks where the format records no lineage |
| `lineage:` | `recorded:` and the fields that record it, or `not recorded (<why>)` |
| `layout:` | the files of the store's layout, separated by a vertical bar |

Unknown is shown as unknown, never guessed.

`status:` says what is there, so a store that is there but unreadable is not taken for an empty one:

| state | meaning |
|---|---|
| `recognized` | the store matches the harness's layout or yields sessions when read. An OpenCode database under a custom filename also counts when mukade can read its session table, even if it is empty |
| `recognized, read error: <reason>` | the layout is right, but the harness reader could not open it or count its sessions |
| `empty` | the store holds no file at all; `sessions: 0` |
| `configured, layout not recognized` | a store variable names it and mukade read it, but it holds something else: no file matches that harness's layout and no session was read. `mukade detect <dir>` prints the evidence |
| `configured, layout not recognized, read error: <reason>` | the same, and reading it failed |
| `present, layout not recognized` | the default path exists but no file matches that harness's layout; it is then not read, and its counts are `unknown` |
| `not found` | no store at the default or the configured path |
| `non-persistent (:memory:)` | OpenCode's `OPENCODE_DB` points at an in-memory database |

Antigravity IDE keeps Antigravity CLI's layout: its standard store reads `recognized`, with its
counts ([Antigravity IDE](harnesses/antigravity-ide.md)).

- It reads store files without modifying them and asks a discovered executable for its version.
- It is the only command that falls back to default store locations (the desktop app reads the same):
  `list`, `overview`, `dump`, `write` and `hop` keep their explicit-root behavior
  ([Stores](configuration.md#stores)); `list` names that default when it refuses. A relative
  `OPENCODE_DB` is read under OpenCode's data folder, as OpenCode reads it.
- The locations it consults are the [harness catalog](../reference/harness-catalog.md)
  ([`catalog/harnesses.json`](../../catalog/harnesses.json)), which ships inside the executable.
- The text form covers every harness. To ask about one harness, use the JSON form:
  `mukade harnesses claude_code` without `--json` is refused (`unexpected argument`, exit 1).

### `mukade harnesses --json`

The form for a program, with one harness (`mukade harnesses claude_code --json`) or all of them.
Mukade writes one compact `mukade.harnesses/1` JSON object to stdout, followed by a newline.
Read stdout as JSON when consuming the output from a script or another application. The example
below is indented for readability.

The command opens no session store. Mukade queries the version once per executable file and
caches the result ([Where its files go](configuration.md#where-its-files-go)).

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
      "models": "catalog",
      "no_tools": { "supported": true, "partial": false, "how": "--strict-mcp-config --tools \"\" --settings <CLAUDE_CODE_EXTRA_BODY={}, CLAUDE_CODE_DISABLE_ADVISOR_TOOL=1>",
                    "args": [{ "names": ["--append-system-prompt"], "value": "any", "equals": true }, …,
                             { "names": ["--no-session-persistence"], "value": "none" }] }
    }
  ]
}
```

| key | says |
|---|---|
| `schema` | `mukade.harnesses/1`; a change that breaks a reader changes the number, a new key does not |
| `harness`, `name` | the name used on the command line, and the harness's own name |
| `executable` | the one resolved executable; `source` is `environment` (`MUKADE_*_EXE`), `path` or `catalog`. `null` when none was found |
| `version` | `null` when there is no executable or it does not answer |
| `config` | the configuration folder in use, `source` `environment` or `default`, and the `default` folder; `null` where the catalog has not established it |
| `ask` | whether [`mukade ask`](ask-and-models.md#mukade-ask) can send it a prompt (a harness with a headless run). `false` for the source-only Antigravity IDE and VS Code Copilot |
| `models` | where [`mukade models`](ask-and-models.md#mukade-models) gets its models: `harness` (its own command: Codex, OpenCode, Pi), `catalog` (mukade's, for Claude Code), `null` (no list) |
| `no_tools` | whether [`mukade ask --no-tools`](ask-and-models.md#no-tools-a-run-that-can-only-answer) runs it: `{"supported": true, "partial": false, "how": …, "args": […]}` with the switches mukade uses; `{"supported": true, "partial": true, "how": …, "remaining": …, "args": […]}` where some tools stay that no switch removes (Codex), named in `remaining`; or `{"supported": false, "reason": …}` with why it is refused (exit 2). `args` are the harness arguments it takes after `--`, every other one refused: each option's `names`, and its `value`, `none`, `any`, or `keys` with the settings it may set (`keys`); an option with a value says with `equals` whether a long name takes it after `=` too (`--model=x`), or only as the next argument (`equals: false`, Pi). Read this instead of keeping a list of your own; for a prompt that must reach no tool, take only `partial: false` |

### Every command on `PATH`

`mukade harnesses` shows one resolved executable per harness. To enumerate every `PATH` match
yourself:

```powershell
Get-Command claude,codex,opencode,pi,hermes,dsh,agy,antigravity-ide,code -All -ErrorAction SilentlyContinue | Select-Object Name,Source
```

On POSIX, run `command -v <name>` for each name. For package-managed installs use `npm prefix -g`,
`npm root -g` or `brew --prefix`, then run each binary's `--version`.

- Custom stores and executables: [Stores and executables](configuration.md#stores-and-executables).
- Per-OS procedure and native locations: [Finding existing
  installations](../reference/harness-catalog.md#finding-existing-installations).

## `mukade scan`

Finds **every** installation below a folder, portable and custom ones included. It takes only
`--depth`; any other option is refused (exit 1).

1. Scan: `mukade scan D:\` or `mukade scan D:\Apps --depth 4`.
2. Read the JSON: `path`, `depth`, `visited` (folders read), `truncated`, and `installations`, one
   entry each with `harness`, `store` (as the harness's variable names it: a folder, or OpenCode's
   database file), `exe` (the executable kept beside the store; `null` when there is none, and the
   standard resolution then applies) and `evidence`.
3. Pass a found folder as `--root` (source) or `--dest-root` (destination):

```powershell
mukade scan 'D:\Apps'
mukade list --root 'D:\Apps\JanuraCode'
mukade hop claude_code YOUR_CLAUDE_SESSION_ID opencode --dest-root 'D:\Apps\JanuraCode' --cwd 'C:\work\my-project'
```

The scan prints:

```json
{
  "path": "D:\\Apps",
  "depth": 8,
  "visited": 212,
  "truncated": false,
  "installations": [
    {
      "harness": "opencode",
      "store": "D:\\Apps\\JanuraCode\\data\\share\\opencode\\opencode.db",
      "exe": "D:\\Apps\\JanuraCode\\resources\\opencode-cli\\opencode.exe",
      "evidence": ["opencode.db is a SQLite database"]
    }
  ]
}
```

A portable JanuraCode copy is an OpenCode installation: store `<app>\data\share\opencode\opencode.db`,
executable `<app>\resources\opencode-cli\opencode.exe`. A hop into OpenCode also needs a project ID
and a model: mukade looks for them in OpenCode's sessions and configuration, or you name them
([OpenCode](harnesses/opencode.md)).

How it walks:

- 8 folder levels by default; `--depth <n>` changes it.
- It never follows links or junctions. It skips `node_modules`, `.git`, `target`, `__pycache__`,
  `.venv`, `$RECYCLE.BIN` and `System Volume Information` (ignoring case), and does not enter a
  store's own session folders.
- It reads at most 100,000 folders; `"truncated": true` says the depth or that budget stopped it.
- An installation is recognized by its store, the files [`detect`](#mukade-detect) names as evidence:
  a copy never started has no sessions and is not reported.

## `mukade detect`

Prints which harness stores one folder holds, with the evidence.

1. Run `mukade detect 'D:\portable\pi\agent'`.
2. Read the JSON: `path` and `candidates`, each with `harness` and `evidence`.
3. Pass the harness explicitly to later commands when the answer is empty or ambiguous.

```json
{
  "path": "D:\\portable\\pi\\agent",
  "candidates": [
    {
      "harness": "pi",
      "evidence": ["sessions/--<project>--/ holds 1 session .jsonl file(s)"]
    }
  ]
}
```

The evidence is what the harness's own layout leaves: its session records, Pi's `models.json`,
Codex's `session_index.jsonl`, Hermes's `state.db`, Antigravity's conversation databases and
`conversation_summaries.db`, VS Code Copilot's chat session files, or OpenCode's `opencode.db`.

- It can return zero or several candidates. An empty folder tree infers nothing: a newly created
  store has no reliable session layout. A folder that does not exist gives no candidates either.
- `opencode.db` can be passed directly; other SQLite files (Codex's `state_*.sqlite`) are not OpenCode.
  For a nonstandard database filename, pass `opencode` and the file path explicitly.
- An Antigravity IDE store has the same layout as an Antigravity CLI one and is reported as
  `antigravity`: name `antigravity_ide` yourself.

## `mukade list`

Prints one JSON line per session.

1. Set the harness's store variable ([Stores and
   executables](configuration.md#stores-and-executables)) or pass `--root`.
2. Run `mukade list <harness>`.
3. Take the `id` of the session you want.

```powershell
$env:CODEX_HOME = Join-Path $HOME '.codex';   mukade list codex
mukade list --root 'D:\portable\pi\agent'                 # harness inferred from the folder
mukade list codex --archived false                        # without the archived threads
mukade list claude_code --children                        # with the subagent sessions
```

- **Every harness needs an explicit root**, even a standard installation. Without one `list` is
  refused (exit 2), for example `not found: CLAUDE_CONFIG_DIR is not set: no Claude Code store to list`.
- `list opencode` needs `OPENCODE_DB` or `--root`: it never falls back to OpenCode's configured
  store. It reads the database read-only, without starting OpenCode.
- With `--root` and no harness, the harness is inferred from the folder's own layout. A folder that
  is not a store itself must hold exactly one installation; a folder that holds several is refused
  with the list of their stores (exit 1): name the harness, or pass one of those stores.
- A store that cannot be read stops `list` with its reason (exit 1). A path that does not exist
  lists nothing (exit 0), for every harness: a `HERMES_HOME` without `state.db` and an
  `OPENCODE_DB` file that is not there too. Check the path when the list is empty.
- A reader that takes only the first lines (`mukade list codex | Select-Object -First 1`,
  `head -n 1`) ends `list` there, quietly, with exit 0
  ([Rules for every command](commands.md#rules-for-every-command)).

### The list output

```json
{"id":"01a1a817-…","title":"Alpha work","cwd":"D:\\work\\alpha","timestamp":"2026-11-08T14:03:20.000+00:00","location":"C:\\Users\\you\\.codex\\sessions\\2026\\11\\08\\rollout-….jsonl","archived":false,"unreadable":null,"live":null}
```

| key | meaning |
|---|---|
| `id`, `title`, `cwd` | what the store records; any may be `null` |
| `timestamp` | the session's **last activity** (below); `null` when nothing says |
| `location` | the file (or database) the session is recorded in |
| `archived` | the harness marked it archived ([Archived sessions](#archived-sessions)) |
| `unreadable` | `null` when nothing is known against reading it; otherwise **why `dump` and `hop` refuse it** |
| `live` | `true` when a process of the harness runs the session now; `false` when the store records running sessions and none runs it; `null` when the store does not say |
| `parent`, `kind` | only on a row with a parent: the session it came from (an id in every harness; for Pi the id in the origin file's header), and `spawn` (a subagent) or `fork` (a copy continued on its own). Without `--children` only a fork can have them: Claude Code (`forkedFrom`), Codex (`forked_from_id`), OpenCode, Pi, Hermes, DeepSeek Harness, Antigravity CLI and Antigravity IDE (`parent_references`) |

Where `timestamp` comes from:

| harness | last activity |
|---|---|
| Claude Code, OpenCode | the store |
| Codex | its state database, or else the rollout file's last write |
| Pi | the newest record time |
| Hermes | `last_activity_at`, else `ended_at`, else `started_at` |
| DeepSeek Harness | the log file's last write |
| Antigravity CLI, Antigravity IDE | the conversation database's last write, or its `-wal` file's when that is newer |
| VS Code Copilot | the session file's last write, else the session's creation time |

A harness forgets transcripts long before it forgets sessions, so `list` reports both. The
`unreadable` rows are how a caller sees every project:

| harness | an `unreadable` row is |
|---|---|
| Codex | a thread with a row in the home's newest `state_<n>.sqlite` whose rollout file is gone. `location` is the path the row records. Subagent and guardian threads are listed with `--children` only |
| Codex, a chat hosted by ChatGPT | a chat the Codex desktop app lists whose conversation is on ChatGPT, when its project has a local folder: `cwd` is that folder, `location` is `sqlite/codex.db`, and `unreadable` is `hosted by ChatGPT: the conversation is not on this machine; the work it left is in its folder`. A hosted chat with no local folder is not listed. [`work`](work-and-handoff.md#mukade-work) and [`handoff`](work-and-handoff.md#mukade-handoff) work on it ([Codex page](../harnesses/codex.md#chats-hosted-by-chatgpt)) |
| Claude Code | a session `history.jsonl` still has prompts for, whose session file is gone (`location` is `history.jsonl`; `title` is its first prompt); a running session that has not written its transcript yet; or, with `--children`, a subagent whose `agent-<agentId>.meta.json` has no transcript beside it (`location` is the meta.json, `unreadable` is `its transcript is not on disk: only agent-<agentId>.meta.json is`) |
| OpenCode | a session in another `opencode*.db` beside the selected one (read it by selecting that file), or one only in the legacy `session` table, which OpenCode cannot export |
| DeepSeek Harness | a log of another format than the one mukade reads (format 4), a log with no session header, or one that cannot be decoded |
| Antigravity CLI, Antigravity IDE | a legacy `.pb` conversation with no database beside it (encrypted with a key that is agy's own), or a conversation database that cannot be read |
| VS Code Copilot | a session file that cannot be parsed |
| Claude Code, Codex, Pi | also a session file with a line that is not UTF-8 or not JSON before its last one, as far as `list` reads it (the two ends of the file; of a Codex rollout, its first line): `unreadable` is `a line of its file is not UTF-8: a read of the session refuses it` (or `not JSON`). A last line cut short is no damage: a read keeps it as text |

`dump` and `hop` refuse an `unreadable` session, with the reason in their own words. A session that
is gone or kept elsewhere (a Codex thread without its rollout, a chat hosted by ChatGPT, a Claude
Code session known only from `history.jsonl`, a Claude Code subagent with only its meta.json) is
refused with exit 2, `not found: …`. A legacy Antigravity conversation is refused with exit 2 and
the listing's reason: `unsupported: <conversations>/<id>.pb: a legacy Antigravity conversation (.pb): it is
encrypted with a key that is agy's own, and mukade cannot read it`. A file that cannot be read (a
DeepSeek Harness log with no session header) is refused with exit 5, `could not read the source: …`.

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
compare it, so a reused ID reads as live. A registration made on another machine or platform cannot
be checked and reads `null`. Every other harness keeps no such record, so its `live` is `null`: **a
cleaner must read `null` as "not known", not as "not running".**

### Subagent sessions

`--children` lists every session the store holds, subagent sessions included (Hermes, DeepSeek
Harness and Antigravity too). `dump`, `hop` and `write` take it too ([Carry the subagent
sessions](what-travels.md#carry-the-subagent-sessions)); any other command given it is a
command-line mistake (exit 1, `--children is supported only by list, dump, hop and write`). `dump`
and `hop` read a child by its `id` as listed.

| harness | `--children` adds | child `id` | `parent` |
|---|---|---|---|
| Claude Code | each `subagents/agent-<agentId>.jsonl`, and each `agent-<agentId>.meta.json` without a transcript as an `unreadable` row; `title` is its meta.json `description` | `<parent-id>.<agentId>`, matched exactly (no prefix) | the spawning session, or the spawning subagent for a child of a child |
| Codex | the subagent and guardian threads of `state_<n>.sqlite` | the thread id | the thread that spawned it (`thread_spawn_edges`); none for a guardian review |
| OpenCode | the child sessions (`parent_id`) | the session id | the spawning session |
| Pi | nothing: no subagents | | |
| Hermes | the `delegate_task` sessions (`model_config._delegate_from`, `source = subagent`); a `/branch` copy is listed anyway, as a fork | the session id | the spawning session |
| DeepSeek Harness | the logs whose header has `origin: "subagent"` | the log's id | its header's `parentSession` |
| Antigravity CLI, Antigravity IDE | the subagent conversations, whose trajectory metadata names their parent; a fork is listed anyway | the conversation id | the spawning conversation |
| VS Code Copilot | nothing: its store records no subagent or fork lineage | | |

What `parent_kind` holds per harness: [spec §3.1](../session-interchange-spec.md#31-the-librarys-own-model-session).
What a child reported to its parent travels in the parent as a user turn
([Subagents and what they reported](what-travels.md#subagents-and-what-they-reported)); the children
themselves travel only with `--children`.

### Archived sessions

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
| Hermes | its row in `state.db` has `archived` or `auto_archived` set |
| Claude Code, Pi, DeepSeek Harness, Antigravity CLI, Antigravity IDE, VS Code Copilot | never: mukade reads no archived flag from their stores, so `--archived false` leaves nothing out |

```powershell
mukade list opencode --root 'C:\path\to\opencode.db' --archived false      # an OpenCode database named directly
mukade list codex | ConvertFrom-Json | Where-Object { $_.archived } | Select-Object id, title, location
mukade list codex --archived false | ConvertFrom-Json | Select-Object -ExpandProperty cwd -Unique   # projects with work not archived
```

```bash
mukade list codex | jq -c 'select(.archived) | {id, title, location}'
mukade list codex --archived false | jq -r '.cwd' | sort -u
```

## `mukade overview`

Prints the [`list`](#the-list-output) row of **one** session, without listing the others and without
reading the conversation. Use it to resume or name a session whose size you do not want to pay for.

```powershell
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
mukade overview claude_code c45db7bc-542c-4201-89de-b590c6fdb797
```

```json
{"id":"c45db7bc-542c-4201-89de-b590c6fdb797","title":"H27-T3 after compaction","cwd":"C:\\Users\\you\\work","timestamp":"2026-10-27T15:29:05.240Z","location":"C:\\Users\\you\\.claude\\projects\\work\\c45db7bc-….jsonl","archived":false,"unreadable":null,"live":null}
```

- Claude Code, Codex and Pi read the one file, at its first 128 KiB and last 384 KiB, so the cost
  does not grow with the session. The other harnesses list their store and pick the row.
- The row has the keys of a `list` row, and the same values: `overview` equals the row `list` prints
  for that id (a subagent's row, with `--children`, too). A session the listing marks `unreadable`
  is printed like any row, with its reason (exit 0).
- The id is the **whole id** a listing shows; a subagent session is named by its qualified id,
  `<parent>.<agent>`. A prefix is refused like a missing session (`dump` takes an unambiguous prefix
  where the store's file names allow it; `overview` does not).
- Exit 2: no session with that id (`not found: no claude_code session with id "…"`, also when the
  store path does not exist), an id that names several sessions, or the store variable not set
  (`not found: CLAUDE_CONFIG_DIR is not set: no Claude Code store to read`). Exit 5: the store or
  the session's file cannot be read, as for `dump`.
- It does not take `--from-file` or `--children` (exit 1).

## `mukade dump`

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

The document holds `meta`, `library` and `messages`, and `children` with `--children`.

- **`dump` converts nothing.** Every tool call keeps its name, its arguments and the canonical form
  mukade read it as; reasoning keeps its text and opaque part. Conversion happens when the document
  is **written** ([`mukade write`](moving-sessions.md#mukade-write)), so one document written into
  any of the seven destination harnesses gives the result a hop would.
- It exports the session as it is, interrupted turns included; what is left out is decided at write.
- It takes `--compaction portable|summary` and `--intent`
  ([Make a long session smaller](what-travels.md#make-a-long-session-smaller)); `native` is refused,
  because the document is harness-neutral. It does not take the options of a destination
  (`--interrupted`, `--without-tools`, `--reasoning`, `--manifest`, …: exit 1).
- `--children` adds the session's subagent sessions to the document, in `children`
  ([Carry the subagent sessions](what-travels.md#carry-the-subagent-sessions)).

## A session of any size

`dump` reads the whole session and holds about five times its size. For a session you cannot afford
that for, two options of `dump` never refuse it for its size. They read one session of the store by
id and do not take `--from-file`, `--children`, `--all-branches` or a compaction.
[The guide](../reading-large-sessions.md) says which one to use and shows the library calls.

**`mukade dump <harness> <session-id> --clip <bytes>`**: the document `dump` prints, with every
string longer than `<bytes>` cut to a prefix (at least 1024; a smaller number is raised to it). The
messages are the full dump's, in its order. A `clipped` key says what was cut: the limit, how many
strings were cut, the bytes they lost, and `streamed`, whether the file was decoded one record at a
time.

```powershell
mukade dump claude_code YOUR_CLAUDE_SESSION_ID --clip 4096 --output C:\work\view.json
```

```json
{"meta":{…},"library":{…},"messages":[…],
 "clipped":{"max_string_bytes":4096,"strings":81,"bytes_dropped":189497,"streamed":false}}
```

`write` refuses a document with a `clipped` key, and writes nothing: its strings are cut, so it is
not a session to put in a harness (exit 2, `unsupported: <file>: this is a clipped document (dump
--clip): use a full export to import the session`).

**`mukade dump <harness> <session-id> --stream`**: the entries of the session in full, in the order
of a full read, **one JSON object per line** (`id`, `kind`, `raw`: the source records), then a last
line `{"meta": …}`. Each entry is written as soon as it is built. Use it to search or export every
word of a huge session. `--output <file>` writes the lines to a file.

```powershell
mukade dump claude_code YOUR_CLAUDE_SESSION_ID --stream --output C:\work\entries.jsonl
```

```json
{"id":"row-0","kind":{"meta":{"kind":"internal"}},"raw":[{"type":"queue-operation",…}]}
{"id":"fa9e158b-…","kind":{"user":{"text":"H27-TOOLS read alpha.txt and beta.txt","attachments":[]}},"raw":[{…}]}
{"meta":{"harness":"claude_code","id":"c45db7bc-…","source_sha256":"…"}}
```

Both work for every harness, but only some harnesses spare the memory:

| option | the session is never held whole | the session is read whole first |
|---|---|---|
| `--clip` | Claude Code, Codex and Pi, for a file over 16 MiB: it is decoded one record at a time. A smaller file is read whole and clipped | the other harnesses, then clipped |
| `--stream` | Claude Code and Pi | Codex, a Pi session with `context_edit` records (they rewrite earlier text), and the other harnesses |

- `--clip` and `--stream` go with `dump` only (exit 1 elsewhere), and not with each other.
- Piped into a reader that stops early, `--stream` stops there, quietly, with exit 0
  ([Rules for every command](commands.md#rules-for-every-command)). Any other failure to write its
  output (a full disk) is said as the system says it (`No space left on device (os error 28)`),
  exit 1: the output failed, not the session.
- A bad line in the middle of the file is an error naming it (`<file>:<line>`); a last line cut off
  by a hard kill is kept as text. Neither is a size refusal.

## See also

- [Getting started](getting-started.md): install mukade and make a first hop.
- [Commands and options](commands.md): every command, harness name and option in one place.
- [Work on disk and handoff](work-and-handoff.md): a session whose text cannot be read, continued from its folder.
- [Moving a session](moving-sessions.md): `write`, `hop` and the receipt.
- [Choose what travels](what-travels.md): compaction, intents, branches, subagents.
- [Stores, executables and files](configuration.md): store variables, `--root`, `--dest-root`, executables.
- [Harnesses](harnesses/README.md): one page per harness.
- [Exit codes and troubleshooting](troubleshooting.md): what a refusal means.
- [Reading a session of any size](../reading-large-sessions.md): the library calls behind `overview`, `--clip` and `--stream`.
- [Harness catalog](../reference/harness-catalog.md): the locations `harnesses` and `scan` consult.
