# Hermes Agent

Hermes Agent is Nous Research's Python agent, run as `hermes`, which keeps every session of a
profile in one SQLite database, `state.db`. This page is for a person who uses Hermes with mukade:
how to point mukade at the store, read its sessions, and move them out of Hermes and into it.
Install, store layout and how mukade reads and writes it are on the
[technical page](../../harnesses/hermes-agent.md).

## At a glance

| | |
|---|---|
| CLI name | `hermes` |
| Source, destination | both; a destination only through Hermes's own import |
| Store | `HERMES_HOME` (the folder holding `state.db`), or `--root`: required by `list`, `overview`, `dump`, `write` and `hop`, even for a standard install (an empty variable is no root). Hermes's own home, which only `mukade harnesses` falls back to: `%LOCALAPPDATA%\hermes` on Windows, `~/.hermes` on macOS and Linux |
| Read | `<HERMES_HOME>\state.db`, opened read-only, without starting Hermes; schema 32 and later (33 verified) |
| Executable | `--hermes-exe <path>` or `MUKADE_HERMES_EXE`, else `hermes` on `PATH`, else `%LOCALAPPDATA%\hermes\bin\hermes.exe` or `%LOCALAPPDATA%\hermes\hermes-agent\.hermes\bin\hermes.exe` (Windows), `~/.local/bin/hermes` (macOS, Linux), else the bare name `hermes` |
| Written by | `hermes sessions import --from claude`, which mukade runs with `HERMES_HOME` set to the destination. Mukade never opens `state.db` for writing |
| Session id | Hermes's own, `YYYYMMDD_HHMMSS_<hex>`, allocated by the import |
| Tool calls | none translated: every call, its arguments and its result travel as text inside the turns (counted in `tools_text_form`) |
| Reasoning, model, images | no model is recorded; reasoning is dropped unless `--reasoning as_text` writes it as labelled text; an image becomes `[image]` |
| Native compaction | ❌ none written: the import has no compaction record |
| Resume | the receipt's `hermes chat -Q --resume <id> -q`, with a prompt added; interactively `hermes --resume <id>` (the desktop app's resume). Keep `HERMES_HOME` set |
| Archived | `true` when Hermes marked the session archived or auto-archived |
| Subagents | `list --children` adds the `delegate_task` sessions; `hop --children` into Hermes imports each child as a session of its own, unlinked |
| Forks | a `/branch` copy is listed as a fork (`kind: fork`); written into Hermes, a fork is not linked to its origin's copy |
| Chat | [by hand](../chat.md#by-hand-the-operations-as-commands) only: no `launch` adapter and no `connect` file. Refused, exit 2: `chat launch hermes` (`unsupported: hermes has no chat adapter yet, and mukade writes no MCP configuration for it: it takes part by hand, with mukade chat join, send and wait (mukade chat --help)`), `chat trust hermes` (`unsupported: hermes has no chat adapter yet`) and `chat connect hermes` |
| Ask, models | `ask`: yes, through `hermes chat -Q --oneshot --query-file - --format stream-json`, the prompt on stdin. `models`: refused (exit 2): Hermes chooses its model in an interactive picker (`hermes model`); name one with `--model` and `--provider` |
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
# Into Hermes: the import starts Hermes's gateway, and the id in the receipt is Hermes's
mukade hop claude_code YOUR_CLAUDE_SESSION_ID hermes --cwd 'C:\work\my-project'
# Continue what was written, HERMES_HOME still set: one question, or interactively
hermes chat -Q --resume NEW_SESSION_ID -q "where were we?"
hermes --resume NEW_SESSION_ID
# Ask it once, with a provider and a model; arguments after -- go to Hermes (here: only its web toolset)
mukade ask hermes --provider custom --model my-model "hi" -- --toolsets web
# Take part in a chat room by hand: Hermes runs the operations as shell commands
mukade chat join --room-id ROOM_ID --harness hermes --role peer
```

The `list`, `overview`, `dump` and both `hop` lines were run on Linux against a `state.db` built
from the repository's fixture (`fixtures/hermes`), the hop into Hermes with a stand-in for the
`hermes` program. The resume and `ask` need Hermes itself and were not run for this page; the chat
`join` was run against a scratch chat service.

## Notes

- **What `list` shows.** The sessions Hermes's own `sessions list` lists. The sessions of the
  sources `oneshot`, `tool` and `kanban` (finite runs, integrations, workers) are left out, and so
  are the subagent sessions and the superseded half of a rotated compaction chain (a legacy
  compaction that changed the id: its tip is listed, and reading it joins the segments).
  `list --children` and the desktop app add them all, and any session is readable by id. A
  `HERMES_HOME` with no `state.db` lists nothing (exit 0), as a store that does not exist yet.
- **A store older than schema 32** is refused, naming it.
- **Ids.** `overview`, `work` and `handoff` take the whole id a listing shows. `dump` and `hop` take
  the whole id, or the start of exactly one id.
- **A Hermes export as the source.** `--from-file` reads one session from a
  `hermes sessions export --format jsonl` file, without the store.
- **A named profile** is another store: `<root>\profiles\<name>\` has its own `state.db`. Pass its
  folder as `--root` or `HERMES_HOME`.
- **How a session is written into Hermes.** Mukade writes it as a Claude Code file in its own
  temporary folder, runs the import on that file, then deletes the file, whatever came of the
  import. The import keeps user and assistant text only: consecutive turns of one role are merged,
  and a user turn that opens with a context tag (`<system-reminder>`, `<environment_context>`, …) is
  dropped as injected context.
- **Refused toward Hermes**, each before anything runs: `--dest-id` (Hermes allocates the id),
  `--dest-agent` and `--metadata-file` (exit 1, a command-line mistake: the same as for any
  destination that does not take them); `--dest-path` and `--compaction native` (exit 2,
  unsupported).
- **The folder and the title.** Hermes keeps the working directory only when it exists on this
  machine: otherwise the written session names none and the receipt's `cwd` is `null`. Hermes titles
  an import `Imported from Claude Code: <first line>` when it titles it in time; it may leave one
  untitled.
- **Resume.** `--resume-prompt` runs the receipt's command with `HERMES_HOME` set to the store
  written to.
- **Slow.** The import starts Hermes's gateway: about a minute per session on v0.23.1 (74 s in the
  live record), and as long again for each child with `--children`. On v0.23.5 the first import took
  10.7 s, while the gateway started, and the next ones under 1.5 s. Mukade gives an import 180 s.
- **Exit 5.** An import that failed or did not confirm may still have written: the error is
  `write outcome unknown` (exit 5) and names `state.db`. Look with `hermes sessions list` before
  retrying. A `hermes` that cannot be started at all (missing, not executable) wrote nothing:
  `write failed: the Hermes executable <exe> could not be started: <reason>` (exit 4), `<exe>` the
  path given or found, or `hermes` when none was found.
- **Verified.** v0.23.1 (schema 33) was read and written live on 2026-11-12
  ([record](../../verification/2026-11-12-hermes-writer-live.md)). On v0.23.5 the fixtures of Claude
  Code, Codex, OpenCode, Pi and DeepSeek Harness were imported and read back with
  `hermes sessions export`, and a `state.db` seeded from the fixture was hopped out to those five,
  all passing, without a model
  ([live runner](../../verification/2026-11-28-live-runner.md)). `ask` was checked live on 0.23.5,
  against a mock provider ([record](../../verification/ask-and-models-live.md)). v0.22.5 (schema 32)
  is known from its source only.

## Hermes Agent on the other pages

The rules shared by every harness stay on their topic pages. What they say about Hermes:

- **Listing.** `timestamp` is `last_activity_at`, else `ended_at`, else `started_at`
  ([The list output](../finding-sessions.md#the-list-output)); the archived flag
  ([Archived sessions](../finding-sessions.md#archived-sessions)).
- **Subagent sessions.** A child is marked `model_config._delegate_from` and `source = subagent`;
  its `id` is its session id and its `parent` the spawning session
  ([Subagent sessions](../finding-sessions.md#subagent-sessions)).
- **Large sessions.** `overview` lists the store and picks the row; `dump --clip` and
  `dump --stream` work, but read the session whole first
  ([A session of any size](../finding-sessions.md#a-session-of-any-size)).
- **Compaction.** A Hermes summary row (`_compressed_summary = 1`) is the source's compaction, so
  `portable` works when the session compacted
  ([`portable`](../what-travels.md#portable-reuse-the-sources-compaction)). `summary` from a Hermes
  session is refused with its reason, because `hermes chat --resume` appends the question to the
  session: use `portable` or `native`
  ([`summary`](../what-travels.md#summary-the-sources-own-model-writes-one)).
- **Branches.** `--all-branches` is refused for a Hermes source (exit 2); written into Hermes, every
  branch is left out, and a fork's origin is named in the manifest
  ([rewound or branched](../what-travels.md#a-session-that-was-rewound-or-branched)).
- **Interrupted turns.** Mukade reads no sign of an interrupted turn from Hermes: `--interrupted drop`
  leaves its turns as they are
  ([A session with interrupted turns](../what-travels.md#a-session-with-interrupted-turns)).
- **Children written into Hermes** have no link because the import has no field for a spawner
  ([Carry the subagent sessions](../what-travels.md#carry-the-subagent-sessions)).
- **Reasoning.** Hermes's import has no place for a signature or an encrypted payload, so naming a
  protocol with `--dest-protocol` keeps nothing; a dropped block's loss line says
  `reasoning dropped: the destination's format has no place for its payload (<n>)`
  ([Tool calls and reasoning](../what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when)).
- **Reserved id and file.** `--dest-id` and `--dest-path` for every destination
  ([Host and automation options](../automation.md#host-and-automation-options)).
- **Ask.** `--model` is `-m`, `--provider` is `--provider`, `--effort` is `--reasoning`, `--session`
  is `--resume`; `--ephemeral` is refused (every run is kept, exit 2); `--no-tools` is `--toolsets=`
  (no toolset, MCP servers' included, after the caller's arguments; after `--` only the model's,
  the provider's and the budget's options, so `-t`, `--toolsets` or a cluster such as `-Qtweb` is
  refused, and so are `--image`, `--run-budget` and `-v`, which the gateway of a `--oneshot` turn
  refuses), and Hermes refuses
  to continue with it a session started with tools (exit 4). `--no-tools` reads Hermes first and is
  refused (exit 2) when a plugin that is not Hermes's own is installed (mukade's chat plugin too),
  when the home's plugins folder holds a plugin folder (`plugins list` does not show a model
  provider without a manifest), when a custom provider or an auxiliary task has an `extra_body`,
  when the configuration hands the turn to Codex's app-server (`model.openai_runtime:
  codex_app_server`, or an `api_mode` or `transport` of `codex_app_server`: Codex then offers the
  model its own tools, a shell among them; `hermes codex-runtime auto` sets it back), when
  `HERMES_TUI_GATEWAY_URL` is set, when the home's `gateway.lock` is a link to another home's (an
  overlay home, whose turns run in that home's gateway with its plugins), or when a gateway
  already serves the home: stop it with `hermes gateway stop`. The run then starts its own gateway, and mukade stops it once the run has
  finished
  ([No tools](../ask-and-models.md#no-tools-a-run-that-can-only-answer)). `reported_model` is the model Hermes says
  answered; `usage` is the run alone: the session's total less what `state.db` had counted before
  the run ([`mukade ask`](../ask-and-models.md#mukade-ask)).
- **Chat by hand.** `mukade chat join`, `send` and `wait`
  ([By hand](../chat.md#by-hand-the-operations-as-commands)).
- **Handoff.** The destinations that can be started with a first prompt
  ([`mukade handoff`](../work-and-handoff.md#mukade-handoff)).
- **Stores and executables.** `HERMES_HOME`, `--hermes-exe`, `MUKADE_HERMES_EXE`
  ([Stores and executables](../configuration.md#stores-and-executables)).
- **Files.** The import reads the session from `mukade-data/tmp/mukade-hermes-*.jsonl`, written
  private and removed when the import ends, even when it fails; a data folder that cannot be written
  stops a hop to Hermes before anything is written (`write failed: mukade could not create its
  temporary directory …`, exit 4) ([Where its files go](../configuration.md#where-its-files-go)).
- **Exit 5.** What an uncertain outcome asks of you ([Exit codes](../troubleshooting.md#exit-codes)).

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
