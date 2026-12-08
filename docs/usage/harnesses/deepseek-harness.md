# DeepSeek Harness

DeepSeek Harness is DeepSeek's open-source agent, run as `dsh` (npm `@deepseek-ai/dsh`), with
headless, browser, ACP and SDK profiles and no terminal UI; it keeps each session as a zstd log
under its home. This page is for a person who uses dsh with mukade; install, store layout and how
mukade reads and writes it are on the [technical page](../../harnesses/deepseek-harness.md).

## At a glance

| | |
|---|---|
| CLI name | `deepseek_harness` (the program is `dsh`) |
| Source, destination | both |
| Store | `DSH_HOME` (the folder holding `sessions/`), or `--root`: required by `list`, `overview`, `dump`, `write` and `hop`, even for a standard install (an empty variable is no root). Default, which only `mukade harnesses` falls back to: `%USERPROFILE%\.dsh` on Windows, `~/.dsh` on macOS and Linux |
| Read | every `<DSH_HOME>/sessions/**/session.v4.jsonl[.zstd]`; mukade decodes the zstd frames itself, so no `dsh` is needed. Format 4 only |
| Executable | `--dsh-exe <path>` or `MUKADE_DSH_EXE` (a `.cmd` launcher works), else `dsh` on `PATH`, else `%APPDATA%\npm\dsh.cmd` (Windows), else the bare name `dsh` |
| Written by | mukade: a new v4 log in the folder dsh derives from the id and the folder, `sessions\--<project key>--\<id>\session.v4.jsonl.zstd`. A store whose logs are plain `.jsonl` is written plain. The file appears whole or not at all |
| Session id | `session-<uuid>`; `--dest-id` takes that or a UUID (anything else: exit 1); `--dest-path` is refused (exit 2) |
| Folder | the session's folder must be an absolute path on this machine: `--cwd`, else the source's recorded one (a Windows path on Linux is refused, exit 4) |
| Tool calls | translated into `read`, `write`, `edit`, `glob`, `grep`, `web_fetch` and the shell dsh runs (`pwsh` on Windows, `bash` elsewhere). A shell call is translated only in that dialect and needs a description; everything else, `web_search` included, travels as text |
| Reasoning, images | dsh's log keeps no signature or encrypted payload, so reasoning is dropped by default, `--dest-protocol` or not; `--reasoning as_text` writes it as labelled text. Images are not written (dsh keeps a reference into its attachment store) |
| Native compaction | ❌ `--compaction native` toward dsh is refused (exit 2) |
| Resume | the receipt's `dsh --profile headless --session-id <id>`, with a task added, run from the session's own folder with `DSH_HOME` still set. dsh has no terminal UI: the desktop app says so instead of opening it |
| Archived | never: dsh records no archived flag |
| Subagents | `list --children` adds the logs whose header has `origin: "subagent"`; `hop --children` into dsh writes each child as a log of its own, unlinked |
| Forks | a fork (made in dsh's browser UI) is listed as `kind: fork`; in 0.2.2-rc.1 its header names no parent. Written into dsh, no link |
| Chat | no `launch` adapter and no `connect` file; `trust` is refused (exit 2). dsh takes part [by hand](../chat.md) |
| Ask, models | `ask`: yes, through `dsh --profile headless … --json -`, the prompt on stdin. `models`: refused (exit 2): its profile names its models |
| Handoff | not a destination: refused (exit 2) |

## Examples

```powershell
# Point mukade at the store (required, even for a standard install)
$env:DSH_HOME = "$HOME\.dsh"
# The sessions, newest first; --children adds the subagent logs
mukade list deepseek_harness
mukade list deepseek_harness --children
# One session's row, and the session as one harness-neutral document
mukade overview deepseek_harness YOUR_DSH_SESSION_ID
mukade dump deepseek_harness YOUR_DSH_SESSION_ID --output C:\work\session.json
# Out of dsh: continue it in Claude Code
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
mukade hop deepseek_harness YOUR_DSH_SESSION_ID claude_code --cwd 'C:\work\my-project'
# Into dsh: --cwd must be an absolute folder on this machine
mukade hop claude_code YOUR_CLAUDE_SESSION_ID deepseek_harness --cwd 'C:\work\my-project'
# Continue what was written: from the session's own folder, with a task
cd 'C:\work\my-project'; dsh --profile headless --session-id NEW_SESSION_ID "continue"
# Ask it once: a model goes with its provider
mukade ask deepseek_harness --provider YOUR_PROVIDER --model YOUR_MODEL "Which files define the CLI?"
# Take part in a chat room by hand: dsh runs the operations as shell commands
mukade chat join --room-id ROOM_ID --harness deepseek_harness --role peer
```

The `list`, `overview`, `dump` and `hop` lines were run against a store holding the repository's
fixture (`fixtures/deepseek_harness`), on Linux; the resume, `ask` and the chat need dsh itself and
were not run for this page.

## Notes

- **Source.** `list deepseek_harness` walks `<DSH_HOME>/sessions/**/session.v4.jsonl[.zstd]`,
  decoding the zstd frames itself (no `dsh` needed). Only format 4 is read; another version is
  refused, naming it. A torn tail (a crash cut the last frame) is dropped and noted.
- **The folder name is not read.** `id`, `cwd` and the lineage come from the log's header: the
  folder's name is lossy. `--from-file` reads one log by path.
- **Ids.** `overview` takes the whole id a listing shows; `dump` and `hop` take the whole id, or the
  start of exactly one id.
- **Destination.** Mukade writes a v4 log in the folder `dsh` derives from the id and the cwd. The id
  is `session-<uuid>` (`--dest-id` takes that or a UUID); `--cwd` must be an absolute folder. Refused:
  `--dest-agent` and `--metadata-file` (exit 1), `--dest-path` and `--compaction native` (exit 2).
- **Resume.** `dsh` has no terminal UI, so the receipt's command is headless and needs a task:
  `dsh --profile headless --session-id <id> "<task>"`, run from the session's cwd. dsh adopts a stored
  session only in the same folder, and appends the task and its answer to the log. The desktop app
  says so instead of opening it.
- **Verified.** On 0.2.2-rc.1 a session was read, written and resumed live on 2026-11-12: `dsh` found
  the written log by id and folder, read it without a format or checksum error, and answered
  ([record](../../verification/2026-11-12-dsh-writer-live.md)). On 0.2.2-rc.5 every other harness's
  fixture was hopped in and resumed by `dsh --profile headless --session-id` against a local mock, and
  dsh's fixture was hopped out to the other harnesses, all passing
  ([live runner](../../verification/2026-11-28-live-runner.md)). `ask` was checked live on
  0.2.2-rc.5 ([record](../../verification/ask-and-models-live.md)).

## DeepSeek Harness on the other pages

The rules shared by every harness stay on their topic pages. What they say about dsh:

- **Listing.** `timestamp` is the log file's last write; a fork has `parent` and `kind: fork` when
  its header names its parent ([The list output](../finding-sessions.md#the-list-output)).
- **Subagent sessions.** `--children` adds the logs whose header has `origin: "subagent"`; a child's
  `id` is the log's id and its `parent` the header's `parentSession`
  ([Subagent sessions](../finding-sessions.md#subagent-sessions)).
- **Large sessions.** `overview` lists the store and picks the row; `dump --clip` and
  `dump --stream` work, but read the session whole first
  ([A session of any size](../finding-sessions.md#a-session-of-any-size)).
- **Compaction.** A dsh `compaction/summary` is the source's compaction, so `portable` works when the
  session compacted ([`portable`](../what-travels.md#portable-reuse-the-sources-compaction)); `native`
  toward dsh is refused ([`native`](../what-travels.md#native-keep-everything-add-a-native-boundary));
  `summary` from a dsh session is refused with its reason, because `dsh --session-id` appends the
  question to the log: use `portable` or `native`
  ([`summary`](../what-travels.md#summary-the-sources-own-model-writes-one)).
- **Branches and forks.** `--all-branches` is refused for a dsh source (exit 2); written into dsh,
  every branch is left out, and a fork is not linked to its origin's copy: the manifest names the
  origin ([rewound or branched](../what-travels.md#a-session-that-was-rewound-or-branched)).
- **Children written into dsh** are logs of their own, with no link
  ([Carry the subagent sessions](../what-travels.md#carry-the-subagent-sessions)).
- **Shell calls.** Toward dsh a shell call is translated only when it is in the dialect dsh runs: the
  one `--dest-shell` names, else `pwsh` on Windows and `bash` elsewhere
  ([Tool calls and reasoning](../what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when)).
- **Reasoning.** dsh speaks whatever provider it is configured with, so its protocol is unknown, and
  its log has no place for a signature or an encrypted payload
  ([Tool calls and reasoning](../what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when)).
- **Reserved id and file.** `--dest-id` is `session-<uuid>` or a UUID; `--dest-path` is refused: dsh
  finds a session by its id and its project folder
  ([Host and automation options](../automation.md#host-and-automation-options)).
- **Ask and models.** `--model` and `--provider` go together, in a patch of the run's own
  (`agent-default-model`), applied after the profile; one without the other is refused. `--session`
  is `--session-id`, and dsh refuses a session recorded in another folder: run it with the session's
  `--cwd`. `--effort`, `--ephemeral` (every run is kept) and `--no-tools` (choose a permission preset
  with `-- --permission-mode <preset>`) are refused; so is `models`. The model patch lives in the
  run's folder under `mukade-data/tmp/ask-*/`, removed when the run ends
  ([`mukade ask`](../ask-and-models.md#mukade-ask), [`mukade models`](../ask-and-models.md#mukade-models),
  [Where its files go](../configuration.md#where-its-files-go)).
- **Chat.** dsh only runs shell commands: it takes part with `mukade chat join`, `send` and `wait`
  ([Local chat](../chat.md)).
- **Handoff.** dsh cannot be started with a first prompt yet
  ([`mukade handoff`](../work-and-handoff.md#mukade-handoff)).
- **Stores and executables.** `DSH_HOME`, `--dsh-exe`, `MUKADE_DSH_EXE`
  ([Stores and executables](../configuration.md#stores-and-executables)).

## Not verified

From the [technical page's open points](../../harnesses/deepseek-harness.md#open-points):

- **A resume that makes a tool call [U].** The live resume answered a plain prompt; a resume where
  the model calls a tool on the converted history was not run.
- **A store without compression [U].** The plain `.jsonl` writer is covered by tests, not live.
- **A hop out of a real dsh session [U].** Covered by tests over a real log; the live runner hopped
  the fixture out, not a session of a real store into each destination.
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
