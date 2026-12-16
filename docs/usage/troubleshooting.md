# Exit codes and troubleshooting

Read this page when a command failed, refused or was slow: what its exit code means, the cause and
the fix of each message by topic, and how fast mukade should be.

## Examples

```powershell
# Which harness store a folder holds, with the evidence
mukade detect 'D:\backup\claude-config'

# Whether each harness's executable is found, where, and which version it reports
mukade harnesses

# The exit code of the last command: 0 done, 1 a mistake, 2 refused, 4 failed, 5 recovery needed
mukade overview claude_code YOUR_CLAUDE_SESSION_ID; $LASTEXITCODE

# Where the time of a hop went, phase by phase, on stderr
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --timing

# Skip the question to the destination: state its version
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --dest-version 1.7.0

# Which data folder the chat service uses: compare it between two terminals
mukade chat status

# Whether the key variable of each endpoint profile is set in this terminal (key_set)
mukade chat endpoints
```

On macOS or Linux the exit code is `$?`:

```sh
mukade overview claude_code YOUR_CLAUDE_SESSION_ID; echo $?
```

## Exit codes

| code | meaning |
|---|---|
| 0 | done |
| 1 | a command-line mistake (unknown option, a flag without its value, an unexpected argument, an option the command does not take, a bad value: [Rules for every command](commands.md#rules-for-every-command)), or another error outside the codes below, such as a document that cannot be read or parsed, a `MUKADE_DATA_DIR` that is not absolute (outside `chat`), or a refused `--root` (it holds several installations, or no harness is named and it holds none mukade recognizes) |
| 2 | refused with a reason; nothing was written: the session is not there, the store is not configured (the source's, a destination's, or the one `list` reads), the ID is ambiguous, the reserved `--dest-id` is already in the destination's store, the source changed (`--expect-sha256`), the request is not supported (a resume prompt starting with `-`, `--compaction portable` on a source that never compacted, `--all-branches` on a harness other than Claude Code, Codex and Pi, a clipped document given to `write`, a legacy Antigravity conversation, …), the chat data folder is refused (`data_folder_refused`), or an endpoint profile refuses what was asked (a rule of `chat endpoints add`, a remote member's `--max-tokens` above half the profile's window) |
| 4 | failed and nothing changed: the plan would be refused by a provider, the source's model could not write the summary, the write failed before starting the destination import (a destination version or OpenCode provider that is not known), an OpenCode or Hermes destination whose executable could not be started, or a [remote member](chat-remote.md)'s provider refused it (`provider_failure`) |
| 5 | recovery is needed: the source could not be read, an external import has an uncertain outcome, the session was written but the resume failed, `--children` wrote the session but not all its subagent sessions, or the session was written but `--manifest` could not be saved. A failed resume or child still prints its receipt and saves `--manifest`; an uncertain import names its destination ID |

A program that closes mukade's output early (`mukade list claude_code | head -1`) ends the command
there, quietly: nothing on stderr, exit 0. A failure of the command itself keeps its message and
its code; `write` and `hop` save `--manifest` before they print the receipt, so a closed output
does not lose it ([Rules for every command](commands.md#rules-for-every-command)).

[`mukade ask`](ask-and-models.md#mukade-ask) and [`mukade models`](ask-and-models.md#mukade-models)
use the same codes: 2 an option the harness cannot honour or a harness without a list, nothing
started; 4 the run or the listing failed, ran out of time or was interrupted; 5 (`ask`) failed and
left a session in the harness's store, the command that removes it named.

The session commands (`hop`, `write`, `document`, `dump`, `list`, `overview`, `work`, `handoff`)
print a refusal or a failure on stderr, and its first words tell the code:

| code | the message starts with |
|---|---|
| 2 | `not found:`, `unsupported:`, `source changed:` |
| 4 | `write failed:`, `the plan would be refused by a provider:`, `summary failed:` |
| 5 | `could not read the source:`, `write outcome unknown for session <id>`, `resume failed:`, `a subagent session was not written:`, `a subagent session may be written, check the destination:`, `the session was written (<location>), but its manifest could not be saved` |

A `mukade chat` command that fails prints `<code>: <message>` on stderr
(`key_missing: environment variable … is not set; …`). The codes `storage_failure`, `storage_low`,
`not_implemented`, `server_stopping`, `transport_failure`, `port_unavailable`, `protocol_failure`
and `provider_failure` exit 4; every other code exits 2. A data folder refused before the command runs
is said the same way on every chat command that needs the folder, `endpoints` and `remote`
included: `data_folder_refused: MUKADE_DATA_DIR must be absolute`,
`data_folder_refused: Chat data directory is inside a project; …`, exit 2
([The data folder](chat.md#the-data-folder)). A usage mistake prints the message alone and exits 1
(`unknown chat command bogus; see mukade chat --help`).

## Troubleshooting

Find the group of your task, then the message or the symptom. The last column links the page that
explains the topic.

### Finding the session or the harness

| symptom | cause and fix | see |
|---|---|---|
| No store or session found: `not found: CLAUDE_CONFIG_DIR is not set: no Claude Code store to list` (`list`; `overview`, `work`, `handoff`, `dump` and a hop's source say `store to read`), `not found: no claude_code session with id "…"`, `not found: PI_CODING_AGENT_DIR is not set: nowhere to write the Pi session` (a hop's or a write's destination), all exit 2 | check the variable, `--root`, source ID and whether the project/store holds that session; `mukade detect <path>` prints evidence. A store path that does not exist lists nothing (exit 0), for every harness: check the path when a list is empty | [Stores](configuration.md#stores), [`list`](finding-sessions.md#mukade-list), [`detect`](finding-sessions.md#mukade-detect) |
| Detection ambiguous or empty | name the harness explicitly; a newly created empty store has no layout to infer (`no harness store recognized in <dir>: state the harness explicitly`, exit 1). A folder that holds several installations is refused with the list of their stores (exit 1): pass one of them as `--root` | [`detect`](finding-sessions.md#mukade-detect), [`scan`](finding-sessions.md#mukade-scan) |
| Cannot run the executable | verify the launcher path, runtime and permissions. A custom OpenCode source needs `MUKADE_OPENCODE_EXE`; a destination uses its flag or variable. `mukade harnesses` shows the executable it finds and where it came from | [Executables](configuration.md#executables) |
| Codex version or OpenCode project/model missing: ``write failed: Codex needs the destination's cli_version (`--dest-version`) …``, ``write failed: OpenCode needs the destination's provider id (`--model-provider`) …`` (exit 4) | pass `--dest-version`, `--project-id`, `--model-provider`, `--model` | [Codex CLI](harnesses/codex.md), [OpenCode](harnesses/opencode.md) |

### Work and handoff

| symptom | cause and fix | see |
|---|---|---|
| `unsupported: this session has no folder on this machine: there is nothing local to continue from` (exit 2) | the session's row has no folder, so there is nothing local to read or start on | [`work`](work-and-handoff.md#mukade-work), [`handoff`](work-and-handoff.md#mukade-handoff) |
| `unsupported: <dest> cannot be started with a first prompt yet (verified: claude_code, codex, antigravity)` (exit 2) | only a destination whose catalog entry has `interactive_start` is offered. Hop into the other harness instead, if the session can be read | [`handoff`](work-and-handoff.md#mukade-handoff), [`hop`](moving-sessions.md#mukade-hop) |
| `no git repository in <folder>` where the work should be | the folder is inside no repository and its direct children hold no `.git`: a repository two levels down is not looked for | [`work`](work-and-handoff.md#mukade-work) |
| a hosted chat is missing from `list codex` | its project has no local folder, or `sqlite/codex.db` or `state_<n>.sqlite` is missing, locked or laid out by another Codex version: nothing is listed from it, and the rest of the listing is as it was | [The list output](finding-sessions.md#the-list-output), [Codex CLI](harnesses/codex.md#chats-hosted-by-chatgpt) |

### Writing

| symptom | cause and fix | see |
|---|---|---|
| `write failed: mukade could not create its temporary directory …` (exit 4, a hop to OpenCode or Hermes; a summary and an `ask` say the same after `summary failed:` and `could not prepare the run:`) | the data folder cannot be written; nothing was written. Set `MUKADE_DATA_DIR` to an absolute writable folder | [When the data folder cannot be written](configuration.md#when-the-data-folder-cannot-be-written) |
| External OpenCode import uncertain (exit 5) | the error names the attempted session ID: check it and its provenance in the selected database before retrying; a zero exit from the underlying command does not prove the import | [OpenCode](harnesses/opencode.md), [host options](automation.md#host-and-automation-options) |
| A child write failed (`hop --children`, exit 5) | the session and the children before the failed one are written; the receipt on stdout and `--manifest` list them, and each later child is a `not written, an earlier child failed` loss line. Fix the cause the error names, then hop again with a fresh `--dest-id`: a `--dest-id` the destination's store already holds is refused (exit 2, nothing written), and a file already written is never overwritten ([Retrying safely](automation.md#host-and-automation-options)). Without `--dest-id` a repeated hop writes the session and its children again under new ids | [Carry the subagent sessions](what-travels.md#carry-the-subagent-sessions) |
| Manifest could not be saved: `the session was written (<location>), but its manifest could not be saved to <path>` (exit 5) | the session was still written, its receipt is on stdout: save the receipt's `manifest` field, do not run again | [Reading the receipt and the manifest](moving-sessions.md#reading-the-receipt-and-the-manifest) |
| Path problem on Windows | Pi files a session under a folder named after the whole project path, which can pass 260 characters: use a shorter `--cwd` | [Pi](harnesses/pi.md) |

### Summary

| symptom | cause and fix | see |
|---|---|---|
| `summary failed: …` (exit 4) | nothing was written. The message names the command (prompt shown as `<summary prompt v1>`), its exit status and output: a login or quota problem of the source harness, an unreachable model (`--summary-model`), a run past `--summary-timeout`, or a model that called a tool. If OpenCode's fork could not be deleted, it ends with the command that removes it | [`summary`](what-travels.md#summary-the-sources-own-model-writes-one) |
| `unsupported: the summary prompt cannot be passed through the batch launcher …` (exit 2) | `intent-prompts/<name>.md` holds a character a `.cmd` shim cannot carry, or starts with `-`: only ASCII letters, digits, spaces and `.,;:()` pass (line breaks are folded to spaces first). Name the harness's native executable, or edit the prompt to that subset | [Choose what the summary emphasizes](what-travels.md#choose-what-the-summary-emphasizes) (the characters) |

### Resume and interrupted turns

| symptom | cause and fix | see |
|---|---|---|
| Resume fails after a successful write (`resume failed: …`, exit 5) | the session exists; its receipt is on stdout and `--manifest` is saved: use its `id` and `location`, since retrying creates another session. Check configuration and credentials in the process environment | [Resume](configuration.md#resume) |
| The destination carries on from a half-written answer | the interrupted turn's work travelled (the default): hop again with `--interrupted drop`; the first session stays | [Interrupted turns](what-travels.md#a-session-with-interrupted-turns) |
| `--interrupted drop` kept a reply that was cut | no sign of the interruption in the source, or the document came from `dump`: hop from the source itself, check `dropped_interrupted_steps` | [Interrupted turns](what-travels.md#a-session-with-interrupted-turns) |
| `unknown --interrupted … (keep, drop)` or `--interrupted is supported only by hop, write and document` (exit 1) | the mode is `keep` or `drop`; `dump` and `list` do not take it | [Interrupted turns](what-travels.md#a-session-with-interrupted-turns) |

### Chat

How each failure is printed, and its exit code: [Exit codes](#exit-codes). A refused data folder
(the first four rows) is printed after `data_folder_refused:` and exits 2, on every chat command
that needs the folder.

| symptom | cause and fix | see |
|---|---|---|
| `Chat data directory is inside a project; set an external MUKADE_DATA_DIR` | the data folder is inside a git checkout, typically `target/release/mukade-data` or `release/mukade-data` of a source build: copy the executables out of the clone, or set `MUKADE_DATA_DIR` to an absolute folder outside it, the same for every command | [The data folder](chat.md#the-data-folder) |
| `Chat data directory is inside a native harness store` | the data folder is inside a harness's own store: move it out | [The data folder](chat.md#the-data-folder) |
| `Chat data directory is inside a configured workspace or synchronized folder` | the data folder is under OneDrive, Dropbox, Google Drive, or a folder of `MUKADE_WORKSPACE_ROOTS` or `MUKADE_SYNC_ROOTS`. On Windows 11 the Desktop and Documents are often in OneDrive: use a folder such as `C:\mukade-data` | [The data folder](chat.md#the-data-folder) |
| `Cannot safely access chat storage; select an owned local MUKADE_DATA_DIR …` | the data folder or its `bus` folder is a link or a junction, is not on a local drive, or cannot be read: pick a plain folder on a local drive | [The data folder](chat.md#the-data-folder) |
| `transport_failure: Chat storage entry … is unknown, a link, or not private to this user …` (exit 4, from the command that starts the service) | the data folder is fine, but one entry inside its `bus` folder failed its check: a file or folder Mukade does not keep there, a link or junction, a file with more than one name, or one owned by another user. Mukade's own `adapters` (hook state, launch files) and `backups` folders are accepted at every depth. Remove the entry named, or give it back to your user | [The data folder](chat.md#the-data-folder) |
| `port_unavailable: Chat loopback port is unavailable; …` (exit 4, from the command that starts the service) | another program listens on the port the service used last (kept in `bus/config.json`). Stop that program, or start the service on another port: `mukade chat start --port <n>`, or **Start on a new port** in the window's chat. A harness connected with `mukade chat connect` keeps the old address: connect it again | [The service and its commands](chat.md#the-service-and-its-commands) |
| `storage_low: less than 1 GiB free on the disk of …` or `storage_low: The bus folder has less than 1 GiB free` (exit 4) | the disk of the data folder has less than 1 GiB free: free space there, or set `MUKADE_DATA_DIR` to a folder on another disk | [The data folder](chat.md#the-data-folder) |
| `chat status` says `stopped` while another terminal started the service | the two use different data folders: different `MUKADE_DATA_DIR` values or, with the variable unset, two copies of the executable, each with its own `mukade-data` beside it. Compare the `data_dir` each `chat status` prints | [The service and its commands](chat.md#the-service-and-its-commands) |
| A launched Codex never joins the room | Codex has not trusted mukade's hooks: run `mukade chat trust codex` once, and again after the executable moves | [Trust Codex's hooks once](chat.md#trust-codexs-hooks-once) |
| `not_host` | `set-role` or `retire` was given the handle of a member the host did not create; or a `rejoin` with the member credential named a member the host created: the host recovers it with `rejoin … --host` | [The host](chat.md#the-host) |
| `host_member` | `set-role` or `retire` named a member the host created | [The host](chat.md#the-host) |
| `stale_member` | the member left the room, or a `rejoin` gave it a new handle (a `join` never replaces a handle: it makes a new member). `mukade chat rejoin --room-id <id> --member-id <member_id>` gives a new handle; add `--session-id <id>` to keep the member's session binding, which a rejoin otherwise clears. For a launched instance, launch it again instead: its hooks do not learn a handle given by hand | [By hand](chat.md#by-hand-the-operations-as-commands) |
| An instance does not see a message | only a message addressed to a listening instance wakes it; one written to the whole room comes at its next prompt. It is not listening when it was launched without `--listen`, when the `--listen` time after its last turn ran out, or after `--max-wakes` restarts (10 by default). An instance added with `connect` sees messages only when its model calls `chat_read` or `chat_wait` | [Ways into a room](chat.md#ways-into-a-room) |

### Remote members

| symptom | cause and fix | see |
|---|---|---|
| `key_missing: environment variable … is not set` (exit 2) | `mukade chat remote` reads the key from the variable the profile names, in its own terminal: set it there (`set`, `$env:`, `export`) and start it again. `mukade chat endpoints` shows `key_set` | [Put a model in a room](chat-remote.md#put-a-model-in-a-room) |
| `key_unusable: environment variable … holds a control character inside the key` (exit 2) | the spaces and line breaks around the key are removed, but one inside it is refused: set the variable to the key alone | [Put a model in a room](chat-remote.md#put-a-model-in-a-room) |
| `unknown_endpoint: no endpoint named …` (exit 2) | no profile has that name: add one with `mukade chat endpoints add`, list them with `mukade chat endpoints` | [Endpoint profiles](chat-remote.md#endpoint-profiles) |
| `invalid_endpoint` | the profile was refused before anything was written: the message says which rule (a key over plain `http` to another computer, a credential in the URL, a key given to `--key-env` instead of its variable's name, a model name the library would rename, a window or limit out of range, `--output-field` on a protocol other than `openai-chat`) | [Endpoint profiles](chat-remote.md#endpoint-profiles) |
| `endpoints_unreadable` | `endpoints.json` was edited by hand and no longer reads, or holds a profile that does not check (perhaps written by another version of mukade): `mukade chat endpoints add <name> … --replace` writes it again and `mukade chat endpoints remove <name>` takes it out; the list and `chat remote` refuse the file until then | [Endpoint profiles](chat-remote.md#endpoint-profiles) |
| `member_name_taken` from `chat remote` | the room already used the profile's name and `-2` … `-9`: a room never gives a name twice. Choose another with `--name` | [Put a model in a room](chat-remote.md#put-a-model-in-a-room) |
| A remote member answers nothing | a message must address it (`@gpt …`); one to the whole room is not answered. Started again, it has a new name (`gpt-2` …): address the one its `joined` line shows. It also left once it gave `--max-replies` answers, or after `--listen` with nothing for it: see its last JSON line | [What it does](chat-remote.md#what-it-does) |
| `<name> could not answer: the provider answered HTTP 401` (exit 4) | the key is wrong or lacks access to the model; 404 is often a wrong `--base-url` or model id. A 400 is a request the model refuses: a context larger than its real window, when half of it was refused too (declare the window it really has), or a reasoning model reached through an alias that needs `--output-field max_completion_tokens`. The provider's own text is never shown: try the key with the provider's console | [Provider recipes](chat-remote.md#provider-recipes), [What it does](chat-remote.md#what-it-does) |
| The `replied` line has a `warning` about the context | the server counted far fewer prompt tokens than it did before for as much text: it cut the room's history. Raise the server's context length (Ollama's `num_ctx`), or declare the window it really has. With `context_limit`, the provider refused a longer context and the member now sends at most that much: declare the window it really has (`endpoints add … --replace --context-window`) | [What it does](chat-remote.md#what-it-does), [Servers on this computer](chat-remote.md#servers-on-this-computer) |

### Speed and memory

| symptom | cause and fix | see |
|---|---|---|
| Slower than the [Speed](#speed) table | run with `--timing`: a large `probe …` line is a harness started to ask its version or project; pass `--dest-version` (and `--project-id`) | [What makes it fast](#what-makes-it-fast-and-what-you-can-do) |
| "The paging file is too small" / "memory allocation failed" | out of memory (a 30 MB session needs about 300 MB): close other programs and retry; nothing is half-written, because a session is written to a temporary file and renamed into place | [Speed](#speed), [A session of any size](finding-sessions.md#a-session-of-any-size) |

## Speed

Measured on this repository's release build, hopping a Claude Code session of that size (mostly tool
output, like real ones) into Pi, Claude or Codex:

| source session | time (Pi, Claude or Codex as destination) | peak memory |
|---|---|---|
| 1 MB | 30–35 ms (`dump` alone: 24 ms) | not measured |
| 10 MB | 185–240 ms (`dump` alone: 150 ms) | about 100 MB |
| 30 MB | 440–630 ms (`dump` alone: 420 ms) | about 300 MB |

Before the work on speed the same hops took 83, 556 and 1657 ms. The time is proportional to the
size of the session, because every record is read and decoded once.

### `--timing`

`--timing` prints the phases on stderr. A real run, `hop claude_code … pi --compaction portable` on
the 5-message fixture:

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

A phase prints when it ends, so a nested one comes first:

- `serialize + write file` is inside `write files`;
- `resumed branch`, `entries` and `finish` are inside `build entries`;
- `fingerprint (parallel)` runs on a second thread while the file is parsed;
- builds made after this recording also print `read source` after `build entries`: it spans the
  whole read of the source, from `read file` to `build entries`.

With `--dest-version` the `probe destination version` line is gone: the version is not asked.

### A session too large to read whole

[`dump --clip` or `--stream`](finding-sessions.md#a-session-of-any-size) reads it. Measured on a
synthetic Claude Code session of 229 MiB, release build, one process per read:

| read | time | memory |
|---|---|---|
| the whole read | 1.1 s | 612 MiB |
| `--clip 4096` | 1.0 s | 70 MiB |
| `--stream` | 1.4 s | 50 MiB |

([measurements](../reading-large-sessions.md#measured))

### What makes it fast, and what you can do

- **The file formats are not the cost.** Claude Code, Codex and Pi store JSON Lines and OpenCode
  SQLite; mukade reads and writes them as they are. Decoding is spread over up to 8 threads for
  large files (from 2 MiB); the fingerprint is hashed on another thread.
- **Asking the destination its version is the real cost for small sessions.** Pi's `--version`
  takes about half a second (it starts Node), so mukade reads the version from the npm package the
  launcher starts. A native binary is asked once; the answer is remembered by path, size and
  modification time in `mukade-data/cache` ([Where its files go](configuration.md#where-its-files-go)).
- **To skip the question, state the facts:** `--dest-version`, and for OpenCode `--project-id`,
  `--model-provider`, `--model`. A `--resume-prompt` starts the destination and a model: that time
  is not mukade's.

## See also

- [Stores, executables and files](configuration.md): the variables, the executables, and what mukade writes where.
- [Commands and options](commands.md): which options each command takes, and the rules every command follows.
- [Finding and reading sessions](finding-sessions.md): `harnesses`, `scan`, `detect`, `list`, and reading a session of any size.
- [Moving a session](moving-sessions.md): `hop`, the receipt and the manifest.
- [Choose what travels](what-travels.md): compaction, summaries, interrupted turns, subagents.
- [Local chat](chat.md) and [Remote room members](chat-remote.md): the chat service and its members.
- [Asking a harness](ask-and-models.md): the exit codes of `ask` and `models` in detail.
