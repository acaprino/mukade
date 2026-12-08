# Antigravity IDE

Antigravity IDE is Google's editor with an agent; it keeps its conversations in the same SQLite
format as [Antigravity CLI](antigravity.md), in a folder of its own, `~/.gemini/antigravity`. Mukade
reads them and hops them into the other harnesses: Antigravity IDE is a **source only**. This page
says how to point mukade at its store, list and read it, and hop out of it; the store's facts are on
the [technical page](../../harnesses/antigravity-ide.md).

## At a glance

| | |
|---|---|
| CLI name | `antigravity_ide` (the program is `antigravity-ide`) |
| Source, destination | a source only. A `hop` or a `write` into it is refused before anything is written (exit 2): `unsupported: antigravity_ide is a source only: mukade does not write its sessions`. Writing waits for a live check that the IDE opens a database mukade wrote |
| Store | `MUKADE_AGY_IDE_HOME`, mukade's own variable (the IDE has none): the folder holding `conversations/`, normally `%USERPROFILE%\.gemini\antigravity` (Windows) or `~/.gemini/antigravity` (macOS, Linux). Or `--root`, with `antigravity_ide` named. Required by `list`, `overview` and `dump`, and by a `hop` out of it (an empty variable is no root); only `mukade harnesses` falls back to the default. `~/.gemini/antigravity-ide` holds only a migration marker: it is not the store |
| Read | `conversations\<id>.db`, one database per conversation, opened read-only with its WAL: schema 1, seven tables, `step_format` 0, read by the same reader as Antigravity CLI's. Prompts, answers, reasoning, tool calls and results, errors, model, folder, forks and subagents. Titles come from `conversation_summaries.db`, else the first prompt |
| Executable | `--antigravity-ide-exe <path>` or `MUKADE_AGY_IDE_EXE`, else `antigravity-ide` on `PATH`, else `%LOCALAPPDATA%\Programs\Antigravity IDE\bin\antigravity-ide.cmd` (Windows), else the bare name. Mukade only resolves it: `mukade harnesses` shows it and asks its version; no session command starts it |
| Hop out | into Claude Code, Codex CLI, OpenCode, Pi, Hermes Agent, DeepSeek Harness and Antigravity CLI. Tool calls travel as text (agy's argument names are not mapped); reasoning is dropped unless `--reasoning as_text` |
| Archived | never: the IDE records no archived flag |
| Subagents, forks | `list --children` adds the subagent conversations; a fork is listed as `kind: fork`, its origin named |
| Resume | none: open the conversation in Antigravity IDE (the desktop app says so) |
| Summary by its own model | refused (exit 2): the IDE has no headless run |
| Chat | refused: no `launch` adapter, no `connect` file, `trust` refused (exit 2) |
| Ask, models | refused (exit 2): no headless run, no command that lists its models |
| Handoff | not a destination (exit 2). As a source it works: `work` and `handoff` read the conversation's folder |

## Examples

```powershell
# Point mukade at the IDE's store (the IDE has no variable of its own; this one is mukade's)
$env:MUKADE_AGY_IDE_HOME = Join-Path $HOME '.gemini\antigravity'
# The conversations, newest first; --children adds the subagent conversations
mukade list antigravity_ide
mukade list antigravity_ide --children
# A copy of the store: name the harness, the folder alone reads as Antigravity CLI's
mukade list antigravity_ide --root 'D:\backup\antigravity'
# One conversation's row, and the conversation as one harness-neutral document
mukade overview antigravity_ide YOUR_IDE_CONVERSATION_ID
mukade dump antigravity_ide YOUR_IDE_CONVERSATION_ID --output C:\work\conversation.json
# Hop out: continue it in Claude Code, or in Antigravity CLI (set both stores)
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
mukade hop antigravity_ide YOUR_IDE_CONVERSATION_ID claude_code --cwd 'C:\work\my-project'
$env:MUKADE_AGY_HOME = Join-Path $HOME '.gemini\antigravity-cli'
mukade hop antigravity_ide YOUR_IDE_CONVERSATION_ID antigravity --cwd 'C:\work\my-project'
# Keep its reasoning as labelled text instead of dropping it
mukade hop antigravity_ide YOUR_IDE_CONVERSATION_ID claude_code --cwd 'C:\work\my-project' --reasoning as_text
```

Each command was run on Linux against the repository's Antigravity fixture (`fixtures/antigravity`)
copied into a scratch `MUKADE_AGY_IDE_HOME`, as the tests do (`tests/antigravity_reader.rs`), with
scratch paths and destination stores in place of the ones shown.

## Notes

- **The same format as Antigravity CLI.** What the [Antigravity CLI page](antigravity.md) says about
  reading a conversation holds here: a legacy `.pb` without its `.db` is listed `unreadable` and
  refused by `dump` and `hop`; Gemini's reasoning signatures are dropped on reading; token usage and
  error texts are in `raw`, under `decoded`.
- **Name the harness.** `mukade detect`, `mukade scan` and a `--root` without a harness name take an
  Antigravity IDE store for an Antigravity CLI store: the layout is the same, and only the harness
  you name tells them apart. Write `antigravity_ide` before the id, as in the examples.
- **Ids.** `overview` takes the whole id a listing shows; `dump` and `hop` take the whole id, or the
  start of exactly one id.
- **Compaction.** The IDE's conversations hold no compaction record mukade reads, so
  `--compaction portable` is refused (exit 2), and `--compaction summary` too (the IDE has no
  headless summary run). Hop the whole conversation, or use `--compaction native` toward a
  destination that takes it.
- **`--all-branches`** is refused (exit 2): an IDE conversation is read as the branch it resumes.
- **Open, do not resume.** No terminal command opens an IDE conversation: the desktop app answers
  `Antigravity IDE has no terminal resume command: open the conversation in Antigravity IDE`.
- **Verified** on Windows 11 (2026-11-30): the store at `~/.gemini/antigravity/conversations/*.db`
  (`user_version` 1, the same seven tables, `step_format` 0) and the launcher
  `%LOCALAPPDATA%\Programs\Antigravity IDE\bin\antigravity-ide.cmd` (`--version`: `1.107.0`)
  ([design](../../superpowers/specs/2026-11-30-antigravity-ide-design.md)).

## Antigravity IDE on the other pages

- **Finding and reading.** `list`, `overview`, `dump`, `--clip` and `--stream` work as for any
  harness; the conversation is read whole first
  ([Finding and reading sessions](../finding-sessions.md)).
- **A hop out**, the receipt and the manifest: [Moving a session](../moving-sessions.md).
- **Subagents.** `dump --children` puts the subagent conversations in the document, and
  `hop --children` writes them too ([Carry the subagent sessions](../what-travels.md#carry-the-subagent-sessions)).
- **Tool calls and reasoning** of the source: [Tool calls and reasoning](../what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when).
- **The folder's work.** `mukade work antigravity_ide <id>` and `mukade handoff antigravity_ide <id>
  claude_code` work on a conversation whose folder is on this machine
  ([Work on disk and handoff](../work-and-handoff.md)).
- **Stores and executables.** `MUKADE_AGY_IDE_HOME`, `--antigravity-ide-exe`, `MUKADE_AGY_IDE_EXE`
  ([Stores and executables](../configuration.md#stores-and-executables)).

## Not verified

- **Writing into the IDE.** Whether Antigravity IDE lists and continues a database mukade wrote has
  not been checked; until it is, the IDE is a source only.
- **macOS and Linux.** The catalog has no launcher location there, and neither the store nor a
  launcher was seen on them.

## See also

- [Harnesses](README.md): every harness side by side.
- [Antigravity CLI](antigravity.md): the same format; a source and a destination.
- [Finding and reading sessions](../finding-sessions.md): `list`, `overview`, `dump`.
- [Moving a session](../moving-sessions.md): `hop` and the receipt.
- [Choose what travels](../what-travels.md): compaction, subagents, tools and reasoning.
- [Stores, executables and files](../configuration.md): `MUKADE_AGY_IDE_HOME`, `--antigravity-ide-exe`.
- [Technical page](../../harnesses/antigravity-ide.md): the store, as verified.
