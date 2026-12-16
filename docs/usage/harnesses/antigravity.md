# Antigravity CLI

Antigravity CLI is Google's closed-source coding agent for the terminal, run as `agy`; it keeps
each conversation in a SQLite database of its own under `~/.gemini/antigravity-cli`. This page is
for a person who uses agy with mukade: how to point mukade at the store, read its conversations,
move them out of agy and into it, and bring agy into a chat room. Its store, writer and hooks are on
the [technical page](../../harnesses/antigravity.md). Antigravity IDE keeps its conversations in the
same format in another folder: [Antigravity IDE](antigravity-ide.md).

## At a glance

| | |
|---|---|
| CLI name | `antigravity` (the program is `agy`) |
| Source, destination | both |
| Store | `MUKADE_AGY_HOME`, mukade's own variable (agy has none): the folder holding `conversations/`, normally agy's own `%USERPROFILE%\.gemini\antigravity-cli` (Windows) or `~/.gemini/antigravity-cli` (macOS, Linux). Or `--root`. Required by `list`, `overview`, `dump`, `write` and `hop`, even for a standard install (an empty variable is no root); only `mukade harnesses` falls back to the default |
| Agy's own store | always `~/.gemini/antigravity-cli`: no variable moves it, and on Windows `USERPROFILE` and `HOME` do not either |
| Read | `conversations\<id>.db`, one database per conversation, opened read-only with its WAL: schema 1, seven tables, `step_format` 0. Prompts, answers, reasoning, tool calls and results, errors, model, folder, forks and subagents; token usage and error texts are in `raw`, under `decoded`. Titles come from `conversation_summaries.db`, else the first prompt |
| Executable | `--agy-exe <path>` or `MUKADE_AGY_EXE`, else `agy` on `PATH`, else `%LOCALAPPDATA%\agy\bin\agy.exe` or `%LOCALAPPDATA%\Microsoft\WinGet\Links\agy.exe` (Windows), `~/.local/bin/agy` (macOS, Linux), else the bare name `agy`. On Windows agy installs with `winget install Google.AntigravityCLI` |
| Written by | mukade: a new conversation database per hop, `conversations\<id>.db` ([ADR-0006](../../adr/ADR-0006-antigravity-cli-source-first.md)) |
| Session id | a UUID; `--dest-id` reserves one the store does not hold (one it holds, as `<id>.db` or `<id>.pb`: exit 2, `unsupported: Antigravity already has a conversation <id> (<that file>): --dest-id must name an id its store does not hold`; not a UUID: exit 1); `--dest-path` is refused (exit 2): agy names a conversation file by its id |
| Tool calls | text form only, in both directions: no call is translated into agy, and agy's argument names are not mapped, so its calls travel as text into every destination |
| Reasoning, model, images | none of its own written; a reasoning block travels only as labelled text with `--reasoning as_text`. Gemini's reasoning signatures are dropped when mukade reads agy: no destination speaks Gemini |
| Native compaction | ❌ `--compaction native` toward agy is refused (exit 2) |
| Resume | the receipt's `agy --conversation <id> --output-format json -p`, with a prompt added, from the project folder; interactive `agy --conversation <id>`. agy starts a new conversation for an id it does not find in its own store: a `--resume-prompt` whose reply names another conversation is an error |
| Archived | never: agy records no archived flag |
| Subagents | `list --children` adds the subagent conversations (each names its parent in its trajectory metadata); `hop --children` into agy writes each child as a conversation of its own, unlinked |
| Forks | a `/fork` names its origin and the step it was taken at in `parent_references`: listed as `kind: fork`. Written into agy, no link |
| Chat | `launch`: hooks in the project's `.agents/hooks.json`, which **stay** after the member exits. `connect`: `~/.gemini/config/mcp_config.json`, key `mcpServers` (shared with the Antigravity App), needed for the member to send. `trust`: not needed (`not_needed`) |
| Ask, models | `ask`: yes, through `agy [--conversation <id>] --output-format json -p <prompt>`, the prompt as an argument. `models`: refused (exit 2), no command lists them |
| Handoff | a destination: `agy -i <prompt>` |

## Examples

```powershell
# Point mukade at agy's store (agy has no variable of its own; this one is mukade's)
$env:MUKADE_AGY_HOME = Join-Path $HOME '.gemini\antigravity-cli'   # macOS/Linux: export MUKADE_AGY_HOME=~/.gemini/antigravity-cli
# The conversations, newest first; --children adds the subagent conversations
mukade list antigravity
mukade list antigravity --children
# One conversation's row, and the conversation as one harness-neutral document
mukade overview antigravity YOUR_AGY_CONVERSATION_ID
mukade dump antigravity YOUR_AGY_CONVERSATION_ID --output C:\work\conversation.json
# Out of agy: continue it in Claude Code (its tool calls travel as text)
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
mukade hop antigravity YOUR_AGY_CONVERSATION_ID claude_code --cwd 'C:\work\my-project'
# Into agy: a new conversation database in agy's own store
mukade hop claude_code YOUR_CLAUDE_SESSION_ID antigravity --cwd 'C:\work\my-project'
# Continue what was written, from the project folder: headless with a prompt, or interactively
Set-Location 'C:\work\my-project'
agy --conversation NEW_CONVERSATION_ID --output-format json -p "where were we?"
agy --conversation NEW_CONVERSATION_ID
# Chat: start the service, give agy the room's tools once, then start it already in the room
mukade chat start
mukade chat connect antigravity
mukade chat launch antigravity --room design --listen 300
# Ask it once (the prompt may not start with -)
mukade ask antigravity "Which files define the CLI?"
# Start agy on the folder of a session whose conversation cannot be read
mukade handoff codex YOUR_CODEX_THREAD_ID antigravity
```

The `list`, `overview`, `dump` and both `hop` lines were run against a copy of the repository's
fixture (`fixtures/antigravity`), on Linux; the resume, the chat, `ask` and the handoff's start need
agy itself and were not run for this page.

## Notes

- **The store variable is mukade's.** `MUKADE_AGY_HOME` moves where mukade reads and writes, not
  where agy looks: a rehearsal into a scratch `MUKADE_AGY_HOME` shows what a hop writes, but agy
  cannot continue a conversation written there. So a `--resume-prompt` into such a store is refused
  before anything is written (exit 2), and the window offers no resume for a conversation there (its
  receipt and Resume say why), as for any store other than agy's own, a scanned one too.
- **Legacy conversations.** A `<id>.pb` without a `<id>.db` is a legacy conversation, encrypted with a
  key that is agy's own. It is listed with `unreadable` (`a legacy Antigravity conversation (.pb):
  it is encrypted with a key that is agy's own, and mukade cannot read it`), and `overview` shows
  that row; `dump` (with `--clip` and `--stream` too) and `hop` refuse it with that reason, exit 2:
  `unsupported: <conversations>/<id>.pb: a legacy Antigravity conversation (.pb): …`.
- **Ids.** `overview`, `work` and `handoff` take the whole id a listing shows; `dump` and `hop` take
  the whole id, or the start of exactly one id. `--from-file` reads one conversation database by
  path.
- **Refused toward agy**, before anything is written: `--dest-agent` and `--metadata-file` (exit 1),
  besides `--dest-path` and `--compaction native` (exit 2).
- **What a written conversation lacks.** Tool calls are text inside the turns; agy's writer records
  no model, no reasoning of its own and no image. What agy needs to continue a database, and what it
  adds itself: [verification](../../verification/2026-11-29-agy-writer-question.md).
- **Resume.** The receipt's command is headless and needs a prompt. The `--resume-prompt` run reads
  agy's JSON reply and fails if its `conversation_id` is not the one written.
- **agy keeps a summary cache of its own.** `agy conversations clean <id>` removes the database but
  leaves `brain/<id>/`, and a later run can restore the summary row.
- **Verified.** On Windows 11: the writer live on agy 1.5.20, the written conversation resumed by agy
  and named by `agy conversations list`
  ([record](../../verification/2026-11-29-agy-writer-live.md)); the store and the hooks on 1.5.19
  ([record](../../verification/2026-11-29-agy-hooks.md)); a live room on 1.5.20, sending after
  `chat connect` ([record](../../verification/2026-11-29-agy-chat-live.md)); the reader also on
  pond's agy 1.2.0 capture, which the repository's fixture comes from.

### In a chat room

- **Launch adds hooks to the project.** `mukade chat launch antigravity` adds a `mukade` entry to the
  project's `.agents/hooks.json`, beside the project's own hooks: `SessionStart`, `PreInvocation`
  (agy has no prompt hook: mukade delivers before every model call) and `Stop`. It holds the mukade
  executable's path and no credential, **stays after the instance exits**, and does nothing outside
  a room (agy 1.5.20 also ignores it when the executable is gone, in print mode). Delete the `mukade`
  key to undo it; keep it out of commits.
- **The tools come from `connect`.** Without `mukade chat connect antigravity`, run while the chat
  service is running, the member receives the room's messages and cannot send. Run it again when
  the service's address changes.
- **Approval.** In print mode agy denies a tool that needs approval and goes on: allow mukade's with
  `-- --settings <file>` holding `{"permissions":{"allow":["mcp(mukade/*)"]}}`.
- **No workspace folder is added.** agy runs its commands in the first of its workspace folders by
  name, so an added folder could take the project's place
  ([record](../../verification/2026-11-29-agy-hooks.md#workspace-order)).
- **Observing** an agy member needs `MUKADE_AGY_HOME` set where the chat service starts.

## Antigravity CLI on the other pages

The rules shared by every harness stay on their topic pages. What they say about agy:

- **Detection.** A store is recognized by its conversation databases and `conversation_summaries.db`.
  An Antigravity IDE store has the same layout and is detected as `antigravity` too
  ([`mukade detect`](../finding-sessions.md#mukade-detect)).
- **Listing.** `timestamp` is the newer of the database's and its non-empty WAL's modification time
  (agy appends to the WAL while a conversation runs); a fork has `parent` and `kind: fork`
  ([The list output](../finding-sessions.md#the-list-output)).
- **Subagent sessions.** A child's `id` is its conversation id and its `parent` the conversation that
  started it ([Subagent sessions](../finding-sessions.md#subagent-sessions)).
- **Large sessions.** `overview` lists the store and picks the row; `dump --clip` and
  `dump --stream` work, but read the conversation whole first
  ([A session of any size](../finding-sessions.md#a-session-of-any-size)).
- **Compaction.** An agy conversation holds no compaction record mukade reads, so `portable` from it
  is refused; `summary` from it is refused too, because `agy -p` always records a conversation: hop
  it whole, or use `native` toward a destination that takes it
  ([Make a long session smaller](../what-travels.md#make-a-long-session-smaller)).
- **Branches and forks.** `--all-branches` is refused for an agy source (exit 2); written into agy,
  every branch is left out, and a fork is not linked to its origin's copy: the manifest names the
  origin ([rewound or branched](../what-travels.md#a-session-that-was-rewound-or-branched)).
- **Interrupted turns.** mukade reads no sign of an interrupted turn in agy: `--interrupted drop`
  leaves its turns as they are
  ([A session with interrupted turns](../what-travels.md#a-session-with-interrupted-turns)).
- **Children written into agy** are conversations of their own, with no link
  ([Carry the subagent sessions](../what-travels.md#carry-the-subagent-sessions)).
- **Reasoning.** agy speaks whatever provider it is configured with, and naming one with
  `--dest-protocol` keeps nothing: its writer has no place for reasoning, and a dropped block's loss
  line says `reasoning dropped: the destination's format has no place for its payload (<n>)`
  ([Tool calls and reasoning](../what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when)).
- **Reserved id and file.** `--dest-id` and `--dest-path` for every destination
  ([Host and automation options](../automation.md#host-and-automation-options)).
- **Ask and models.** The prompt is an argument, so it may not start with `-`, and a `.cmd` launcher
  takes only one plain line. `--model`, `--provider` and `--effort` are refused (exit 2): mukade
  knows no agy switch for them **[U]**; pass agy's own after `--`. `--ephemeral` is refused (every
  run records a conversation), and so is `--no-tools`: in headless mode agy still offers its tools. `--session` is `--conversation`; an answer in
  another conversation than the one asked for is an error. `--root` or `MUKADE_AGY_HOME` naming
  another store than agy's own is refused (exit 2) rather than ignored
  ([`mukade ask`](../ask-and-models.md#mukade-ask), [`mukade models`](../ask-and-models.md#mukade-models)).
- **Chat.** [Launch](../chat.md#launch-start-an-instance-in-the-room) and
  [connect](../chat.md#connect-the-chat-tools-in-every-session); `chat trust antigravity` answers
  `not_needed`.
- **Handoff.** agy took the prompt in a real terminal too (1.5.20), where it records the folder and
  adds it to agy's trusted folders ([`mukade handoff`](../work-and-handoff.md#mukade-handoff)).
- **Stores and executables.** `MUKADE_AGY_HOME`, `--agy-exe`, `MUKADE_AGY_EXE`
  ([Stores and executables](../configuration.md#stores-and-executables)); `chat launch antigravity`
  leaves its entry in the project ([Where its files go](../configuration.md#where-its-files-go)).

## Not verified

- **The interactive window [U].** `agy --conversation <id>` in it, its approval of mukade's tools,
  its folder-trust question, and whether it ignores a hook whose program is gone.
- **`ask` [U].** Not run live.
- **The handoff from a project folder.** `agy -i <prompt>` was seen from the home folder, not from a
  project folder.
- **macOS and Linux [U].** Google's install script, the launcher's path (`~/.local/bin/agy` is the
  catalog's guess) and every run: everything above was seen on Windows 11.

## See also

- [Harnesses](README.md): every harness side by side.
- [Antigravity IDE](antigravity-ide.md): the same format, in the IDE's own folder; a source only.
- [Finding and reading sessions](../finding-sessions.md): `list`, `overview`, `dump`.
- [Moving a session](../moving-sessions.md): `hop`, `write` and the receipt.
- [Choose what travels](../what-travels.md): compaction, branches, subagents, tools and reasoning.
- [Asking a harness](../ask-and-models.md): `mukade ask antigravity`.
- [Local chat](../chat.md): launch, connect, trust.
- [Work on disk and handoff](../work-and-handoff.md): `mukade handoff … antigravity`.
- [Stores, executables and files](../configuration.md): `MUKADE_AGY_HOME`, `--agy-exe`, resume.
- [Technical page](../../harnesses/antigravity.md): store, writer and hooks.
