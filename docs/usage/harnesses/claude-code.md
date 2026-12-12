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
| Executable | `--claude-exe <path>` or `MUKADE_CLAUDE_EXE`, else `claude` on `PATH`, else `%USERPROFILE%\.local\bin\claude.exe` or `claude` (Windows) or `~/.local/bin/claude`, else the bare name `claude` |
| Written by | mukade: a new `<id>.jsonl` in `<CLAUDE_CONFIG_DIR>\projects\<project folder>\` ([Project folders](#project-folders)); no index file. Mukade sets up no install or authentication |
| Session id | a UUID; `--dest-id` reserves one the store does not hold (one it holds in any project folder: exit 2, `unsupported: Claude Code already has a session <id> (<its file>): --dest-id must name an id its store does not hold`), `--dest-path` the file, inside the store ([Host and automation options](../automation.md#host-and-automation-options)) |
| Tool calls | translated into `Bash`, `PowerShell`, `Read`, `Write`, `Edit`, `Grep`, `Glob`, `WebFetch`, `WebSearch`; any other travels as text, counted. A POSIX shell call becomes `Bash`, a PowerShell one `PowerShell` only where the installation runs that tool, else text; `--dest-shell` does not change it ([how mukade tells](../../harnesses/claude-code.md#the-powershell-tool)) |
| Reasoning | kept natively from an `anthropic-messages` source: a signature (`thinking`) or an encrypted payload (`redacted_thinking`). Without `--dest-protocol`, Claude Code is `anthropic-messages` |
| Native compaction | ✅ `compact_boundary` followed by an `isCompactSummary` row (`--compaction native`) |
| Resume | the receipt's `claude -p --resume <id>`, with a prompt added; interactive `claude --resume <id>`. Run it from the session's folder with `CLAUDE_CONFIG_DIR` still set |
| Running sessions | the only harness whose `live` key says whether a process runs the session now: Claude Code keeps `sessions/<pid>.json` while a process runs a session, and mukade compares the process start time ([The list output](../finding-sessions.md#the-list-output)) |
| Subagents | `list --children` lists them as `<parent-id>.<agentId>`; `hop --children` into Claude Code writes them in the parent's `subagents/` folder, linked |
| Chat | `launch`: a plugin for that session only (`claude --plugin-dir`), with the hooks and the MCP entry; nothing to do first. `connect`: `~/.claude.json` (`$CLAUDE_CONFIG_DIR/.claude.json` when set), key `mcpServers`. `trust`: not needed (`not_needed`). More: [Local chat](../chat.md) |
| Ask, models | `ask`: yes, through `claude -p`. `models`: from mukade's catalog, because Claude Code has no command that lists its models |
| Handoff | a destination: `mukade handoff <harness> <id> claude_code` ([`mukade handoff`](../work-and-handoff.md#mukade-handoff)) |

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
# Resume what was written, interactively, from the project folder, CLAUDE_CONFIG_DIR still set
Set-Location 'C:\work\my-project'
claude --resume NEW_SESSION_ID
# Start Claude Code already in a chat room, waiting up to 300 s for a message after each turn
mukade chat launch claude_code --room design --listen 300
# Ask it one question; list the model aliases --model takes
mukade ask claude_code "Which files define the CLI?"
mukade models claude_code
```

## Project folders

Claude Code names a project's folder by its own rule, and mukade follows it: every character
outside `[a-zA-Z0-9]` becomes `-` (`C:\work\my-project` is `C--work-my-project`), and a name past 200
characters is cut and suffixed with a hash
([technical page](../../harnesses/claude-code.md#session-store)).

Resume a written session from its `cwd`: from another folder, Claude Code appends rows with the new
`cwd`.

## Claude Code on the other pages

The rules shared by every harness stay on their topic pages. What they say about Claude Code:

- **Sessions without a transcript.** A session `history.jsonl` still has prompts for, or a running
  session that has not written its transcript yet, is listed `unreadable`
  ([The list output](../finding-sessions.md#the-list-output)).
- **Subagent sessions.** Each `subagents/agent-<agentId>.jsonl` is listed, titled by its meta.json
  `description`. An `agent-<agentId>.meta.json` with no transcript beside it is listed too, as an
  `unreadable` row (`its transcript is not on disk: only agent-<agentId>.meta.json is`), and
  `hop --children` names it in `losses` instead of carrying it
  ([Subagent sessions](../finding-sessions.md#subagent-sessions)).
- **Archived.** Claude Code records no archived flag: `--archived false` leaves nothing out
  ([Archived sessions](../finding-sessions.md#archived-sessions)).
- **Large sessions.** `overview` reads only the two ends of the file; `dump --clip` (for a file over
  16 MiB) and `dump --stream` never hold the session whole
  ([A session of any size](../finding-sessions.md#a-session-of-any-size)).
- **Ask and models.** `--provider` is refused (its environment chooses), `--effort` is passed as it is,
  `--ephemeral` is `--no-session-persistence`, `--no-tools` is `--tools "" --strict-mcp-config` with
  mukade's own `--settings`. Those settings, and the run's environment, set `CLAUDE_CODE_EXTRA_BODY` to
  `{}` and `CLAUDE_CODE_DISABLE_ADVISOR_TOOL` to `1`: a `tools` in the extra body and the advisor are
  tools `--tools ""` leaves. They outrank the user's and a project's settings, but not managed
  settings. So mukade reads the managed settings it can see before the run: the files of
  `/etc/claude-code` (macOS `/Library/Application Support/ClaudeCode`, Windows
  `C:\Program Files\ClaudeCode`) and their `managed-settings.d/*.json`, the registry's
  `HKLM` and `HKCU\SOFTWARE\Policies\ClaudeCode` on Windows and under WSL, and the last
  server-managed settings Claude Code kept (`remote-settings.json` in its folder). The run is
  refused (`unsupported`) when one of them sets `CLAUDE_CODE_EXTRA_BODY` to more than `{}`, sets
  `CLAUDE_CODE_DISABLE_ADVISOR_TOOL` to anything but on, or starts a policy helper, and when one
  cannot be read. A macOS configuration profile for Claude Code is refused whenever there is one:
  mukade does not read it. Server-managed settings that an organization sends for the first time,
  when the run starts, are out of mukade's sight.
  After `--` only the prompt's, the model's and the budget's options; `--tools`, `--mcp-config`,
  `--agents`, `--settings`, `--input-format` or `--json-schema` (it adds a StructuredOutput tool)
  refused. A continued session reports no `cost_usd` ([`mukade ask`](../ask-and-models.md#mukade-ask),
  [`mukade models`](../ask-and-models.md#mukade-models)).
- **Compaction.** `portable` needs a `/compact` in the source
  ([`portable`](../what-travels.md#portable-reuse-the-sources-compaction)); `native` writes the record
  above ([`native`](../what-travels.md#native-keep-everything-add-a-native-boundary)); a summary by
  Claude Code's model names its cost in the manifest
  ([`summary`](../what-travels.md#summary-the-sources-own-model-writes-one)).
- **Interrupted turns.** The sign mukade reads is the user row `[Request interrupted by user]`
  ([A session with interrupted turns](../what-travels.md#a-session-with-interrupted-turns)).
- **Rewinds, branches and forks.** How the branch is chosen (`last-prompt.leafUuid`), how
  `--all-branches` writes every branch in one file, and the `forkedFrom` link of a fork
  ([rewound or branched](../what-travels.md#a-session-that-was-rewound-or-branched)).
- **Subagents.** A report is the `Agent` call's result or a `<task-notification>`; the desktop app does
  not resume a subagent ([Subagents](../what-travels.md#subagents-and-what-they-reported),
  [Carry the subagent sessions](../what-travels.md#carry-the-subagent-sessions)).
- **Shell calls and reasoning** in every direction
  ([Tool calls and reasoning](../what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when)).
- **A Codex thread resumed in Claude Code** prints a model warning that is expected
  ([Codex CLI](codex.md#threads-of-the-codex-desktop-app-0165)).
- **Store and executable.** Resolution order, `--root`, `--dest-root`
  ([Stores and executables](../configuration.md#stores-and-executables)); the listing cache
  `mukade-data/cache/claude-list-3-<hash>.json` ([Where its files go](../configuration.md#where-its-files-go)).
- **Speed.** The measured hops are of Claude Code sessions ([Speed](../troubleshooting.md#speed)).

## Not verified

Seen on Windows on 2026-11-12 ([record](../../verification/windows-2026-11-12.md)): an
auto-compacted session, one compacted twice, one with an image and a rewound one, each hopped into
Claude Code and opened there; and a parent whose subagents `hop --children` wrote, which Claude Code
opens, showing each spawn followed by `→ <child id>` (`/resume` lists no child).

Still open, from the [technical page's open points](../../harnesses/claude-code.md#open-points),
which say what would settle each, and [next.md](../../../next.md):

- Subagents: reading a fork child's context from its parent; children linked across agent
  transcripts; `forked-skill` files and `workflows/` **[U]**.
- Signed thinking is resumed, not proven valid: a tampered copy resumes too, and the case that would
  be refused has not been run **[U]**.
- macOS `live`: the process start time is not compared there, so a reused process ID reads as live
  **[U]**.
- Listing on a cold disk with an empty cache: the 11 s cold figure was not reproduced **[U]**.
- Whether Claude Code lets its environment win over a settings `env` block when mukade looks for the
  `PowerShell` tool **[U]**.

## See also

- [Harnesses](README.md): every harness side by side.
- [Codex CLI](codex.md), [Pi](pi.md), [OpenCode](opencode.md): the usual other ends of a hop.
- [Moving a session](../moving-sessions.md): `hop`, `write` and the receipt.
- [Choose what travels](../what-travels.md): compaction, branches, subagents, tools and reasoning.
- [Stores, executables and files](../configuration.md): `CLAUDE_CONFIG_DIR`, `--claude-exe`, resume.
- [Technical page](../../harnesses/claude-code.md): install, store layout, how mukade reads and writes it.
