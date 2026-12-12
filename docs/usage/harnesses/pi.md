# Pi

Pi is a minimal terminal coding agent from Earendil Inc., published on npm as
`@earendil-works/pi-coding-agent` and run as `pi`; its sessions are JSONL files in its agent
directory. This page is for a person who uses Pi with mukade; install, store layout and how mukade
reads and writes it are on the [technical page](../../harnesses/pi.md).

## At a glance

| | |
|---|---|
| CLI name | `pi` |
| Source, destination | both |
| Store | `PI_CODING_AGENT_DIR`, or `--root`: required by `list`, `overview`, `dump`, `write` and `hop`, even for a standard install (an empty variable is no root). Default, which only `mukade harnesses` falls back to: `%USERPROFILE%\.pi\agent` on Windows, `~/.pi/agent` on macOS and Linux |
| Executable | `--pi-exe <path>` or `MUKADE_PI_EXE` (a `.cmd` launcher works), else `pi` on `PATH`, else `%USERPROFILE%\.pi\agent\bin\pi.cmd`, `%APPDATA%\npm\pi.cmd` or `%APPDATA%\npm\pi` (Windows), `~/.pi/agent/bin/pi`, else the bare name `pi` |
| Written by | mukade, a JSONL file ([Notes](#notes)) |
| Session id | a UUID; `--dest-id` reserves one the store does not hold (one a session file's name holds: exit 2, `unsupported: Pi already has a session <id> (<its file>): --dest-id must name an id its store does not hold`), `--dest-path` the file, inside `PI_CODING_AGENT_DIR` ([Host and automation options](../automation.md#host-and-automation-options)) |
| Tool calls | translated into `read`, `bash`, `edit`, `write`, and `powershell` where Pi's `defaultTools` setting turns that tool on. A shell call stays a call only in the dialect Pi runs: the one `--dest-shell` names, else Pi's `shellPath` setting, else POSIX. A PowerShell call becomes `bash` toward a `shellPath` of PowerShell, else Pi's own `powershell` tool where it is on, else text. `grep`, `find` and `ls` travel as text unless `--tool-map` binds them |
| Reasoning | a signature, or an Anthropic encrypted payload written as a `redacted: true` thinking block. Pi speaks whatever provider it is configured with, so without `--dest-protocol` every reasoning block toward it is dropped |
| Native compaction | ✅ `compaction` with `firstKeptEntryId` (`--compaction native`) |
| Resume | the receipt's `pi -p --session <file>`, with a prompt added; interactive `pi --session <file>`. It names the file, not the id. Run it from the session's folder with `PI_CODING_AGENT_DIR` still set |
| Interrupted turns | the one destination that marks a cut reply `aborted`; the others write it as an ordinary reply |
| Subagents | Pi has none of its own: `list --children` adds nothing. `hop --children` into Pi writes each child as a session file of its own, unlinked (Pi's `parentSession` means fork) |
| Forks | a fork is linked to its origin's copy through the header's `parentSession`, when the origin was hopped into the same Pi store first |
| Chat | `launch`: one extension for that run (`pi -e`), nothing to do first. `connect`: `~/.pi/agent/mcp.json` (`$PI_CODING_AGENT_DIR`), key `mcpServers`. `trust`: not needed (`not_needed`) |
| Ask, models | `ask`: yes, through `pi -p --mode json`. `models`: `pi --list-models` (`--offline`) |
| Handoff | not a destination: Pi cannot be started with a first prompt yet, so `handoff` refuses it (exit 2, `unsupported: pi cannot be started with a first prompt yet …`) |

## Examples

```powershell
# Point mukade at the store (required, even for a standard install)
$env:PI_CODING_AGENT_DIR = Join-Path $HOME '.pi\agent'
# The sessions, one JSON line each; or name a store and let mukade infer the harness
mukade list pi
mukade list --root 'D:\portable\pi\agent'
# One session's row, and the session as one harness-neutral document
mukade overview pi YOUR_PI_SESSION_ID
mukade dump pi YOUR_PI_SESSION_ID --output C:\work\session.json
# Out of Pi: continue it in Claude Code
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
mukade hop pi YOUR_PI_SESSION_ID claude_code --cwd 'C:\work\my-project'
# Into Pi, keeping reasoning: name the protocol Pi's configured provider really uses
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --dest-protocol anthropic-messages
# Resume what was written: the file the receipt names, from the project folder
Set-Location 'C:\work\my-project'
pi -p --session 'C:\Users\you\.pi\agent\sessions\--C--work-my-project--\2026-10-28T16-00-00-000Z_a7b29d83-….jsonl' 'where were we?'
# Start Pi already in a chat room; arguments after -- go to Pi
mukade chat launch pi --room design --listen 300 -- --model sonnet
# Ask it with a provider and a model, the prompt from a file; list the models it can use
Get-Content .\prompt.md -Raw | mukade ask pi --provider openrouter --model YOUR_MODEL -
mukade models pi
```

The prompt from a file, in a POSIX shell:

```bash
mukade ask pi --provider openrouter --model YOUR_MODEL - < prompt.md
```

## Notes

- The new session goes below `PI_CODING_AGENT_DIR\sessions`, in the folder Pi itself would use for the
  project; the receipt's `resume` holds the chosen launcher and the session file path.
- Verify that Pi installation's provider credentials and configuration separately.
- A separate agent directory does not prove every resource Pi reads is isolated: Pi reads
  `~\.agents\skills` whatever `PI_CODING_AGENT_DIR` says
  ([technical page](../../harnesses/pi.md#how-mukade-writes-it)).
- Mukade reads only `<PI_CODING_AGENT_DIR>\sessions`: sessions Pi was told to keep elsewhere
  (`--session-dir`, `PI_CODING_AGENT_SESSION_DIR`, the `sessionDir` setting) are not found.
- Sessions written this way were run against Pi 1.2.0 and 1.4.0
  ([verification](../../verification/pi-session-and-reasoning-verification.md)); every other
  harness's fixture was also hopped into Pi 1.7.0 and read back, and Pi's fixture hopped out to the
  other five, without a model ([live runner](../../verification/2026-11-28-live-runner.md)).

## Pi on the other pages

The rules shared by every harness stay on their topic pages. What they say about Pi:

- **First hop.** The quick start continues a Claude Code session in Pi
  ([Quick start](../getting-started.md#quick-start)); a rehearsal writes into an empty scratch Pi
  store ([Rehearse first](../moving-sessions.md#rehearse-first)); the receipt shown is a real hop into
  Pi ([Reading the receipt and the manifest](../moving-sessions.md#reading-the-receipt-and-the-manifest)).
- **Detection.** A Pi store is recognized by its session records and its `models.json`
  ([`mukade detect`](../finding-sessions.md#mukade-detect)).
- **Listing.** `timestamp` is the newest record time; a fork's `parent` is the id in its origin file's
  header; Pi records no archived flag, so `--archived false` leaves nothing out
  ([The list output](../finding-sessions.md#the-list-output),
  [Archived sessions](../finding-sessions.md#archived-sessions)).
- **Large sessions.** `overview` reads only the two ends of the file; `dump --clip` (for a file over
  16 MiB) and `dump --stream` never hold the session whole, except that `--stream` reads a session
  with `context_edit` records whole first
  ([A session of any size](../finding-sessions.md#a-session-of-any-size)).
- **Ask and models.** `--provider` goes with `--model`, `--effort` is `--thinking`, `--ephemeral` is
  `--no-session` (a continued session is forked into the run's folder), `--no-tools` is
  `--no-tools --no-mcp --no-extensions` (no extension of the user's loads: one can add tools to each
  request). A model's `samplingParams` in models.json are merged into each request, so with
  `--no-tools` they may hold only sampling parameters (`temperature`, `top_p` and the like); a
  `tools` there, or a models.json mukade cannot read, is refused before the run. A models.json that
  is not a plain file (a FIFO, a device), or that is larger than 16 MiB, is refused too. Pi is given
  `--agent-dir` with the folder mukade checked: a Pi renamed by its package.json (`piConfig`, also
  through `PI_PACKAGE_DIR`) reads another folder and ignores `PI_CODING_AGENT_DIR`. So it then reads
  that folder's settings and keys too. `--agent-dir` came with Pi 1.7.0: an older Pi stops at once
  with "Unknown option: --agent-dir", and no request is sent
  (after `--` only the model's and the prompt's options and those that leave things out, each value
  as the next argument; `--tools`, `--no-builtin-tools`, `--extension` or `--approve` refused, and
  `--model=x` too: Pi reads it as a flag of its extensions, not as `--model`);
  `--session` is given to Pi as the session's file, so it continues from any folder. With
  `--no-tools`, a session that was made with tools (a `toolsAdded` in its file) is refused before
  the run: Pi rebuilds the request from the session, and a model that takes tool changes in the
  conversation (Anthropic's, the Responses API's `additional_tools`) is offered those tools again
  ([`mukade ask`](../ask-and-models.md#mukade-ask), [`mukade models`](../ask-and-models.md#mukade-models)).
- **Chat.** The extension gives the room's messages with the turn, waits before the run settles, and a
  prompt you type or Escape ends the wait ([Local chat](../chat.md)).
- **Compaction.** `portable` needs a Pi compaction in the source
  ([`portable`](../what-travels.md#portable-reuse-the-sources-compaction)); `native` writes the record
  above ([`native`](../what-travels.md#native-keep-everything-add-a-native-boundary)); Pi is the only
  source whose summary can be made from `--from-file`, because it forks from a file
  ([`summary`](../what-travels.md#summary-the-sources-own-model-writes-one)).
- **Interrupted turns.** The sign is an assistant message with `stopReason: "aborted"`
  ([A session with interrupted turns](../what-travels.md#a-session-with-interrupted-turns)).
- **Branches.** A session navigated in `/tree` keeps its abandoned entries; `--all-branches` carries
  them, written in one file whose last entry is the leaf
  ([rewound or branched](../what-travels.md#a-session-that-was-rewound-or-branched)).
- **Shell calls and reasoning**, and `--dest-protocol` to keep reasoning
  ([Tool calls and reasoning](../what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when)).
- **Speed.** Pi's `--version` takes about half a second, so mukade reads the version from the npm
  package the launcher starts ([Speed](../troubleshooting.md#speed)).
- **Long paths on Windows.** Pi files a session under a folder named after the whole project path,
  which can pass 260 characters: use a shorter `--cwd` ([Troubleshooting](../troubleshooting.md#writing)).

## Not verified

From the [technical page's open points](../../harnesses/pi.md#open-points), [next.md](../../../next.md)
and [Local chat](../chat.md):

- The `connect` entry for Pi follows its documented format and has not been tried live **[U]**.
- The launch extension follows the plugin API of Pi 1.5.2 and runs, under Node, against a real
  service in the test suite; a launched Pi 1.4.0 has joined, answered and woken while listening on
  Windows ([run 10](../../verification/2026-11-12-chat-live.md#run-10-a-launched-opencode-pi-and-claude-code-real-models-on-windows)),
  and a launched 1.7.0 joined its room against a mock model
  ([live runner](../../verification/2026-11-28-live-runner.md)), but 1.5.2 itself has not been run
  live **[U]**.
- A real Pi session navigated with `/tree` has not been hopped yet **[U]**.
- The tool schemas of 1.4.0 beyond `read`, shell-command hooks, the events of the web extensions, and
  whether the `/latest` documentation matches 1.2.0 **[U]**.

## See also

- [Harnesses](README.md): every harness side by side.
- [Getting started](../getting-started.md): a first hop, from Claude Code into Pi.
- [Moving a session](../moving-sessions.md): `hop`, `write` and the receipt.
- [Choose what travels](../what-travels.md): compaction, branches, tools and reasoning.
- [Stores, executables and files](../configuration.md): `PI_CODING_AGENT_DIR`, `--pi-exe`, resume.
- [Technical page](../../harnesses/pi.md): install, store layout, how mukade reads and writes it.
