# Codex CLI

OpenAI's coding agent for the terminal. The Codex Desktop app writes the same rollout files, so
mukade reads its threads too, and the IDE extension shares Codex's configuration. This page is for a
person who uses Codex with mukade; install, store layout and how mukade reads and writes it are on
the [technical page](../../harnesses/codex.md).

## At a glance

| | |
|---|---|
| CLI name | `codex` |
| Source, destination | both; threads of the Codex Desktop app are read too |
| Store | `CODEX_HOME`, or `--root`: required by `list`, `overview`, `dump`, `write` and `hop`, even for a standard install (an empty variable is no root). Default, which only `mukade harnesses` falls back to: `%USERPROFILE%\.codex` on Windows, `~/.codex` on macOS and Linux |
| Executable | `--codex-exe <path>` or `MUKADE_CODEX_EXE`, else `codex` on `PATH`, else `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin\codex.exe` (Windows) or `~/.local/bin/codex`, else the bare name `codex` |
| Written by | mukade: a new rollout file in `<CODEX_HOME>\sessions\YYYY\MM\DD\`, which needs the destination's version ([Notes](#notes)) |
| Session id | a UUID; `--dest-id` reserves one the store does not hold (one a rollout's name or a row of `state_<n>.sqlite` holds: exit 2, `unsupported: Codex already has a session <id> (<where>): --dest-id must name an id its store does not hold`), `--dest-path` the file, inside `CODEX_HOME` ([Host and automation options](../automation.md#host-and-automation-options)) |
| Tool calls | only shell calls are translated, into `exec_command`, and only those of the dialect Codex runs: the one `--dest-shell` names, else PowerShell on Windows and POSIX elsewhere; every other call travels as text, counted |
| Reasoning | an encrypted payload only (`openai-responses`). Without `--dest-protocol`, Codex is `openai-responses` |
| Native compaction | ✅ `compacted` with `replacement_history` (`--compaction native`) |
| Resume | the receipt's `codex exec resume <id>`, with a prompt added; interactive `codex resume <id>`. Run it from the session's folder with `CODEX_HOME` still set |
| Subagents | `list --children` adds the subagent and guardian threads: a subagent thread has the thread that spawned it as `parent` (`thread_spawn_edges`), a guardian review has none ([Subagent sessions](../finding-sessions.md#subagent-sessions)); `hop --children` into Codex writes each as a rollout of its own, unlinked |
| Chat | `launch`: the MCP entry and three hooks as `-c` overrides, for that run only. `trust`: needed once, `mukade chat trust codex`. `connect`: `~/.codex/config.toml` (`$CODEX_HOME`), table `[mcp_servers.mukade]` |
| Ask, models | `ask`: yes, through `codex exec`. `models`: `codex debug models` (`--offline`: `--bundled`) |
| Handoff | a destination: `mukade handoff <harness> <id> codex` ([Work on disk and handoff](../work-and-handoff.md)) |

## Examples

```powershell
# Point mukade at the store (required, even for a standard install)
$env:CODEX_HOME = Join-Path $HOME '.codex'
# The threads, archived ones included; --archived false leaves them out
mukade list codex
# One thread's row, without reading its conversation
mukade overview codex YOUR_CODEX_THREAD_ID
# Export it as one harness-neutral document
mukade dump codex YOUR_CODEX_THREAD_ID --output C:\work\thread.json
# Out of Codex: continue it in Claude Code
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
mukade hop codex YOUR_CODEX_THREAD_ID claude_code --cwd 'C:\work\my-project'
# Into Codex; --dest-version when mukade cannot ask codex --version
mukade hop claude_code YOUR_CLAUDE_SESSION_ID codex --cwd 'C:\work\my-project' --dest-version 0.164.0
# Resume what was written, from the project folder, CODEX_HOME still set
Set-Location 'C:\work\my-project'
codex exec resume NEW_SESSION_ID 'where were we?'
# Chat: trust mukade's hooks once, then start Codex already in the room
mukade chat trust codex
mukade chat launch codex --room design --listen 300
# Ask it with a model and an effort; list its models from the catalog it ships with
mukade ask codex --model gpt-6.2-sol --effort high --json "Review the last commit"
mukade models codex --offline
```

## Notes

- `list codex` marks the threads archived with `codex archive` (rollouts in
  `$env:CODEX_HOME\archived_sessions`) `"archived": true`
  ([Archived sessions](../finding-sessions.md#archived-sessions)); `dump` and `hop` read them like any
  other.
- Codex requires a destination CLI version in its session metadata. Mukade asks the chosen
  executable's `--version`; if that cannot be done or parsed, supply it: `--dest-version 0.164.0`
  (your version). Without either, the write fails and nothing is written (exit 4,
  ``write failed: Codex needs the destination's cli_version (`--dest-version`): it refuses a rollout whose session_meta has none``).
- Mukade reads `model_provider` from `$env:CODEX_HOME\config.toml` when available; `--model-provider`
  states it explicitly. Only the top-level `model_provider` key counts, not a profile's or a provider
  table's. With neither, mukade writes Codex's own default, `openai`. A Codex home named with
  `--dest-root` gives the model and provider from its own `config.toml`
  ([`--dest-root`](../configuration.md#--dest-root-a-hop-into-a-named-installation)).

### Chats hosted by ChatGPT

The desktop app also lists chats whose conversation lives on ChatGPT.

- Those whose project has a local folder are listed `unreadable`: `dump` and `hop` refuse them
  (exit 2).
- [`work`](../work-and-handoff.md#mukade-work) and [`handoff`](../work-and-handoff.md#mukade-handoff)
  are how you get at what they left.
- Their text is not read ([technical page](../../harnesses/codex.md#chats-hosted-by-chatgpt)).
- A hosted chat missing from `list codex`: [Troubleshooting](../troubleshooting.md#work-and-handoff).

```powershell
# The git work the chat left in its folder, read-only
mukade work codex 6b00c623-2d08-83eb-a3cc-df6dadef8474
# A note on that work, and the command that starts Claude Code on it (--run starts it)
mukade handoff codex 6b00c623-2d08-83eb-a3cc-df6dadef8474 claude_code
```

### Threads of the Codex Desktop app (0.165)

The ID in a `codex://threads/<id>` link is the thread ID mukade takes:

```powershell
mukade hop codex 01a181e2-4cd9-7c63-82b8-f75e3d6bb172 claude_code --cwd 'D:\Projects\daodan'
```

What to expect:

- **Several files**: read as Codex resumes it; `--all-branches` carries the earlier files' abandoned
  turns as branches ([rewound or branched](../what-travels.md#a-session-that-was-rewound-or-branched)).
- **Encrypted compaction**: `--compaction portable` is refused (exit 2) and a whole-history hop leaves
  the summaries out, counted. A long thread is therefore carried whole: a 17.8 MB thread became a
  4.1 MB Claude Code session of several hundred thousand tokens, which only a model with a very large
  context can resume. Every message in a resumed session reads the whole context first: the first one
  costs that much, or makes Claude Code compact before answering.
- **Code mode**: most tool calls are one `exec` script each. A script of only literal
  `text(await tools.<name>(<literal>));` statements is read as the calls it made, each translated like
  any other (`split_code_mode()`; `apply_patch` becomes a write or edit); any other script stays one
  call in text form. On 34 real rollouts (Codex 0.167), 725 of 981 scripts were split
  ([verification](../../verification/2026-11-11-codex-code-mode.md),
  [rule](../../tool-conversion-tables.md#5-reading-codex-desktop-code-mode-exec)). A real code-mode
  thread was hopped into Pi, which loaded it, and into Codex, which resumes it, on 2026-11-12
  ([Windows record](../../verification/windows-2026-11-12.md)).
- **PowerShell shell calls**: such rollouts declare PowerShell, so their shell calls translate only
  toward a destination that runs PowerShell, Codex on Windows included
  ([Tool calls and reasoning](../what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when)).
- **Reasoning** is OpenAI's: dropped toward any other provider, counted.
- **Subagents**: their messages to the main agent are left out on purpose (encrypted, readable only by
  OpenAI); the main agent's messages to them travel as text with that content replaced by
  `<encrypted by the source's provider, N chars>`
  ([technical page](../../harnesses/codex.md#how-mukade-reads-it)).
- **Model warning in Claude Code**: resuming prints `Session model gpt-… could not be restored …
  using claude-…`: the rows name the model that wrote each reply, which Claude Code does not know.
  Expected; nothing to fix.

## Codex on the other pages

The rules shared by every harness stay on their topic pages. What they say about Codex:

- **Listing.** `timestamp` comes from Codex's state database, else the rollout file's last write; a
  thread whose rollout file is gone, but that has a row in the newest `state_<n>.sqlite`, is listed
  `unreadable` ([The list output](../finding-sessions.md#the-list-output)).
- **Large sessions.** `overview` reads only the two ends of the file, and `dump --clip` decodes a
  file over 16 MiB one record at a time; `dump --stream` reads a Codex thread whole first
  ([A session of any size](../finding-sessions.md#a-session-of-any-size)).
- **Ask and models.** `--provider` is `-c model_provider=…`, `--effort` is
  `-c model_reasoning_effort=…`, `--ephemeral` forks a continued session (`exec fork --ephemeral`),
  `--no-tools` disables every tool feature and MCP server, makes the sandbox read-only and sends
  approvals to no one, and takes after `--` only the model's own options, but the tools the model
  catalog gives remain (`apply_patch`; code mode's `exec` for a GPT-6 or GPT-5.6 model):
  partial, and a thread started with sub-agent tools is not continued with it; `codex features list`
  and `codex mcp list` run first, and with the run share one `--timeout`; mukade counts the run's tokens alone; a model the picker hides is marked
  `hidden` ([`mukade ask`](../ask-and-models.md#mukade-ask),
  [`mukade models`](../ask-and-models.md#mukade-models)).
- **Chat.** On Windows Codex runs the hooks with PowerShell ([Local chat](../chat.md)); a launched
  Codex that never joins the room has not trusted them ([Troubleshooting](../troubleshooting.md#chat)).
- **Compaction.** `summary` is the way for a long Codex thread whose own summary is encrypted
  ([`summary`](../what-travels.md#summary-the-sources-own-model-writes-one); the `portable` refusal:
  [`portable`](../what-travels.md#portable-reuse-the-sources-compaction)).
- **Interrupted turns.** The sign is the `<turn_aborted>` message and the `turn_aborted` event
  ([A session with interrupted turns](../what-travels.md#a-session-with-interrupted-turns)).
- **Rollbacks.** A `thread_rolled_back` event, and how a branch written into Codex is undone so that
  Codex resumes the path ([rewound or branched](../what-travels.md#a-session-that-was-rewound-or-branched)).
- **Subagents.** What a subagent reported travels in the parent when it is readable
  ([Subagents](../what-travels.md#subagents-and-what-they-reported),
  [Carry the subagent sessions](../what-travels.md#carry-the-subagent-sessions)).
- **Losses.** The lines for encrypted agent messages, encrypted compaction summaries and the earlier
  file of a paginated thread ([What the `losses` lines mean](../moving-sessions.md#what-the-losses-lines-mean)).
- **A missing Codex version** ([Troubleshooting](../troubleshooting.md#finding-the-session-or-the-harness)).

## Not verified

From the [technical page](../../harnesses/codex.md#open-points) and its
[hosted chats](../../harnesses/codex.md#chats-hosted-by-chatgpt):

- A summary written by Codex's real model: only a mock so far **[U]**.
- The Desktop app with its agent in WSL: which shell it declares **[U]**.
- A chain of pages (a thread redone twice) **[U]**.
- Reasoning without `encrypted_content` against the real Responses API **[U]**.
- Hosted chats: reading the catalogue is covered by tests over fixture databases, and the released
  v0.2.0 listed the owner's real hosted chats on Windows 11 on 2026-11-21, where `dump` refused one
  ([record](../../verification/2026-11-21-hosted-chats-live.md)). Not verified: whether the
  catalogue's `thread_id` is the chat's id in ChatGPT's export; the layout of that export; what
  `missing_candidate` means.
- `work` and `handoff`: their command line was run on Windows 11 with v0.2.0 on 2026-11-21;
  `handoff --run`, the Codex CLI destination and the desktop app's "Work on disk" and "Start in…"
  are not seen yet ([Work on disk and handoff](../work-and-handoff.md#not-verified)).

## See also

- [Harnesses](README.md): every harness side by side.
- [Claude Code](claude-code.md): the usual other end of a Codex hop.
- [Work on disk and handoff](../work-and-handoff.md): what a hosted chat or a lost rollout left.
- [Choose what travels](../what-travels.md): compaction, branches, subagents, tools and reasoning.
- [Stores, executables and files](../configuration.md): `CODEX_HOME`, `--codex-exe`, resume.
- [Technical page](../../harnesses/codex.md): install, store layout, how mukade reads and writes it.
