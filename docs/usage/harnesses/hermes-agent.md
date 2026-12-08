# Hermes Agent

Hermes Agent is Nous Research's Python agent, run as `hermes`, which keeps every session of a
profile in one SQLite database, `state.db`. This page is for a person who uses Hermes with mukade;
install, store layout and how mukade reads and writes it are on the
[technical page](../../harnesses/hermes-agent.md).

## At a glance

| | |
|---|---|
| CLI name | `hermes` |
| Source, destination | both; a destination only through Hermes's own `hermes sessions import` |
| Store | `HERMES_HOME` (the folder holding `state.db`), or `--root`: required by `list`, `overview`, `dump`, `write` and `hop`, even for a standard install (an empty variable is no root). Default, which only `mukade harnesses` falls back to: `%LOCALAPPDATA%\hermes` on Windows, `~/.hermes` on macOS and Linux. Read read-only, without starting Hermes; schema 32 and later; an older store is refused, naming it |
| Executable | `--hermes-exe <path>` or `MUKADE_HERMES_EXE`, else `hermes` on `PATH`, else `%LOCALAPPDATA%\hermes\bin\hermes.exe` or `%LOCALAPPDATA%\hermes\hermes-agent\.hermes\bin\hermes.exe` (Windows), `~/.local/bin/hermes` (macOS, Linux), else the bare name `hermes` |
| Written by | `hermes sessions import --from claude`, run by mukade on a Claude-shaped file it writes and then deletes, with `HERMES_HOME` set to the destination. Mukade never opens `state.db` for writing |
| Session id | Hermes's own (`YYYYMMDD_HHMMSS_<hex>`); `--dest-id` is refused (exit 1), and so is `--dest-path` (exit 2) |
| Tool calls | none translated: every call, its arguments and its result travel as text inside the turns (`tools_text_form`) |
| Reasoning, model, images | none written: the import has no place for reasoning or a model; an image becomes `[image]` |
| Native compaction | ❌ `--compaction native` toward Hermes is refused (exit 2) |
| Resume | the receipt's `hermes chat -Q --resume <id> -q`, with a prompt added; interactive `hermes --resume <id>` (the desktop app's resume). Keep `HERMES_HOME` set |
| Archived | `archived` is `true` when Hermes marked the session archived or auto-archived |
| Subagents | `list --children` adds the `delegate_task` sessions and the runs Hermes hides; `hop --children` into Hermes imports each child as a session of its own (about a minute each), unlinked |
| Forks | a `/branch` copy is listed as a fork; written into Hermes, no link |
| Chat | no `launch` adapter and no `connect` file; `trust` is refused (`hermes has no chat adapter yet`, exit 2). Hermes takes part [by hand](../chat.md) |
| Ask, models | `ask`: yes, through `hermes chat -Q --oneshot --query-file - --format stream-json`, the prompt on stdin. `models`: refused (exit 2), Hermes chooses in an interactive picker |
| Handoff | not a destination: refused (exit 2) |

## Examples

```powershell
# Point mukade at the store (required, even for a standard install)
$env:HERMES_HOME = "$env:LOCALAPPDATA\hermes"          # macOS/Linux: export HERMES_HOME=~/.hermes
# The sessions Hermes's own `sessions list` shows; --children adds subagents and hidden runs
mukade list hermes
mukade list hermes --children
# One session's row, and the session as one harness-neutral document
mukade overview hermes YOUR_HERMES_SESSION_ID
mukade dump hermes YOUR_HERMES_SESSION_ID --output C:\work\session.json
# Out of Hermes: continue it in Claude Code
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
mukade hop hermes YOUR_HERMES_SESSION_ID claude_code --cwd 'C:\work\my-project'
# Into Hermes: the import takes about a minute, and the id in the receipt is Hermes's
mukade hop claude_code YOUR_CLAUDE_SESSION_ID hermes --cwd 'C:\work\my-project'
# Continue what was written, HERMES_HOME still set: one question, or interactively
hermes chat -Q --resume NEW_SESSION_ID -q "where were we?"
hermes --resume NEW_SESSION_ID
# Ask it once, with a provider and a model; arguments after -- go to Hermes
mukade ask hermes --provider custom --model my-model "hi" -- --base-url http://127.0.0.1:8080/v1
# Take part in a chat room by hand: Hermes runs the operations as shell commands
mukade chat join --room-id ROOM_ID --harness hermes --role peer
```

The `list`, `overview`, `dump` and `hop` lines were run against a `state.db` built from the
repository's fixture (`fixtures/hermes`), on Linux; the import, the resume, `ask` and the chat need
Hermes itself and were not run for this page.

## Notes

- **Source.** `list hermes` reads `<HERMES_HOME>/state.db` read-only, without starting Hermes. It
  lists what Hermes's own `sessions list` lists: the sessions of the sources `oneshot`, `tool` and
  `kanban` (finite runs, integrations, workers) are left out, and so are the subagent sessions and
  the superseded half of a rotated compaction chain. `list --children` and the desktop app add them.
  Any session is readable by id. A store older than schema 32 is refused, naming it.
- **Ids.** `overview` takes the whole id a listing shows. `dump` and `hop` take the whole id, or the
  start of exactly one id.
- **A Hermes export as the source.** `--from-file` reads one session from a
  `hermes sessions export --format jsonl` file, without the store.
- **A named profile** is another store: `<root>\profiles\<name>\` has its own `state.db`. Pass its
  folder as `--root` or `HERMES_HOME`.
- **Destination.** Mukade runs `hermes sessions import --from claude` on a file it writes, then
  deletes the file. That keeps user and assistant text only: every tool call and result is text
  inside the turns, no model or reasoning is recorded, and an image is `[image]`. Consecutive turns
  of one role are merged, and a user turn that opens with a context tag (`<system-reminder>`,
  `<environment_context>`, …) is dropped as injected context.
- **Refused toward Hermes:** `--dest-id`, `--dest-agent` and `--metadata-file` (exit 1, a
  command-line mistake: the same as for any destination that does not take them); `--dest-path` and
  `--compaction native` (exit 2, unsupported). Each is refused before anything runs.
- **The folder and the title.** Hermes keeps the working directory only when it exists on this
  machine: otherwise the written session names none and the receipt's `cwd` is `null`. Hermes titles
  an import `Imported from Claude Code: <first line>` when it titles it in time; it may leave one
  untitled.
- **Resume.** The receipt's command is `hermes chat -Q --resume <id> -q`; interactively
  `hermes --resume <id>`. `--resume-prompt` runs it with `HERMES_HOME` set to the store written to.
- **Slow.** The import starts Hermes's gateway: about a minute per session (about 70 s seen), and per
  child with `--children`; mukade gives it 180 s. An import that failed or did not confirm may still
  have written: exit 5 names `state.db`. Look with `hermes sessions list` before retrying.
- **Verified.** v0.23.1 (schema 33) was read and written live on 2026-11-12
  ([record](../../verification/2026-11-12-hermes-writer-live.md)). On v0.23.5 every other harness's
  fixture was imported and read back with `hermes sessions export`, and a `state.db` seeded from the
  fixture was hopped out to the other harnesses, all passing, without a model
  ([live runner](../../verification/2026-11-28-live-runner.md)). `ask` was checked live on 0.23.5
  ([record](../../verification/ask-and-models-live.md)). v0.22.5 (schema 32) is known from its
  source only.

## Hermes Agent on the other pages

The rules shared by every harness stay on their topic pages. What they say about Hermes:

- **Listing.** `timestamp` is `last_activity_at`, else `ended_at`, else `started_at`; a `/branch`
  copy has `parent` and `kind: fork`
  ([The list output](../finding-sessions.md#the-list-output)).
- **Subagent sessions.** `--children` adds the `delegate_task` sessions
  (`model_config._delegate_from`, `source = subagent`); a child's `id` is its session id and its
  `parent` the spawning session ([Subagent sessions](../finding-sessions.md#subagent-sessions)).
- **Large sessions.** `overview` lists the store and picks the row; `dump --clip` and
  `dump --stream` work, but read the session whole first
  ([A session of any size](../finding-sessions.md#a-session-of-any-size)).
- **Compaction.** A Hermes summary row (`_compressed_summary = 1`) is the source's compaction, so
  `portable` works when the session compacted
  ([`portable`](../what-travels.md#portable-reuse-the-sources-compaction)); `native` toward Hermes is
  refused ([`native`](../what-travels.md#native-keep-everything-add-a-native-boundary)); `summary`
  from a Hermes session is refused with its reason, because `hermes chat --resume` appends the
  question to the session: use `portable` or `native`
  ([`summary`](../what-travels.md#summary-the-sources-own-model-writes-one)).
- **Branches and forks.** `--all-branches` is refused for a Hermes source (exit 2); written into
  Hermes, every branch is left out, and a fork is not linked to its origin's copy: the manifest names
  the origin ([rewound or branched](../what-travels.md#a-session-that-was-rewound-or-branched)).
- **Children written into Hermes** are imports of their own, about a minute each, with no link:
  the import has no field for a spawner
  ([Carry the subagent sessions](../what-travels.md#carry-the-subagent-sessions)).
- **Tool calls and reasoning.** Toward Hermes no call is translated; Hermes speaks whatever provider
  it is configured with, so reasoning is dropped unless `--reasoning as_text`
  ([Tool calls and reasoning](../what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when)).
- **Reserved id and file.** Hermes allocates the id, and its sessions live in a database: `--dest-id`
  and `--dest-path` are refused ([Host and automation options](../automation.md#host-and-automation-options)).
- **Ask and models.** `--provider` is `--provider`, `--effort` is `--reasoning`, `--session` is
  `--resume`; `--ephemeral` is refused (every run is kept) and `--no-tools` too (choose its toolsets
  with `-- -t <toolsets>`). `reported_model` is the model Hermes says answered; `usage` is the
  session's total less what `state.db` had counted before the run. `models` is refused
  ([`mukade ask`](../ask-and-models.md#mukade-ask), [`mukade models`](../ask-and-models.md#mukade-models)).
- **Chat.** Hermes only runs shell commands: it takes part with `mukade chat join`, `send` and `wait`
  ([Local chat](../chat.md)).
- **Handoff.** Hermes cannot be started with a first prompt yet
  ([`mukade handoff`](../work-and-handoff.md#mukade-handoff)).
- **Stores and executables.** `HERMES_HOME`, `--hermes-exe`, `MUKADE_HERMES_EXE`
  ([Stores and executables](../configuration.md#stores-and-executables)).
- **Exit 5.** An import whose outcome is not known ([Exit codes](../troubleshooting.md#exit-codes)).

## Not verified

From the [technical page's open points](../../harnesses/hermes-agent.md#open-points):

- **Reasoning payloads [U].** `reasoning_details` and `codex_reasoning_items` are read as opaque
  payloads; whether a destination accepts them is untested.
- **Resuming a written session with a model [U].** The import and the read-back are verified;
  `hermes --resume <id>` with a provider has not been run on a session mukade wrote.
- **Untitled imports.** One import was left without a title; why is not established.
- **A folder that exists.** That the import keeps an existing folder is verified by tests with a
  stand-in, not live.
- **v0.22.5 (schema 32) [U].** Read by source and by the schema, never on a store that version wrote.
- **Profiles [U].** Whether `HERMES_HOME` alone keeps every Hermes process inside a named profile's
  folder is untested.

## See also

- [Harnesses](README.md): every harness side by side.
- [Finding and reading sessions](../finding-sessions.md): `list`, `overview`, `dump`.
- [Moving a session](../moving-sessions.md): `hop`, `write` and the receipt.
- [Choose what travels](../what-travels.md): compaction, branches, subagents, tools and reasoning.
- [Asking a harness](../ask-and-models.md): `mukade ask hermes`.
- [Local chat](../chat.md): taking part by hand.
- [Stores, executables and files](../configuration.md): `HERMES_HOME`, `--hermes-exe`, resume.
- [Technical page](../../harnesses/hermes-agent.md): install, store, tools, hooks, how mukade reads and writes it.
