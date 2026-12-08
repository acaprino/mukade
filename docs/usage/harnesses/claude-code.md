# Claude Code

Anthropic's coding agent, whose sessions are JSONL transcripts in its configuration folder. Mukade
reads them, writes new ones, and moves them to and from every other harness. This page is for a
person who uses Claude Code with mukade; install, store layout and how mukade reads and writes it
are on the [technical page](../../harnesses/claude-code.md).

## At a glance

| | |
|---|---|
| CLI name | `claude_code` |
| Source, destination | both |
| Store | `CLAUDE_CONFIG_DIR`, or `--root`: required by `list`, `overview`, `dump`, `write` and `hop`, even for a standard install (an empty variable is no root). Default, which only `mukade harnesses` falls back to: `%USERPROFILE%\.claude` on Windows, `~/.claude` on macOS and Linux |
| Executable | `--claude-exe <path>` or `MUKADE_CLAUDE_EXE`, else `claude` on `PATH`, else `%USERPROFILE%\.local\bin\claude.exe` (Windows) or `~/.local/bin/claude`, else the bare name `claude` |
| Written by | mukade: a new `<id>.jsonl` in `<CLAUDE_CONFIG_DIR>\projects\<project folder>\`; no index file. Mukade sets up no install or authentication |
| Session id | a UUID; `--dest-id` reserves one, `--dest-path` the file |
| Tool calls | translated into `Bash`, `PowerShell` (where the installation runs that tool), `Read`, `Write`, `Edit`, `Grep`, `Glob`, `WebFetch`, `WebSearch`; any other travels as text, counted |
| Reasoning | kept natively from an `anthropic-messages` source: a signature (`thinking`) or an encrypted payload (`redacted_thinking`). Without `--dest-protocol`, Claude Code is `anthropic-messages` |
| Native compaction | ✅ `compact_boundary` followed by an `isCompactSummary` row (`--compaction native`) |
| Resume | the receipt's `claude -p --resume <id>`, with a prompt added; interactive `claude --resume <id>`. Run it from the session's folder with `CLAUDE_CONFIG_DIR` still set |
| Running sessions | the only harness whose `live` key says whether a process runs the session now |
| Subagents | `list --children` lists them as `<parent-id>.<agentId>`; `hop --children` into Claude Code writes them in the parent's `subagents/` folder, linked |
| Chat | `launch`: the hooks of a plugin for that session only (`claude --plugin-dir`), nothing to do first. `connect`: `~/.claude.json` (`$CLAUDE_CONFIG_DIR/.claude.json` when set), key `mcpServers`. `trust`: not needed (`not_needed`) |
| Ask, models | `ask`: yes, through `claude -p`. `models`: from mukade's catalog, because Claude Code has no command that lists its models |
| Handoff | a destination: `mukade handoff <harness> <id> claude_code` |

## Examples

```powershell
# Point mukade at the store (required, even for a standard install)
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
# The sessions, one JSON line each; --children adds the subagent sessions
mukade list claude_code --children
# One session's row (title, project, time), without reading its conversation
mukade overview claude_code YOUR_CLAUDE_SESSION_ID
# Export it as one harness-neutral document
mukade dump claude_code YOUR_CLAUDE_SESSION_ID --output C:\work\session.json
# Out of Claude Code: continue it in Pi (the destination's store variable is set too)
$env:PI_CODING_AGENT_DIR = Join-Path $HOME '.pi\agent'
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project'
# Into Claude Code: continue a Codex thread
$env:CODEX_HOME = Join-Path $HOME '.codex'
mukade hop codex YOUR_CODEX_THREAD_ID claude_code --cwd 'C:\work\my-project'
# Resume what was written, from the project folder, CLAUDE_CONFIG_DIR still set
Set-Location 'C:\work\my-project'
claude --resume NEW_SESSION_ID
# Start Claude Code already in a chat room, waiting up to 300 s for a message after each turn
mukade chat launch claude_code --room design --listen 300
# Ask it one question; list the model aliases --model takes
mukade ask claude_code "Which files define the CLI?"
mukade models claude_code
```

The receipt's own `resume` is the headless form: `claude -p --resume NEW_SESSION_ID 'where were we?'`.

## Project folders

Claude Code names a project's folder by its own rule, and mukade follows it: every character
outside `[a-zA-Z0-9]` becomes `-` (`C:\work\my-project` is `C--work-my-project`), and a name past 200
characters is cut and suffixed with a hash
([technical page](../../harnesses/claude-code.md#session-store)).

Resume a written session from its `cwd`: from another folder, Claude Code appends rows with the new
`cwd`.

## Claude Code on the other pages

The rules shared by every harness stay on their topic pages. What they say about Claude Code:

- **Running sessions.** `live` is Claude Code's: it keeps `sessions/<pid>.json` while a process runs a
  session, and mukade compares the process start time ([The list output](../finding-sessions.md#the-list-output)).
- **Sessions without a transcript.** A session `history.jsonl` still has prompts for, or a running
  session that has not written its transcript yet, is listed `unreadable`
  ([The list output](../finding-sessions.md#the-list-output)).
- **Subagent sessions.** Each `subagents/agent-<agentId>.jsonl`, titled by its meta.json
  `description` ([Subagent sessions](../finding-sessions.md#subagent-sessions)).
- **Archived.** Claude Code records no archived flag: `--archived false` leaves nothing out
  ([Archived sessions](../finding-sessions.md#archived-sessions)).
- **Large sessions.** `overview`, `dump --clip` and `dump --stream` read the one file without holding
  the session ([A session of any size](../finding-sessions.md#a-session-of-any-size)).
- **Handoff.** Claude Code is a destination of `mukade handoff`
  ([`mukade handoff`](../work-and-handoff.md#mukade-handoff)).
- **Ask and models.** `--provider` is refused (its environment chooses), `--effort` is passed as it is,
  `--ephemeral` is `--no-session-persistence`, `--no-tools` is `--tools "" --strict-mcp-config`; a
  continued session reports no `cost_usd` ([`mukade ask`](../ask-and-models.md#mukade-ask),
  [`mukade models`](../ask-and-models.md#mukade-models)).
- **Chat.** The launch kit, the hooks and the `connect` entry
  ([Local chat](../chat.md)).
- **Compaction.** `portable` needs a `/compact` in the source
  ([`portable`](../what-travels.md#portable-reuse-the-sources-compaction)); `native` writes Claude Code's
  own boundary ([`native`](../what-travels.md#native-keep-everything-add-a-native-boundary)); a summary
  by Claude Code's model names its cost in the manifest
  ([`summary`](../what-travels.md#summary-the-sources-own-model-writes-one)).
- **Interrupted turns.** The sign mukade reads is the user row `[Request interrupted by user]`
  ([A session with interrupted turns](../what-travels.md#a-session-with-interrupted-turns)).
- **Rewinds, branches and forks.** How the branch is chosen (`last-prompt.leafUuid`), how
  `--all-branches` writes every branch in one file, and the `forkedFrom` link of a fork
  ([rewound or branched](../what-travels.md#a-session-that-was-rewound-or-branched)).
- **Subagents.** A report is the `Agent` call's result or a `<task-notification>`; the desktop app does
  not resume a subagent ([Subagents](../what-travels.md#subagents-and-what-they-reported),
  [Carry the subagent sessions](../what-travels.md#carry-the-subagent-sessions)).
- **Shell calls.** A POSIX call becomes `Bash`, a PowerShell call `PowerShell` where the installation
  runs that tool, else text; `--dest-shell` does not change it
  ([Tool calls and reasoning](../what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when);
  how mukade tells: [the `PowerShell` tool](../../harnesses/claude-code.md#the-powershell-tool)).
- **A Codex thread resumed in Claude Code** prints a model warning that is expected
  ([Codex CLI](codex.md#threads-of-the-codex-desktop-app-0165)).
- **Reserved id and file.** `--dest-id` takes a UUID; `--dest-path` a file inside the store
  ([Host and automation options](../automation.md#host-and-automation-options)).
- **Store and executable.** Resolution order, `--root`, `--dest-root`
  ([Stores and executables](../configuration.md#stores-and-executables)); the listing cache
  `mukade-data/cache/claude-list-<hash>.json` ([Where its files go](../configuration.md#where-its-files-go)).
- **Speed.** The measured hops are of Claude Code sessions ([Speed](../troubleshooting.md#speed)).

## Not verified

From the [technical page's open points](../../harnesses/claude-code.md#open-points):

- Real automatic compaction by threshold, a second compaction, and a rewind or fork in a real
  source are still to be verified against Claude Code itself ([next.md](../../../next.md)).
- Whether Claude Code shows a subagent that `hop --children` wrote into `subagents/` **[U]**.
- Signed thinking is resumed, not proven valid: a tampered copy resumes too, and the case that would
  be refused has not been run **[U]**.
- macOS `live`: the process start time is not compared there, so a reused process ID reads as live
  **[U]**.
- Whether Claude Code lets its environment win over a settings `env` block when mukade looks for the
  `PowerShell` tool **[U]**.

## See also

- [Harnesses](README.md): every harness side by side.
- [Codex CLI](codex.md), [Pi](pi.md), [OpenCode](opencode.md): the usual other ends of a hop.
- [Moving a session](../moving-sessions.md): `hop`, `write` and the receipt.
- [Choose what travels](../what-travels.md): compaction, branches, subagents, tools and reasoning.
- [Stores, executables and files](../configuration.md): `CLAUDE_CONFIG_DIR`, `--claude-exe`, resume.
- [Technical page](../../harnesses/claude-code.md): install, store layout, how mukade reads and writes it.
