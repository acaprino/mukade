# VS Code Copilot

GitHub Copilot Chat in Visual Studio Code keeps its chats as files under VS Code's `User` folder.
Mukade reads them and hops them into the other harnesses: VS Code Copilot is a **source only**. This
page says how to point mukade at that folder, list and read the chats, and hop out of them; the
format's facts are on the [technical page](../../harnesses/vscode-copilot.md).

## At a glance

| | |
|---|---|
| CLI name | `vscode_copilot` |
| Source, destination | a source only. A `hop` or a `write` into it is refused before anything is written (exit 2): `unsupported: vscode_copilot is a source only: mukade does not write its sessions` |
| Store | `MUKADE_VSCODE_COPILOT_HOME`, mukade's own variable: VS Code's `User` folder, holding `workspaceStorage/` and `globalStorage/`. Normally `%APPDATA%\Code\User` (Windows), `~/Library/Application Support/Code/User` (macOS), `~/.config/Code/User` (Linux; `$XDG_CONFIG_HOME/Code/User` when that is set). Or `--root`. Required by `list`, `overview` and `dump`, and by a `hop` out of it (an empty variable is no root); only `mukade harnesses` falls back to the default |
| Read | `workspaceStorage\<hash>\chatSessions\<session-id>.jsonl` (or `.json`), its project folder taken from the `workspace.json` beside `chatSessions` (its `folder` or `workspace` URI); and `globalStorage\emptyWindowChatSessions\*`, chats of a window with no folder. The v3 append-only `.jsonl` delta logs and the legacy `.json` snapshots are both read |
| What a chat holds | prompts, markdown answers, thinking blocks, tool calls and their results, the model of each answer, the folder and errors. A prompt VS Code itself started (`isSystemInitiated`) is not counted as typed by the person |
| Executable | `--vscode-exe <path>` or `MUKADE_VSCODE_EXE`, else `code` on `PATH`, else `%LOCALAPPDATA%\Programs\Microsoft VS Code\bin\code.cmd` (Windows) or `/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code` (macOS), else the bare name `code`. Mukade only resolves it: `mukade harnesses` shows it and asks its version; no session command starts it |
| Hop out | into Claude Code, Codex CLI, OpenCode, Pi, Hermes Agent, DeepSeek Harness and Antigravity CLI. Copilot's tools (`copilot_readFile`, …) have no mapping, so its calls travel as text; thinking is dropped unless `--reasoning as_text`; a request that ended in an error is written as an ordinary reply, counted |
| Archived, live | never archived; `live` is `null` |
| Subagents, forks | none: VS Code records no lineage, so `list --children` adds nothing and no chat is a fork |
| Resume | none: open the chat in VS Code (the desktop app says so) |
| Summary by its own model | refused (exit 2): VS Code has no headless run |
| Chat | refused: no `launch` adapter, no `connect` file, `trust` refused (exit 2) |
| Ask, models | refused (exit 2): no headless run, no command that lists its models |
| Handoff | not a destination (exit 2). As a source it works: `work` and `handoff` read the chat's project folder |

## Examples

```powershell
# Point mukade at VS Code's User folder (VS Code has no such variable; this one is mukade's)
$env:MUKADE_VSCODE_COPILOT_HOME = "$env:APPDATA\Code\User"
# Every chat of every workspace, and of windows with no folder, newest first
mukade list vscode_copilot
# One chat's row, and the chat as one harness-neutral document
mukade overview vscode_copilot YOUR_COPILOT_SESSION_ID
mukade dump vscode_copilot YOUR_COPILOT_SESSION_ID --output C:\work\chat.json
# One chat file read directly, without the store (no id with --from-file)
mukade dump vscode_copilot --from-file "$env:APPDATA\Code\User\workspaceStorage\YOUR_WORKSPACE_HASH\chatSessions\YOUR_COPILOT_SESSION_ID.jsonl" --output C:\work\chat.json
# Hop out: continue the chat in Claude Code
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
mukade hop vscode_copilot YOUR_COPILOT_SESSION_ID claude_code --cwd 'C:\work\my-project'
# The same, keeping Copilot's thinking as labelled text instead of dropping it
mukade hop vscode_copilot YOUR_COPILOT_SESSION_ID claude_code --cwd 'C:\work\my-project' --reasoning as_text
# What git knows about the chat's project folder
mukade work vscode_copilot YOUR_COPILOT_SESSION_ID
```

On macOS and Linux the folder is elsewhere:

```bash
export MUKADE_VSCODE_COPILOT_HOME="$HOME/Library/Application Support/Code/User"   # macOS
export MUKADE_VSCODE_COPILOT_HOME="${XDG_CONFIG_HOME:-$HOME/.config}/Code/User"    # Linux
```

Each command was run on Linux against a copy of the repository's fixture (`fixtures/vscode_copilot`:
one workspace chat and one legacy empty-window chat), with scratch paths and a scratch Claude Code
store in place of the ones shown.

## Notes

- **Ids.** A chat's id is the `sessionId` it records, which is also its file's name
  (`<session-id>.jsonl`): `list` shows the recorded one (else the file's name), and `dump` and `hop`
  find the chat by its file's name. `overview` takes the whole id a listing shows; `dump` and `hop`
  take the whole id, or the start of exactly one id.
- **Titles and times.** The title is the chat's custom title, else its first prompt. `timestamp` is
  the file's last write, else the chat's creation date.
- **Project folders.** `cwd` is the workspace's folder, decoded from the `file://` URI in
  `workspace.json` (`file:///c%3A/work/repo` is `C:\work\repo`). A chat of a window with no folder
  has `cwd` `null`: `work` and `handoff` refuse it (`this session has no folder on this machine`,
  exit 2).
- **Listing stays cheap.** `list` reads a `.jsonl` file line by line for its id, title and time
  without rebuilding the answers, so a store of multi-megabyte chats lists quickly. A file that cannot
  be read is listed with its reason in `unreadable`.
- **Compaction.** A Copilot chat holds no compaction record mukade reads, so `--compaction portable`
  is refused (exit 2), and `--compaction summary` too (VS Code has no headless run). Hop the whole
  chat, or use `--compaction native` toward a destination that takes it.
- **`--all-branches`** is refused (exit 2).
- **Token counts.** Each answer's `promptTokens` and `completionTokens` stay in the entry's `raw`.
- **Not read:** GitHub Copilot CLI's own store (`~/.copilot/session-state/`) and VS Code Insiders
  (`Code - Insiders`) are outside what mukade supports.
- **Open, do not resume.** No terminal command opens a Copilot chat: the desktop app answers
  `VS Code Copilot has no terminal resume command: open the chat in VS Code`.
- **Verified** on Windows 11 (2026-11-30): 23 workspaces, 121 v3 `.jsonl` delta-log chats (up to
  about 31 MB) and 2 empty-window chats were read
  ([design](../../superpowers/specs/2026-11-30-vscode-copilot-design.md)).

## VS Code Copilot on the other pages

- **Finding and reading.** `list`, `overview`, `dump`, `--clip` and `--stream` work as for any
  harness; the chat is read whole first ([Finding and reading sessions](../finding-sessions.md)).
- **A hop out**, the receipt and the manifest: [Moving a session](../moving-sessions.md).
- **Tool calls and reasoning** of the source, and what `losses` says about them:
  [Tool calls and reasoning](../what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when).
- **The folder's work.** `mukade work vscode_copilot <id>` and `mukade handoff vscode_copilot <id>
  claude_code` work on a chat whose folder is on this machine
  ([Work on disk and handoff](../work-and-handoff.md)).
- **Stores and executables.** `MUKADE_VSCODE_COPILOT_HOME`, `--vscode-exe`, `MUKADE_VSCODE_EXE`
  ([Stores and executables](../configuration.md#stores-and-executables)).

## Not verified

- **macOS and Linux.** The store locations there are the catalog's; no store was read on them.
- **Writing into VS Code** is out of scope: mukade does not write `workspaceStorage` or VS Code's
  `state.vscdb`.

## See also

- [Harnesses](README.md): every harness side by side.
- [Finding and reading sessions](../finding-sessions.md): `list`, `overview`, `dump`.
- [Moving a session](../moving-sessions.md): `hop` and the receipt.
- [Choose what travels](../what-travels.md): compaction, tools and reasoning.
- [Work on disk and handoff](../work-and-handoff.md): `work` and `handoff` on a chat's folder.
- [Stores, executables and files](../configuration.md): `MUKADE_VSCODE_COPILOT_HOME`, `--vscode-exe`.
- [Technical page](../../harnesses/vscode-copilot.md): the format, as verified.
