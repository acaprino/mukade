# Antigravity CLI (`agy`) support

Status: scope agreed with the owner on 2026-11-28 (everything, the writer included; tests on the pond
fixtures now, a live check with the installed `agy` later). Test seams and the eight slices approved the
same day. Slice 01 decided one change: mukade reads the store through its own `MUKADE_AGY_HOME` (agy has
no variable), so the CLI and the tests point at a store as they do for the other harnesses.

## Problem Statement

The owner uses Google's Antigravity CLI (`agy`, 1.5.19, installed with winget) next to the six harnesses
mukade supports, but mukade cannot see its conversations: they do not appear in `mukade list` or in the
window, cannot be read, exported or hopped into another harness, and no session of another harness can
be continued in `agy`. `agy` cannot join a mukade chat room either. The project's own reference still says
Antigravity keeps no local transcript, which is no longer true.

## Solution

`agy` becomes mukade's seventh harness, `antigravity`. Mukade finds its binary and its store, lists and
reads its conversations (text, reasoning, tool calls and results, errors, model, folder, forks and
subagents), hops them into the six other harnesses, and resumes them with `agy --conversation <id>`. A
session of another harness reaches `agy` two ways: a handoff that starts `agy` with a prompt (no format
risk), and a native write of a conversation database, enabled only after `agy` itself has been shown to
open one that mukade wrote. `agy` joins chat rooms through its MCP configuration and its hooks. The docs
say what was verified, against which `agy` version.

## User Stories

1. As the owner, I see Antigravity in `mukade harnesses` with its version, binary and store, so I know mukade found it.
2. As the owner, I see Antigravity's conversations in `mukade list antigravity`, newest activity first, with their title and folder.
3. As the owner, I see the same conversations in the desktop window's sidebar and session list, with an icon that tells Antigravity apart.
4. As the owner, I read an Antigravity conversation in mukade (`read`, `dump`, the window's reader): my prompts without the wrapper tags agy adds, the agent's answers, its reasoning, each tool call with its result, and failed steps.
5. As the owner, I see which model answered each turn and how many tokens it used.
6. As the owner, a conversation agy is writing right now reads with its latest steps, without mukade disturbing it.
7. As the owner, a fork made with `/fork` shows its origin conversation and the step it was forked at.
8. As the owner, a subagent's conversation shows under the conversation that started it, and `hop --children` carries it along.
9. As the owner, I hop an Antigravity conversation into Claude Code, Codex, OpenCode, Pi, Hermes or DeepSeek Harness and continue it there.
10. As the owner, I export an Antigravity conversation as a portable document.
11. As the owner, I resume an Antigravity conversation from mukade and the terminal opens `agy` on it, in the conversation's folder.
12. As the owner, I hand a session of another harness to `agy` and `agy` starts with that session's handoff note as its first prompt.
13. As the owner, I hop a session of another harness into Antigravity and `agy` lists and opens it as one of its own conversations.
14. As the owner, retrying a hop into Antigravity with the same `--dest-id` never makes a second conversation with that id.
15. As the owner, mukade refuses clearly what Antigravity cannot take (a summary run, native compaction, an OpenCode-only option) instead of writing something agy cannot open.
16. As the owner, a legacy encrypted `.pb` conversation is listed with the reason it cannot be read, not silently skipped.
17. As the owner, a conversation database of a newer, unknown schema is refused with the schema it found, not misread.
18. As the owner, I start `agy` as a member of a mukade chat room from the window or the command line.
19. As the owner, `mukade chat connect antigravity` adds the chat service to agy's MCP configuration without touching the other servers there.
20. As the owner, an `agy` member receives the room's messages through its hooks, as the other harnesses do.
21. As the owner, I point mukade at another Antigravity store with a root flag, to read a copy or a backup.
22. As the owner, I name the `agy` binary with a flag or a variable when it is not where mukade looks.
23. As the owner, the docs tell me which agy version each claim was verified against, and what was not verified.
24. As the owner, mukade never writes into my real Antigravity store during tests unless I ask for it in that run.

## Implementation Decisions

- **Name.** The harness id is `antigravity` (product names, as `deepseek_harness`), displayed "Antigravity CLI"; the binary is `agy`, found through a `--agy-exe` flag and a `MUKADE_AGY_EXE` variable, then the catalog's locations: on Windows the official installer's folder under the local app data (`agy\bin`, file name `agy.exe` assumed and confirmed by the live check) and winget's link folder (seen on the owner's machine); `~/.local/bin/agy` elsewhere. Only the CLI's store is in scope; the Antigravity App and IDE stores share the format and can be read by pointing the root at them, without being searched for.
- **Store.** The root is `~/.gemini/antigravity-cli`. agy has no variable that moves it, and on Windows it ignores `USERPROFILE` and `HOME` (checked with 1.5.19): the catalog names no store variable, the adapter sets none on agy's processes, and mukade's root flag moves only mukade's own reads and writes. The store is recognised by its `conversations` folder and its `conversation_summaries.db`.
- **Format.** One SQLite database per conversation in `conversations`, named by the conversation id, schema version 1 with seven tables (`trajectory_meta`, `steps`, `gen_metadata`, `executor_metadata`, `parent_references`, `trajectory_metadata_blob`, `battle_mode_infos`); every blob is unencrypted protobuf. The same at 1.2.0 (pond's fixtures) and 1.5.19 (the owner's store). The reader gates on the schema version, the seven tables and `step_format` 0, and refuses anything else with what it found. The `brain` transcript mirror is not read: it drops steps and carries no model, folder or lineage.
- **Protobuf.** A small wire-format decoder and encoder of mukade's own (varints, length-delimited fields, fixed widths) reads and writes only the fields named here; no protobuf crate and no vendored `.proto` files (their provenance is Google's closed binary). Unknown fields are skipped on read.
- **What is read.** A step's payload: user text (the bare prompt), the planner response's text, reasoning and tool calls (id, name, JSON arguments), a generic step's result text tied to its call by the call id in the step's metadata, failed steps with their short and full error, the step's time, source and token usage. The model name comes from the generation metadata. The folder and creation time come from the trajectory metadata (`file://` URIs). A headless run without a workspace has no folder. The title comes from `conversation_summaries.db` and falls back to the first prompt; the index is not trusted for anything else (it is known to be stale both ways). Reasoning signatures are Gemini's and have no destination that speaks Gemini: they are dropped, as an unknown protocol's opaque payload is.
- **Listing.** Conversations are the `.db` files; last activity is the newer time of the database and a non-empty `-wal`, so a live conversation sorts first. A `.pb` without a `.db` is listed as unreadable (legacy encryption). A live database is opened read-only with its WAL, never checkpointed or written; the listing uses the same stamp-keyed cache as Claude Code.
- **Lineage.** A fork names its origin and step in `parent_references` (reference type fork); a reference to the conversation itself is a rewind, not lineage. A subagent names its parent and root in its trajectory metadata. Both feed the existing fork and children model.
- **Resume and handoff.** Headless resume is `agy -p --conversation <id>`, interactive resume `agy --conversation <id>`, interactive start `agy -i <prompt>`; all run in the conversation's folder, because agy scopes conversations to the folder it starts in. agy 1.5.18 runs a fresh conversation when the id is unknown and still exits 0: a headless resume compares the `conversation_id` of its JSON output with the id asked for.
- **Writer (gated).** A destination writes a new conversation database with the steps mukade can fill: user input, planner response (text, reasoning text, tool calls), generic tool results, and the trajectory metadata with the folder. Tool calls travel as text in this round. It refuses `--dest-path`, an existing id and `--compaction native` until shown to work. `--compaction summary` is refused only from agy as a source (agy has no run that saves nothing); a summary another harness wrote hops in like any text (changed 2026-11-29). Which other rows agy needs (generation and executor metadata, a summary row, a `brain` folder) is the open question of the writer's first slice; the writer is registered only once a database mukade wrote is listed by `agy conversations list` and opened by `agy --conversation`. If agy will not open one, Antigravity stays a source plus a handoff destination, and the ADR says so.
- **Chat.** `chat connect` adds the service under its own name to agy's user MCP file in `~/.gemini/config` (shared with the Antigravity App on the owner's machine; only the mukade entry is written, other servers are preserved). A member is started with `agy -i` and hooks in the workspace's `.agents` folder (SessionStart to join, PreInvocation to deliver, Stop to wait), so the global hooks file stays untouched. agy's hook output contract is not documented: the chat slice starts by recording it live.
- **Desktop.** Antigravity appears in the harness inventory, the sidebar and the lists like the others, with one of Sigrid's icons (no vendor logo, as for Hermes and DeepSeek Harness). It has no sandbox install: it is not an npm package and its store cannot be isolated. The install command shown is winget's on Windows and the official script elsewhere.
- **ADR.** A new ADR records that Antigravity enters as a source first, that its writer is gated on agy opening what mukade wrote, and that its store cannot be isolated; it corrects the persistence reference.

## Testing Decisions

- A test passes on what a user observes: the sessions listed with their ids, titles, folders and times; the items read back with their roles, text, tool calls and results; refusals with their message; a hop's exit code and the destination's listing. No test inspects protobuf bytes it did not get from agy, except the codec's own round trip.
- Seam 1: the existing Rust integration tests, a reader test file for Antigravity like the other harnesses' reader tests, plus the catalog, architecture, CLI and harness-table tests that every harness already passes, run by CI on Linux and Windows. Fixtures: pond's real agy 1.2.0 capture (Apache-2.0, kept with its licence notice): a conversation with tools and an error step, a fork, a subagent pair and a headless run.
- Seam 2: the existing writer round trip (mukade writes, mukade reads back the same items) for the writer, and the live check by agy itself, recorded under `docs/verification` with the agy version: `agy conversations list` names the conversation (no model) and `agy --conversation <id> -p` continues it (a model call, only when the owner asks in that run). Because the store cannot be isolated, the live check writes into the owner's real store only with the owner's go-ahead for that run, and removes what it wrote with `agy conversations clean`.
- Seam 3: the existing desktop mock and smoke tests for the window.
- No new seam. Nothing is compiled on the owner's machine: Rust and the desktop build are proven on GitHub Actions; the live check uses the CI-built mukade.

## Out of Scope

- The Antigravity App and IDE stores as searched locations (readable by pointing the root at them).
- Legacy encrypted `.pb` conversations (listed as unreadable, not decrypted: the key is Google's).
- Typed tool calls written into agy (tools travel as text this round), Gemini reasoning signatures, remote-agent conversations, battle mode.
- A sandbox install of agy, and agy in the live test runner on Windows unless the owner allows its real store for that run.
- Summary compaction into or from agy.

## Further Notes

- Facts checked on the owner's machine (2026-11-28): agy 1.5.19 at winget's link; its store schema equals pond's 1.2.0 fixtures; `USERPROFILE` and `HOME` do not move its store on Windows; `agy conversations list` needs no model. On Linux, whether `HOME` isolates it is not checked.
- Sources: the official docs (reference, hooks, MCP, headless, conversations, resume), `mjacobs/agy-reader` (schema check at 1.5.18), `tenequm/pond` (spec and fixtures at 1.2.0), `EliasOlie/agyh` (a copied agy database resumes in a fresh home), issues of `google-antigravity/antigravity-cli`.
- Open facts the slices settle: the rows agy needs to open a written database; agy's hook output contract; whether its Windows binary is `agy.exe` in the installer's folder.
- Order: listing and reading first, then tools, lineage and hop out, then the writer's live question, then the writer, then chat, then the docs. This comes alongside the 2026-11-28 live-test spec; when that runner exists, agy joins it under the isolation rule above.
