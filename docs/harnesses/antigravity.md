# Antigravity CLI

Google's Antigravity CLI, launched as `agy`. mukade reads its conversations from the local
SQLite databases, hops them into the six other harnesses, writes new ones for a hop into it, and
runs it as a chat member. Verified on Windows 11: the writer live on agy 1.5.20
([record](../verification/2026-11-29-agy-writer-live.md)), the store and the hooks on 1.5.19; the
reader also on pond's agy 1.2.0 capture.

Evidence: **[V]** = observed on this machine; **[P]** = pond's agy adapter and fixtures
(`tenequm/pond`, Apache-2.0); **[D]** = the documentation agy installs under
`~/.gemini/antigravity-cli/builtin/skills/agy-customizations/docs/`; **[U]** = not established.

## Status in mukade

| | |
|---|---|
| **Read** (`list`, `dump`) | ✅ `conversations/<id>.db`, opened read-only with its WAL; schema 1, seven tables, `step_format` 0. Prompts, answers, reasoning, tool calls and results, errors, model, folder, forks and subagents. Token usage and error texts are in `raw`, under `decoded`. A legacy `.pb` is listed as unreadable |
| **Write** | ✅ a new database per hop (ADR-0006); tools travel as text; no model, no reasoning of its own, no image |
| **Hop as source** | ✅ into all six; agy's argument names are not mapped, so its tool calls travel as text |
| **Hop as destination** | ⚠️ `--dest-id` is a UUID the store does not hold; `--dest-path`, `--dest-agent`, `--metadata-file` and `--compaction native` are refused |
| **Resume** | ✅ headless; ⚠️ `agy --conversation <id>` in its window not run **[U]**; a headless one (`--resume-prompt`) reads agy's JSON reply and fails if the `conversation_id` differs |
| **Handoff** | ✅ `agy -i <prompt>` takes the prompt ([record](../verification/2026-11-29-agy-chat-live.md#the-handoff-command)); seen in a real terminal too: the folder is recorded and added to agy's trusted folders |
| **Summary by its own model** | ❌ refused: `agy -p` always records a conversation |
| **Ask** | ⚠️ `mukade ask antigravity`: `agy [--conversation <id>] --output-format json -p <prompt>`, the prompt an argument (not starting with `-`; one plain line through a `.cmd` launcher); `--model`, `--provider`, `--effort`, `--ephemeral` and `--no-tools` refused (no switch removes its tools); an answer in another conversation than the one asked for is an error; `--root` or `MUKADE_AGY_HOME` naming another store than agy's own is refused, as no variable moves it. Not run live **[U]** ([design](https://github.com/acaprino/mukade/blob/70f1e2617dc1558499f4af7f5f326f82e3c06ee6/docs/superpowers/specs/2026-12-08-ask-and-models-design.md)) |
| **Chat member** | ✅ `mukade chat launch antigravity` (hooks in the project's `.agents/hooks.json`), a live room on 1.5.20 ([record](../verification/2026-11-29-agy-chat-live.md)); ✅ it sends too, after `chat connect antigravity` (live, 1.5.20) |
| **mukade name** | `antigravity` |

## Quick start

```powershell
# 1. Point mukade at the store (agy has no variable of its own; this one is mukade's)
$env:MUKADE_AGY_HOME = "$HOME\.gemini\antigravity-cli"     # macOS/Linux: export MUKADE_AGY_HOME=~/.gemini/antigravity-cli

# 2. Find and inspect a conversation
mukade list antigravity
mukade dump antigravity YOUR_CONVERSATION_ID

# 3. Hop out, and hop in
mukade hop antigravity YOUR_CONVERSATION_ID claude_code --cwd 'C:\work\my-project'
mukade hop claude_code YOUR_CLAUDE_SESSION_ID antigravity --cwd 'C:\work\my-project'
agy --conversation NEW_CONVERSATION_ID      # from the project folder
```

## Install and locate

| | |
|---|---|
| Vendor | Google; closed source |
| Install | Windows: `winget install Google.AntigravityCLI` **[V]**. macOS/Linux: Google's script **[U]** |
| Launcher | `%LOCALAPPDATA%\agy\bin\agy.exe` or winget's link; elsewhere `~/.local/bin/agy` **[U]** |
| Store | `~/.gemini/antigravity-cli` **[V]**. No variable moves it, and on Windows `USERPROFILE` and `HOME` do not either **[V]** |
| User MCP file | `~/.gemini/config/mcp_config.json`, shared with the Antigravity App **[D]** |
| mukade discovery | catalog entry `antigravity`; flag `--agy-exe`, variable `MUKADE_AGY_EXE`; store variable `MUKADE_AGY_HOME`; `detect`, `scan` and `--root` recognize a store by its conversation databases |

## Session store

- One SQLite database per conversation, `conversations/<conversation-id>.db`, WAL while agy runs.
  Tables: `trajectory_meta`, `steps`, `gen_metadata`, `executor_metadata`, `parent_references`,
  `trajectory_metadata_blob`, `battle_mode_infos`; blobs are unencrypted protobuf **[V][P]**.
- Step types read: user input (14), planner response (15), tool step (132). Others (a subagent's
  message, 101) are kept as internal entries.
- `conversation_summaries.db` is asked for titles only: it is stale both ways **[P]**.
- A fork names its origin and step in `parent_references` (kinds 2 and 6); a reference to the
  conversation itself is a rewind. A subagent names its parent in its trajectory metadata **[P]**.
- agy keeps a summary cache of its own (`jetbox_summaries_proto.pb`): `agy conversations clean <id>`
  removes the database but leaves `brain/<id>/`, and a later run can restore the summary row
  **[V]**.

## Writing

What agy needs to continue a database, and what it adds itself:
[verification](../verification/2026-11-29-agy-writer-question.md).

## Hooks (chat)

mukade adds its hooks to the project's `.agents/hooks.json` under the name `mukade`, beside the
project's own; outside a room they do nothing. agy runs each command from that folder, passes the
environment through, and takes camelCase JSON **[V][D]**: `SessionStart` and `PreInvocation`
answer `{"injectSteps": [{"systemMessage": {"systemMessage": "..."}}]}`, `Stop` answers
`{"decision": "continue", "reason": "..."}`; an empty answer is accepted.

- agy has no prompt hook: mukade delivers at `PreInvocation`, before every model call.
- No folder is added to agy's workspace: agy runs its commands in the first of its workspace
  folders **by name**, so an added one can take the project's place
  ([record](../verification/2026-11-29-agy-hooks.md#workspace-order)).
- The MCP entry is `chat connect antigravity`'s, in the user file: no credential goes into a project.
  Without it a member receives the room's messages and cannot send. With it, agy still asks before
  running a tool: in `-p` mode it denies it and goes on, so pass `-- --settings <file>` with
  `{"permissions":{"allow":["mcp(mukade/*)"]}}`; the window asks the person **[U]**.
- The `mukade` entry **stays** in the project's `.agents/hooks.json` after the member exits. It
  names the mukade executable by path; agy ignores a hook whose program is gone, in print mode
  **[V]** (the window: **[U]**). Delete the key to undo it.
- Observing an agy member needs `MUKADE_AGY_HOME` set where the chat service starts.
