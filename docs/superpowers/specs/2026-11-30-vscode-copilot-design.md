# VS Code Copilot (`vscode_copilot`) support

Status: scope and vertical slices agreed with the owner on 2026-11-30 (source-only: list, read, dump, export, hop out and desktop window visibility; no writer, resume, handoff, summary or chat).

## Problem Statement

The owner uses GitHub Copilot Chat inside Visual Studio Code beside CLI and IDE agents, and wants to browse, read, export and hop those conversations into other harnesses from mukade. Today mukade does not read VS Code's local `chatSessions` store.

## Solution

VS Code Copilot becomes mukade's ninth harness, `vscode_copilot` (displayed as "VS Code Copilot"), as a read-only source. Mukade discovers sessions under VS Code's `User` directory (`workspaceStorage/<hash>/chatSessions/` paired with `workspace.json` for project folders, plus `globalStorage/emptyWindowChatSessions/`), replays VS Code's v3 append-only JSONL delta log (and falls back to legacy `.json` snapshots), exposes prompts, markdown answers, thinking blocks, tool calls/results, models and errors, and hops them into every supported destination.

## User Stories

1. As the owner, I see VS Code Copilot in the harness inventory with its resolved `code` binary and store status.
2. As the owner, I list VS Code Copilot chats across all VS Code workspaces and empty-window sessions, newest activity first, with their titles and decoded project folders.
3. As the owner, listing a store with 100+ sessions (including multi-megabyte `.jsonl` files) stays fast because listing extracts metadata without materializing full response payloads.
4. As the owner, I read and dump a VS Code Copilot session (both v3 `.jsonl` delta logs and legacy `.json` snapshots) with user prompts, assistant markdown replies, thinking blocks, tool calls/results, models and error ends.
5. As the owner, I hop a VS Code Copilot session into Claude Code, Codex, OpenCode, Pi, Hermes, DeepSeek Harness or Antigravity CLI and continue it there.
6. As the owner, I see VS Code Copilot in the desktop window's sidebar and session list with a Sigrid icon, marked non-destination.
7. As the owner, mukade refuses unsupported operations on VS Code Copilot (writing/hopping into it, terminal resume, handoff start, summary compaction and chat membership) with clear messages.

## Implementation Decisions

- **Identity and catalog.** Harness id `vscode_copilot`, display `"VS Code Copilot"`, binary `code` (`--vscode-exe`, `MUKADE_VSCODE_EXE`), store variable `MUKADE_VSCODE_COPILOT_HOME` (`env_is_mukades_own: true`), default store `%APPDATA%/Code/User` on Windows, `~/Library/Application Support/Code/User` on macOS, and `{xdg_config_home}/Code/User` on Linux.
- **Format replay.** Replays VS Code's v3 JSONL delta format (`kind: 0` initial snapshot, `kind: 1` path set, `kind: 2` array splice/append with optional index `i`) and also parses legacy monolithic `.json` session snapshots.
- **Workspace resolution.** Decodes `file://` URIs from sibling `workspace.json` (`folder` or `workspace` key) into local filesystem paths.
- **Source-only.** No destination writer, no resume command (`resume: []`, explicit `resume_refusal`), no handoff start, no summary compaction, no chat adapter, no lineage recorded.

## Testing Decisions

- **Seam 1 (Rust integration suite, CI Linux + Windows).** Synthetic v3 `.jsonl` (covering `kind: 0/1/2`, splice `i`, `customTitle`, `thinking`, `toolInvocationSerialized`, `errorDetails`) and legacy `.json` fixtures verified through `tests/vscode_copilot_reader.rs`, `tests/harnesses.rs`, `tests/architecture.rs`, `tests/cli.rs` and `src/catalog.rs`.
- **Seam 2 (Desktop tests, CI).** Updated desktop mock and existing smoke/inventory tests.

## Out of Scope

- Writing sessions back into VS Code's `workspaceStorage` or mutating `state.vscdb`.
- GitHub Copilot CLI (`~/.copilot/session-state/`) and VS Code Insiders (`Code - Insiders`).
- Terminal resume, handoff, summary compaction and chat membership.

## Further Notes

- Facts observed on the owner's Windows 11 machine on 2026-11-30: `%APPDATA%\Code\User\workspaceStorage` holds 23 workspaces with 121 `.jsonl` v3 files (up to ~31 MB) and 0 `.json` files, plus 2 `.jsonl` files under `globalStorage/emptyWindowChatSessions/`.
- Nothing is compiled or tested locally; all verification runs on GitHub Actions.
