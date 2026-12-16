# Automation and hosts

Use this page when a program, not a person, drives mukade: a host that talks to `mukade serve`
the way the desktop window does, a Rust program that links the library, or a script that needs a
hop it can retry safely and control exactly. A person at a shell rarely needs it.

## Examples

```powershell
# Ask mukade serve one thing: it prints the protocol line, then the answer, and exits at the end of its input
'{"id":1,"op":"sessions","args":{"installation":"codex"}}' | mukade serve

# The fingerprint of a session's file, for a hop a script can retry safely
$file = (mukade overview codex YOUR_CODEX_THREAD_ID | ConvertFrom-Json).location
$sha = (Get-FileHash -Algorithm SHA256 $file).Hash

# Hop to a reserved session ID, and only while the source is unchanged
mukade hop codex YOUR_CODEX_THREAD_ID claude_code --dest-id 0d5c1f4e-2b7a-4c11-9e3d-5a6f7b8c9d01 --expect-sha256 $sha

# OpenCode: choose its primary agent and store metadata with the session
$env:OPENCODE_DB = 'C:\path\to\opencode.db'
mukade hop claude_code YOUR_CLAUDE_SESSION_ID opencode --project-id YOUR_OPENCODE_PROJECT_ID --model-provider YOUR_PROVIDER --model YOUR_MODEL --dest-agent build --metadata-file C:\work\metadata.json

# Explicit tool bindings instead of the destination catalog's defaults
mukade hop claude_code YOUR_CLAUDE_SESSION_ID codex --tool-map C:\work\tool-map.json

# No shell dialect: shell calls into Codex travel as text
mukade hop claude_code YOUR_CLAUDE_SESSION_ID codex --dest-shell none
```

On macOS or Linux the first three read (`jq` reads the JSON):

```sh
printf '%s\n' '{"id":1,"op":"sessions","args":{"installation":"codex"}}' | mukade serve
file=$(mukade overview codex YOUR_CODEX_THREAD_ID | jq -r .location)
sha=$(sha256sum "$file" | cut -d' ' -f1)
```

## `mukade serve`

The machine interface the desktop window uses: `mukade-ui` links nothing of Mukade and asks the
`mukade` beside it for everything it shows and does ([desktop](../desktop.md)). Any program can use
it the same way.

The released `mukade` is built without the chat: it refuses the `chat_…` operations (`this mukade was built
without the chat service`). `mukade-chat --serve` speaks the same protocol and answers them, and the window asks
it for those. A `mukade` built from source with its default features answers every operation.

It takes no options (`mukade serve` with an argument is exit 1, `serve takes no arguments`). The
stores, the data folder and the executables come from the variables, as for every command
([Stores, executables and files](configuration.md)).

### The protocol

1. Start `mukade serve` with its standard input and output as pipes.
2. Read the first line: `{"schema": "mukade.serve/1", "version": "<mukade's version>"}`. A change
   that breaks a reader changes the number; a new operation or a new key does not.
3. Write one request a line: `{"id": <number>, "op": "<operation>", "args": {…}}`. An operation
   that takes no arguments takes `{}`, or no `args` at all.
4. Read the answers, one a line, each with the id of its request, in the order the work ends:
   `{"id": 1, "ok": true, "result": …}` or
   `{"id": 1, "ok": false, "error": {"kind", "message", "exit_code"}}`.
5. Close its input when done. It finishes the accepted requests, including hops and imports, and
   exits 0. If a reply detects that the reader closed stdout, `serve` finishes the requests
   already running and exits 0 even if stdin is still open.

An error's `kind`:

| `kind` | means |
|---|---|
| `refused` | nothing changed: the request was refused, and the message says why |
| `not_found` | the installation or the session is not there (or not listed yet: below), or a hop's destination store is not named (`<variable> is not set: nowhere to write …`, exit code 2) |
| `failed` | the work failed |
| `outcome_unknown` | a write whose outcome is uncertain (exit code 5): inspect the destination before trying again |
| `unreachable` | the chat service did not answer |

`exit_code` is the one the command line would have exited with, where there is one; the key is
left out where there is none.

### How it answers

- The process keeps what it listed and the session it read last, so a large session is read once
  for its transcript, its turn limits and its raw pages.
- Requests run at the same time, each on a thread of its own, at most 32 at once: the next line is
  read when one of them ends. Send a request that needs the result of another only after reading
  that answer.
- `installations` lists every installation's sessions, and `sessions` lists one installation's when
  `installations` has not. `sessions` answers from that listing: ask `installations` again to see a
  session written since.
- `session_stamp`, `hop_options`, `hop`, `export`, `work`, `handoff_options` and `handoff` find the
  session among the sessions this process listed: list its installation first. Otherwise the
  answer is `not_found`, `<id> is not listed in <installation>: reload the list`. `resume` also
  finds a session not listed yet, such as one a `hop` just wrote.
- A line that is not a request is refused with its `id` when that is a number, else with the id
  `null`; an empty line is skipped. A line longer than 16 MiB is not read: it is refused with the
  id `null`.
- An argument an operation does not take is refused before anything is done.
- An unknown operation is refused, with the list of the operations it knows.
- An operation that stops unexpectedly is answered `failed`, `<operation> stopped unexpectedly`;
  the process goes on. A `hop` or an `import` that stops so is answered `outcome_unknown` instead:
  the session may already be written, so check the destination before writing it again.
- In a `mukade` built without the chat service (the cargo feature `chat`, below), every `chat_`
  operation is refused: `this mukade was built without the chat service`.
- The arguments are the operation's, by name; the forms of the results are the window's
  (`apps/desktop/src/types.ts`).

### Operations

Every argument in these tables is required unless it is marked optional.

**Installations and sessions**

| operation | arguments | answers |
|---|---|---|
| `installations` | `scan` (optional): folders to scan | the standard store of each harness, then what the folders hold (including Vago portable copies), each with its session count or why it could not be listed; `scans`: what each folder added. It reads every store again |
| `sessions` | `installation`: a key `installations` gave (a standard store's key is the harness's CLI name, `codex`) | the sessions it listed, children and forks included |
| `transcript` | `installation`, `id`, `turns` (0: all), `fresh` (optional: read the file again) | the conversation as rows, the last `turns` user turns |
| `session_stamp` | `installation`, `id` | `size:modified-ms` of the session's file, or null |
| `raw` | `installation`, `id`, `offset`, `limit` (1 to 200: a value outside is taken as the nearer one) | the native records of those entries |

**Moving and continuing**

| operation | arguments | answers |
|---|---|---|
| `hop_options` | `source`, `id` | the destinations, compactions, intents, subagents and forks of a hop, and whether the source can carry every branch (`all_branches_supported`) |
| `hop` | `args`: `source`, `id`, `dest`, `compaction`, and the options of the hop dialog (optional): `children`, `all_branches`, `reasoning`, `dest_shell`, `prompt` (the resume prompt), `intent`, `summary_model`, `keep_turns`, `context_window` (required with `native`), `max_output_tokens`, `model`, `model_provider`, `dest_version`, `cwd` (a full path: the folder the session is written for, instead of the source's), `without_tools`, `interrupted` | the receipt, with a `warning` when the session was written but its resume prompt or a subagent session failed, or its manifest or registry record was not kept, `earlier` (`dest_id`, `location`, `time`) when the hop registry knows the same unchanged session was already written into this destination (this write is a second copy), and `registry_error` when the registry could not record the write; the manifest is saved under `mukade-data/manifests/` |
| `export` | `installation`, `id`, `to` (optional; none: `mukade-data/exports/`) | the path and the message count from a fresh read of the native store |
| `import` | `document`, `into`, and optional: `prompt`, `cwd` (a full path, instead of the document's), `model`, `model_provider`, `dest_version` (the command line's `--cwd`, `--model`, `--model-provider`, `--dest-version`) | the receipt, with `earlier` and `registry_error` as for `hop` |
| `resume` | `installation`, `id` | opens the interactive resume in a new terminal; with a refusal, the command that continues it instead |
| `work` | `installation`, `id` | [`mukade work`](work-and-handoff.md#mukade-work) as JSON |
| `handoff_options` | `installation`, `id` | the destinations and the composed note, or why not |
| `handoff` | `installation`, `id`, `dest`, `note` | saves the note and starts the destination in a new terminal |

**Harnesses**

| operation | arguments | answers |
|---|---|---|
| `plugins` | `action`, `payload` (object) | [Plugin list, source checks and sync](plugins.md) |
| `harness_inventory` | none | each harness's binary, version, store and variables |
| `system_roots` | none | the folders a system scan reads |
| `scan_folder` | `dir` | the installations found below it |

**Chat** ([Local chat](chat.md))

| operation | arguments | answers |
|---|---|---|
| `chat_status` | none | the chat service: `running`, `stopped` or `unreachable` |
| `chat_rooms`, `chat_members`, `chat_ledger` | `cursor` (optional); `room_id`; `room_id`, and `cursor`, `since`, `text` (optional) | a page of the service's answer |
| `chat_write` | `operation` (open, close, reopen, delete, join, rejoin, leave, send), `args` (optional) | the service's answer, written as the room's host; any other operation is refused |
| `chat_start` | `port` (optional; `0`: a free one) | starts the service with this `mukade`; a failure reads `<code>: <message>`, `port_unavailable` when another program took the port |
| `chat_stop` | none | stops the service |
| `chat_launch` | `harness`, `room`, `role`, `listen`, `cwd` (optional: without it the terminal opens in `serve`'s own folder; one that is not a folder is refused) | runs `mukade chat launch` in a new terminal, in `cwd`; answers its command |

### An exchange

What a host reads and writes, in order (paths and IDs illustrative):

```text
{"schema":"mukade.serve/1","version":"0.0.1"}
{"id":1,"op":"sessions","args":{"installation":"codex"}}
{"id":1,"ok":true,"result":[{"id":"01a17e07-…","path":"C:\\Users\\you\\.codex\\sessions\\…","archived":false}]}
{"id":2,"op":"transcript","args":{"installation":"nowhere","id":"x","turns":0}}
{"id":2,"ok":false,"error":{"kind":"not_found","message":"no installation nowhere: reload the list","exit_code":2}}
```

## Using mukade as a library

Mukade is a library first. `mukade::hop(&HopRequest { … })` does what the command does, with typed
errors: `HopError::ResumeFailed` carries the written session's receipt.

```sh
cargo add mukade --git https://github.com/acaprino/mukade.git
```

- **Every branch.** `HopRequest.all_branches` is `--all-branches`, refused with a summary from the
  source's model, as the CLI refuses it. `mukade::hop::reads_all_branches(harness)` says whether a
  source can take it, without reading anything, so a host offers the option only there: the desktop
  app reads it as `all_branches_supported` in the answer of `hop_options`.
- **A session too large to hold.** A host that shows or searches a session it cannot afford to hold
  whole asks the reader for less ([ADR-0004](../adr/ADR-0004-size-agnostic-session-reads.md),
  [Reading large sessions](../reading-large-sessions.md)):

  | call | gives | own implementation |
  |---|---|---|
  | `Reader::overview` | one session's listing row, from the two ends of its file | Claude Code, Codex, Pi |
  | `Reader::read_clipped` | the full read with every string longer than a limit cut, never refused for size; past 16 MiB the file is decoded one record at a time | Claude Code, Codex, Pi |
  | `Reader::read_streamed` | the full entries, one at a time | Claude Code, Pi |

  The other harnesses (and Codex for `read_streamed`) read the session whole.
- **Features.** The chat service is the cargo feature `chat` (default on), its
  [remote members](chat-remote.md) the feature `remote` (default on, with `genai` and the operating
  system's TLS; it needs `chat`). `default-features = false` leaves the readers and writers.
- **Asking a harness.** `mukade::ask::ask` and `mukade::models::list_models` are what
  [`mukade ask` and `mukade models`](ask-and-models.md) do, with no `chat` feature needed.

The calls, with an example: [README, Rust library](../../README.md#rust-library).

## Host and automation options

Options of `hop`, `write` and `document` for a host or a script that needs control over where the
session lands and what it is written with.

| option | rule |
|---|---|
| `--expect-sha256 <hash>` | `hop` only; 64 hex digits, either case (another value: exit 1). Checks the captured source fingerprint before writing or starting a source-model summary; a mismatch is refused (exit 2). It covers the selected source in its entirety: an appended file changes it |
| `--dest-id <id>` | reserves the destination session ID, one the destination's store does not hold yet: `ses_<id>` for OpenCode, a UUID for Claude Code, Codex, Pi and Antigravity, `session-<uuid>` (or a bare UUID, written as `session-<uuid>`) for DeepSeek Harness; an ID of none of these forms is exit 1. An ID the store already holds is refused before anything is written (exit 2: Retrying safely, below). Hermes refuses it (exit 1): Hermes allocates the id |
| `--dest-path <path>` | `hop` and `write` to Claude Code, Codex or Pi reserve the destination file. Use an absolute path inside the destination root without `..`. Other destinations refuse it (exit 2). `hop` checks it before reading the source or asking its model |
| `--dest-agent <name>` | OpenCode only: the primary agent (every other destination refuses it, exit 1) |
| `--metadata-file <path>` | OpenCode only: a JSON object stored as session metadata; a regular file of at most 1 MiB; protect it like the session |
| `--tool-map <path>` | explicit bindings instead of the destination catalog's defaults (below) |
| `--dest-shell <s>` | the shell the destination runs, over the one mukade reads from its configuration: `bash`, `sh`, `zsh`, `dash`, `ksh`, `posix`, `powershell`, `pwsh` (a path to one too); `none`: no dialect (shell calls into Codex, OpenCode, Pi and DeepSeek Harness as text; Claude Code's offered set unchanged). Decides whether shell calls are translated ([Tool calls and reasoning](what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when)), and is recorded where the destination records one |

Given to a command that does not take them, `--expect-sha256`, `--dest-id`, `--dest-path`,
`--dest-agent`, `--metadata-file` and `--tool-map` are a command-line mistake (exit 1).

- **The fingerprint.** It is the manifest's `source.content_sha256`. For a session its store keeps
  in a file of its own (Claude Code, Codex, Pi, DeepSeek Harness) it is the SHA-256 of that file's
  bytes: `Get-FileHash -Algorithm SHA256 <file>` (or `sha256sum <file>`) gives it before the first
  hop, `<file>` being the `location` of the session's `overview` or list row. For a Codex thread over
  several files, and for the other sources, it is a hash of what mukade read (the files of the
  thread; OpenCode's export; the records of Hermes, Antigravity CLI, Antigravity IDE and VS Code
  Copilot): take it from the manifest of an earlier hop
  ([Reading the receipt and the manifest](moving-sessions.md#reading-the-receipt-and-the-manifest)).
- **OpenCode IDs and metadata.** To import with `--dest-id` or `--metadata-file`, select a
  persistent destination database with `OPENCODE_DB`, `hop --dest-root` or `write --root`. Mukade
  refuses the import with exit 2 if the selection is missing or is `:memory:`. It verifies the
  resulting ID and metadata after the native import. Exit 5 reports an uncertain result and its
  ID if the import cannot be confirmed. Inspect the destination before retrying.
- **Retrying safely.** State both `--dest-id` and `--expect-sha256`, so the second run lands on
  the same destination, and only while the source is unchanged. What the first run wrote is never
  overwritten; the second run is refused before anything is written:
  - Two Mukade processes reserving an ID in the same store take turns checking and writing it.
  - An ID the destination's store already holds is refused, whatever `--cwd` names (exit 2):
    `unsupported: Codex already has a session <id> (<where>): --dest-id must name an id its store does not hold`.
    `<where>` is the file that holds it (Claude Code, Codex, Pi), the session's folder (DeepSeek
    Harness, where a bare UUID and `session-<uuid>` are one ID), the database (OpenCode) or the
    conversation file (Antigravity: `Antigravity already has a conversation <id> (…)`).
  - For OpenCode the ID is looked up in the database `OPENCODE_DB` or `--dest-root` names, which
    `--dest-id` needs anyway (above). After an uncertain import (exit 5), the same hop finds the ID
    there, if the import did write it, and is refused (exit 2) without starting the import again.
  - A `--dest-path` file that exists already is refused when the write starts:
    `write failed: destination already exists` (exit 4). If you wrote the file outside the
    harness's session directories or with an extension it does not list, repeat its exact
    `--dest-path` on a retry so Mukade can check that file.
- **Tool map file.** A JSON array of `[source, destination, original, mapped]` tuples: two tool
  names (1 to 256 bytes each) and the two JSON objects the conversation holds and the destination
  should receive. An entry applies to a call of that source tool with exactly that input. A regular
  file of at most 4096 entries and 1 MiB; a malformed map is refused before anything is written
  (`invalid tool map`, exit 1). For example, a Claude Code `Bash` call written as Codex's
  `exec_command` (illustrative):

  ```json
  [["Bash", "exec_command", {"command": "ls"}, {"cmd": "ls"}]]
  ```

## See also

- [Desktop guide](../desktop.md): the window that drives `mukade serve`.
- [Asking a harness](ask-and-models.md): `mukade ask` and `mukade models` from a script.
- [Moving a session](moving-sessions.md): `hop`, `write`, `document`, the receipt and the manifest.
- [Choose what travels](what-travels.md): compaction, branches, subagents, tool calls and reasoning.
- [Commands and options](commands.md): every option, and which commands take it.
- [Stores, executables and files](configuration.md): the variables `serve` and every command read, and where mukade writes.
- [Exit codes and troubleshooting](troubleshooting.md): what each exit code means.
- [README, Rust library](../../README.md#rust-library): the library calls, with an example.
