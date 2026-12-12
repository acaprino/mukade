# DeepSeek Harness

DeepSeek Harness is DeepSeek's open-source agent, run as `dsh` (npm `@deepseek-ai/dsh`), with
headless, browser, ACP and SDK profiles and no terminal UI; it keeps each session as a zstd log
under its home. This page is for a person who uses dsh with mukade: how to point mukade at the
store, read its sessions, and move them out of dsh and into it. Install, store layout and how
mukade reads and writes it are on the [technical page](../../harnesses/deepseek-harness.md).

## At a glance

| | |
|---|---|
| CLI name | `deepseek_harness` (the program is `dsh`) |
| Source, destination | both |
| Store | `DSH_HOME` (the folder holding `sessions/`), or `--root`: required by `list`, `overview`, `dump`, `write` and `hop`, even for a standard install (an empty variable is no root). dsh's own home, which only `mukade harnesses` falls back to: `%USERPROFILE%\.dsh` on Windows, `~/.dsh` on macOS and Linux |
| Read | each `<DSH_HOME>\sessions\<project folder>\<session folder>\session.v4.jsonl.zstd` (or plain `session.v4.jsonl`). Mukade decodes the zstd frames itself, so no `dsh` is needed. Format 4 only |
| Executable | `--dsh-exe <path>` or `MUKADE_DSH_EXE` (a `.cmd` launcher works), else `dsh` on `PATH`, else `%APPDATA%\npm\dsh.cmd` (Windows), else the bare name `dsh` |
| Written by | mukade: a new v4 log in the folder dsh derives from the id and the session's folder, `sessions\--<project key>--\<id>\session.v4.jsonl.zstd`. A store whose logs are plain `.jsonl` is written plain. The file appears whole or not at all |
| Session id | `session-<uuid>`; a session or a subagent session mukade writes always gets that shape, a bare UUID given to `--dest-id` included |
| Folder | must be an absolute path on this machine: `--cwd` (a relative one is resolved against the current folder), else the folder the source recorded |
| Tool calls | translated into `read`, `write`, `edit`, `glob`, `grep`, `web_fetch` and the one shell dsh runs (`pwsh` on Windows, `bash` elsewhere). Everything else, `web_search` included, travels as text |
| Reasoning, images | reasoning is dropped, its text too, unless `--reasoning as_text` writes it as labelled text; a signature or encrypted payload never travels. Another harness's image is not written: dsh keeps a reference into its attachment store |
| Native compaction | ❌ none written |
| Resume | the receipt's `dsh --profile headless --session-id <id>`, with a task added, run from the session's own folder with `DSH_HOME` still set. dsh has no terminal UI: the desktop app says so instead of opening it |
| Archived | never: mukade reads no archived flag from dsh's logs |
| Subagents | `list --children` adds the logs whose header has `origin: "subagent"`; `hop --children` into dsh writes each child as a log of its own, unlinked |
| Forks | a fork (made in dsh's browser UI) is listed as `kind: fork` when its header names its parent; in 0.2.2-rc.1 it names none, so the fork is listed as a session of its own. Written into dsh, a fork is not linked to its origin's copy |
| Chat | [by hand](../chat.md#by-hand-the-operations-as-commands) only: no `launch` adapter and no `connect` file. Refused, exit 2: `chat launch deepseek_harness` (`unsupported: deepseek_harness has no chat adapter yet, and mukade writes no MCP configuration for it: it takes part by hand, with mukade chat join, send and wait (mukade chat --help)`), `chat trust deepseek_harness` (`unsupported: deepseek_harness has no chat adapter yet`) and `chat connect deepseek_harness` |
| Ask, models | `ask`: yes, through `dsh --profile headless … --json -`, the prompt on stdin. `models`: refused (exit 2): its providers and default model are in its profile (`dsh --profile headless --dump-config`); name one with `--model` and `--provider` |
| Handoff | not a destination: refused (exit 2) |

## Examples

```powershell
# Point mukade at the store (required, even for a standard install)
$env:DSH_HOME = "$HOME\.dsh"                           # macOS/Linux: export DSH_HOME=~/.dsh
# The sessions, newest first; --children adds the subagent logs
mukade list deepseek_harness
mukade list deepseek_harness --children
# One session's row, and the session as one harness-neutral document
mukade overview deepseek_harness YOUR_DSH_SESSION_ID
mukade dump deepseek_harness YOUR_DSH_SESSION_ID --output C:\work\session.json
# Out of dsh: continue it in Claude Code
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
mukade hop deepseek_harness YOUR_DSH_SESSION_ID claude_code --cwd 'C:\work\my-project'
# Into dsh: the session's folder must be an absolute path on this machine
mukade hop claude_code YOUR_CLAUDE_SESSION_ID deepseek_harness --cwd 'C:\work\my-project'
# Continue what was written: from the session's own folder, with a task
cd 'C:\work\my-project'; dsh --profile headless --session-id NEW_SESSION_ID "continue"
# Ask it once: a model goes with its provider
mukade ask deepseek_harness --provider YOUR_PROVIDER --model YOUR_MODEL "Which files define the CLI?"
# Take part in a chat room by hand: dsh runs the operations as shell commands
mukade chat join --room-id ROOM_ID --harness deepseek_harness --role peer
```

The `list`, `overview`, `dump` and both `hop` lines were run on Linux against a store holding the
repository's fixture (`fixtures/deepseek_harness`). The resume and `ask` need dsh itself and were
not run for this page; the chat `join` was run against a scratch chat service.

## Notes

- **Other formats.** A folder that holds only another format's log (format 3, for example) is listed
  with the reason in `unreadable`, and reading it is refused, naming the format. A torn tail (a
  crash cut the last frame) is dropped and noted.
- **The folder name is not read.** `id`, `cwd` and the lineage come from the log's header: the
  folder's name is lossy. `--from-file` reads one log by path.
- **Ids.** `overview`, `work` and `handoff` take the whole id a listing shows; `dump` and `hop` take
  the whole id, or the start of exactly one id.
- **The folder of a written session.** Without `--cwd`, a recorded folder that is not an absolute
  path here (a Windows path on Linux) stops the write (exit 4, `… is not an absolute path on this
  machine: dsh refuses a session header with a relative cwd (give --cwd)`). A session with no folder
  at all is written under `sessions\_no-cwd\`.
- **`--dest-id`** takes `session-<uuid>`, or a bare UUID, which is written as `session-<uuid>`: the
  receipt's `dest_id`, the log's header and its folder all say `session-<uuid>`, and
  `dump deepseek_harness <uuid>` still finds it. Anything else is refused (exit 1,
  `invalid destination session ID`). An id the store already holds, in any project folder and in
  either shape, is refused before anything is written (exit 2,
  `unsupported: DeepSeek Harness already has a session <id> (<its folder>): --dest-id must name an id its store does not hold`).
- **Refused toward dsh**, before anything is written: `--dest-agent` and `--metadata-file` (exit 1);
  `--dest-path` (exit 2: dsh finds a session by its id and its project folder) and
  `--compaction native` (exit 2).
- **Shell calls.** A shell call is translated only when it is in the dialect of the one shell dsh
  runs here, and only when it has a description (dsh's shell tool requires one). `--dest-shell` can
  only narrow that: `none`, or the other dialect, keeps every shell call as text
  ([Tool calls and reasoning](../what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when)).
- **Resume.** dsh adopts a stored session only in the folder it was recorded in, and appends the
  task and its answer to the log.
- **Verified.** On 0.2.2-rc.1 a session was read, written and resumed live on 2026-11-12: dsh found
  the written log by id and folder, read it without a format or checksum error, and answered
  ([record](../../verification/2026-11-12-dsh-writer-live.md)). On 0.2.2-rc.5 the fixtures of Claude
  Code, Codex, OpenCode, Pi and Hermes were hopped in and resumed by
  `dsh --profile headless --session-id` against a local mock, and dsh's fixture was hopped out to
  those five, all passing
  ([live runner](../../verification/2026-11-28-live-runner.md)). `ask` was checked live on
  0.2.2-rc.5, against a mock provider ([record](../../verification/ask-and-models-live.md)).

## DeepSeek Harness on the other pages

The rules shared by every harness stay on their topic pages. What they say about dsh:

- **Listing.** `timestamp` is the log file's last write; what an `unreadable` dsh row means
  ([The list output](../finding-sessions.md#the-list-output)).
- **Subagent sessions.** A child's `id` is the log's id and its `parent` the header's
  `parentSession` ([Subagent sessions](../finding-sessions.md#subagent-sessions)).
- **Large sessions.** `overview` lists the store and picks the row; `dump --clip` and
  `dump --stream` work, but read the session whole first
  ([A session of any size](../finding-sessions.md#a-session-of-any-size)).
- **Compaction.** A dsh `compaction/summary` is the source's compaction, so `portable` works when the
  session compacted ([`portable`](../what-travels.md#portable-reuse-the-sources-compaction)).
  `summary` from a dsh session is refused with its reason, because `dsh --session-id` appends the
  question to the log: use `portable` or `native`
  ([`summary`](../what-travels.md#summary-the-sources-own-model-writes-one)).
- **Branches.** `--all-branches` is refused for a dsh source (exit 2); written into dsh, every branch
  is left out, and a fork's origin is named in the manifest
  ([rewound or branched](../what-travels.md#a-session-that-was-rewound-or-branched)).
- **Interrupted turns.** The sign is an assistant message with `interrupted: true`, or a `turn/end`
  event whose reason is `aborted` or `interrupted`
  ([A session with interrupted turns](../what-travels.md#a-session-with-interrupted-turns)).
- **Children written into dsh** are logs of their own, with no link
  ([Carry the subagent sessions](../what-travels.md#carry-the-subagent-sessions)).
- **Reasoning.** dsh's format has no place for a signature or an encrypted payload, so naming a
  protocol with `--dest-protocol` keeps nothing; a dropped block's loss line says
  `reasoning dropped: the destination's format has no place for its payload (<n>)`
  ([Tool calls and reasoning](../what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when)).
- **Reserved id and file.** `--dest-id` and `--dest-path` for every destination
  ([Host and automation options](../automation.md#host-and-automation-options)).
- **Ask.** `--model` and `--provider` go together, in a patch of the run's own
  (`agent-default-model`), applied after the profile; one without the other is refused (exit 2).
  `--session` is `--session-id`, and dsh refuses a session recorded in another folder: run it with
  the session's `--cwd`. `--effort` and `--ephemeral` (every run is kept) are refused (exit 2). `--no-tools`
  reads the headless profile (`dsh --dump-config`) and adds a last patch that disables every plugin in
  it but those known to offer no tool; it takes only `--patch` after `--`. Then it reads the profile
  again with that patch, and refuses the run (exit 2) if dsh would still mount another plugin, or if
  a row it mounts carries a `!!js` expression (in its config, its `disabled`, anywhere) that the
  profile as dsh ships it (`dsh --profile headless --dump-default-config`) does not hold at the same
  place: dsh runs these expressions when it starts, and one can mount a tool that no dump shows. A row
  it cannot disable is refused (exit 2): one with no id, one whose id is not a plain string (a number,
  `null`, a `!!js` expression, a string in double quotes or in a block), and one with a `group` key,
  which dsh mounts even when it is disabled. A patch path, `DSH_HOME`, the home folder or the run's
  folder that holds a control character is refused too: dsh prints them in the dump as they are. The
  run's folder is checked as given and by its real path, links resolved: dsh reads a relative patch
  from there. The
  model patch lives
  in the run's folder under `mukade-data/tmp/ask-*/`, removed when the run ends
  ([`mukade ask`](../ask-and-models.md#mukade-ask),
  [Where its files go](../configuration.md#where-its-files-go)).
- **Chat by hand.** `mukade chat join`, `send` and `wait`
  ([By hand](../chat.md#by-hand-the-operations-as-commands)).
- **Handoff.** The destinations that can be started with a first prompt
  ([`mukade handoff`](../work-and-handoff.md#mukade-handoff)).
- **Stores and executables.** `DSH_HOME`, `--dsh-exe`, `MUKADE_DSH_EXE`
  ([Stores and executables](../configuration.md#stores-and-executables)).

## Not verified

From the [technical page's open points](../../harnesses/deepseek-harness.md#open-points):

- **A resume that makes a tool call [U].** The live resume answered a plain prompt; a resume where
  the model calls a tool on the converted history was not run.
- **A store without compression [U].** The plain `.jsonl` writer is covered by tests, not live.
- **A hop out of a real dsh session [U].** Covered by tests over a real log; the live runner hopped
  the repository's fixture out, not a session of a real store into each destination.
- **Format drift inside version 4.** New event types and optional fields land without a version
  change. Mukade refuses only an unknown event type not marked `ignorable`, and keeps unknown fields
  in the raw record; a new such type refuses sessions until mukade knows it.
- **`DSH_AGENTS_HOME` [U].** What it holds, and whether a scratch `DSH_HOME` alone isolates a run.
- **Platform paths [U].** The macOS and Linux launcher paths and `~/.dsh` were not observed.
- **Headless compaction [U].** Whether dsh can compact a session without its browser UI is not
  established.

## See also

- [Harnesses](README.md): every harness side by side.
- [Finding and reading sessions](../finding-sessions.md): `list`, `overview`, `dump`.
- [Moving a session](../moving-sessions.md): `hop`, `write` and the receipt.
- [Choose what travels](../what-travels.md): compaction, branches, subagents, tools and reasoning.
- [Asking a harness](../ask-and-models.md): `mukade ask deepseek_harness`.
- [Local chat](../chat.md): taking part by hand.
- [Stores, executables and files](../configuration.md): `DSH_HOME`, `--dsh-exe`, resume.
- [Technical page](../../harnesses/deepseek-harness.md): install, run modes, store, tools, how mukade reads and writes it.
