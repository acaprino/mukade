# Antigravity IDE (`antigravity_ide`) support

Status: scope, test seams and three vertical slices agreed with the owner on 2026-11-30 (source-first; writer gated on a live check showing Antigravity IDE opens a conversation database mukade wrote).

## Problem Statement

The owner uses Google's Antigravity IDE beside Antigravity CLI and the other harnesses mukade supports. Although Antigravity IDE stores its conversations in the same SQLite schema-1 protobuf format as Antigravity CLI, it keeps them in its own store directory under the user's Gemini folder. Today mukade only discovers Antigravity CLI's store, so Antigravity IDE conversations do not appear in the harness inventory, session listings, or the desktop window without manually overriding the CLI store variable.

## Solution

Antigravity IDE becomes mukade's eighth harness, `antigravity_ide` (displayed as "Antigravity IDE"), sharing the existing SQLite-and-protobuf conversation reader with Antigravity CLI while keeping its own store default, environment override, binary discovery and capabilities. It enters as a read-only source: mukade lists, reads, dumps, exports and hops its conversations into every supported destination, and displays them in the desktop window beside Antigravity CLI. Writing back into Antigravity IDE is gated on a live check proving the IDE lists and opens a database mukade wrote.

## User Stories

1. As the owner, I see Antigravity IDE in the harness inventory with its resolved binary and store status, separate from Antigravity CLI, so I know mukade found both installations.
2. As the owner, I list Antigravity IDE conversations with their ids, titles, project folders and last activity timestamps, newest first, without changing the Antigravity CLI store variable.
3. As the owner, I see Antigravity IDE in the desktop window's sidebar and session list with a Sigrid icon, separate from Antigravity CLI.
4. As the owner, I read and dump an Antigravity IDE conversation (prompts, answers, reasoning, tool calls and results, errors, model, folder, forks and subagents) using the same schema-1 reader verified for Antigravity CLI.
5. As the owner, I hop an Antigravity IDE conversation into Claude Code, Codex, OpenCode, Pi, Hermes, DeepSeek Harness or Antigravity CLI and continue it there.
6. As the owner, I export an Antigravity IDE conversation as a portable document.
7. As the owner, I point mukade at a custom Antigravity IDE store directory with a dedicated environment variable or root flag to inspect a backup or copy.
8. As the owner, I override the Antigravity IDE executable with a dedicated flag or environment variable when it is installed outside the default location.
9. As the owner, mukade refuses unsupported operations on Antigravity IDE (writing/hopping into it before live verification, resuming in a terminal, handoff start, summary compaction and chat membership) with a clear refusal instead of failing silently or corrupting IDE state.
10. As the owner, a legacy encrypted protobuf conversation without a SQLite database is listed as unreadable with an explanation, and an unknown database schema version is refused with what was found.
11. As the owner, once a live check confirms Antigravity IDE opens a conversation database mukade wrote, I can hop sessions from other harnesses into Antigravity IDE.
12. As the owner, the documentation records which Antigravity IDE paths, binary locations and capabilities were verified on Windows and which remain unverified or out of scope.

## Implementation Decisions

- **Identity and catalog.** The harness id is `antigravity_ide`, displayed "Antigravity IDE". Its executable name is `antigravity-ide`, overridable via a dedicated `--antigravity-ide-exe` flag and `MUKADE_AGY_IDE_EXE` variable, with a Windows catalog fallback to the official per-user installer launcher under local app data.
- **Store and override.** The default store is the user's `.gemini/antigravity` directory on every platform (observed on the owner's Windows machine with three schema-1 SQLite databases and `conversation_summaries.db`; `.gemini/antigravity-ide` holds only a migration marker). Because Antigravity IDE has no environment variable that moves its store, mukade defines its own store variable `MUKADE_AGY_IDE_HOME` (marked as mukade's own in the catalog), moving only where mukade reads.
- **Shared reader, distinct harness metadata.** Antigravity IDE reuses the Antigravity CLI SQLite-and-protobuf reader parameterized by harness identity and store root, so listed and read sessions report `antigravity_ide` as their harness and keep separate stamp-keyed listing cache keys without duplicating parsing logic.
- **Store detection.** Directory layout detection keeps matching the shared Antigravity conversation database layout without introducing an ambiguous duplicate match for the same directory; explicit root selection and default store resolution distinguish CLI from IDE.
- **Source-only initial capabilities.** In the first slice, Antigravity IDE has no destination writer, no interactive or headless resume command, no handoff start command, no summary compaction runner, and no chat room adapter (MCP or hooks). Every unsupported action returns a clear refusal.
- **Desktop integration.** Antigravity IDE appears in the desktop harness inventory, sidebar, session list and reader using a Sigrid icon (no custom vendor SVG or stylesheet), with no sandbox installation offered.
- **Writer gate.** Enabling Antigravity IDE as a destination is deferred to a dedicated live check against the owner's real store (only with explicit per-run approval), verifying whether the IDE lists and continues a database mukade wrote alongside its own index.

## Testing Decisions

- **Good test standard.** Tests assert observable user behavior (inventory output, listed ids/titles/folders/times, read items, hop-out receipts, explicit refusals for unsupported writes/resume/chat, desktop mock rendering) rather than internal protobuf or implementation details.
- **Seam 1 (Rust integration suite, CI Linux + Windows).** Reuse the existing Antigravity schema-1 fixtures and the existing harness conformance, catalog, architecture, CLI and reader test suites to verify `antigravity_ide` end to end.
- **Seam 2 (Desktop tests, CI).** Reuse the existing desktop mock and smoke tests to confirm `antigravity_ide` integrates cleanly with the sidebar, list and harness inventory.
- **Seam 3 (Live check, gated).** Deferred to slice 02; never touches the real Antigravity IDE store during automated tests.

## Out of Scope

- Writing into Antigravity IDE before the live verification check succeeds.
- Terminal resume, handoff start, summary compaction and chat room membership for Antigravity IDE.
- Decrypting legacy encrypted `.pb` files.
- Mutating Antigravity IDE's internal VS Code workspace index (`state.vscdb`).
- VS Code Copilot support (handled in its own spec and slices immediately after Antigravity IDE).

## Further Notes

- Facts observed on the owner's Windows 11 machine on 2026-11-30:
  - Store at `~/.gemini/antigravity/conversations/` holds 3 `.db` files with WAL/SHM sidecars; `PRAGMA user_version` is 1, all 7 tables match Antigravity CLI (`battle_mode_infos`, `executor_metadata`, `gen_metadata`, `parent_references`, `steps`, `trajectory_meta`, `trajectory_metadata_blob`), and `step_format` is 0.
  - `~/.gemini/antigravity/conversation_summaries.db` is present.
  - `~/.gemini/antigravity-ide/` contains only `.ide_migration`.
  - Installed Windows launcher found under `%LOCALAPPDATA%\Programs\Antigravity IDE\bin\antigravity-ide.cmd` beside `Antigravity IDE.exe`.
- Nothing is compiled or tested locally on the owner's machine; all Rust and desktop verification runs on GitHub Actions.
