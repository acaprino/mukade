# How Mukade works

[Build the project](development.md) · [Client protocol](usage/automation.md) · [Design decisions](adr/README.md) · [Add a harness](#adding-a-harness)

Mukade exposes one set of session operations through a Rust library, a command line and a desktop host. Chat, model access, plugin projects and installation maintenance have separate state and permissions. Start at the boundary that owns the behavior.

## Programs and data

| Component | Entry point | Responsibility |
| --- | --- | --- |
| Desktop | [React](../apps/desktop/src/) and [Tauri](../apps/desktop/src-tauri/src/) | Sigrid views, native dialogs, command routing and recovery after interrupted operations |
| CLI and library | [CLI](../src/cli.rs), [public types](../src/lib.rs), [serve](../src/serve/mod.rs) | Session transfers, workspace reports, local prompts, and JSON Lines requests |
| Chat | [mukade-chat](../crates/mukade-chat/), [chat](../src/chat/), [bus](../src/bus/) | Room service, member and host credentials, launches, delivery, direct API requests, endpoint profiles and their vault, and remote members |
| Model catalog | [model-registry](../crates/model-registry/) | Validated local snapshots, provider variants and profile hints |
| Plugin Management | [mukade-plugin-cli](../crates/plugin-cli/), [mukade-plugin-core](../crates/plugin-core/src/management.rs) and [plugin-registry](../crates/plugin-registry/) | Sources, target profiles, plans, registry revisions, ownership and recovery |
| Plugin Synthesis | [mukade-plugin-cli](../crates/plugin-cli/), [mukade-plugin-core](../crates/plugin-core/src/synthesis.rs), [plugin-factory](../crates/plugin-factory/) and [factory](../factory/) | Project archives, authoring jobs, package checks and harness-specific builds |
| Harness management | [vago](../crates/vago/) and [vago-core](../crates/vago-core/) | Installation discovery, profile relationships, receipts and reviewed maintenance plans |

The Windows desktop speaks [JSON Lines](usage/automation.md#mukade-serve) to sibling processes. Release `mukade` delegates chat and remote commands to `mukade-chat`. The default development build enables these features in the main binary too. Vago has its own versioned JSON interfaces. [Storage](usage/configuration.md#where-its-files-go) distinguishes native profiles from application data.

The [CLI dispatcher](../src/cli.rs) forwards `mukade plugins` and `mukade factory` to the same sibling that serves desktop plugin requests. Plugin Management owns discovery, settings validation, maintenance locks and Sync. Plugin Synthesis owns project actions and the factory CLI. Both share job status, cancellation, project verification and the registry under `MUKADE_DATA_DIR/plugins`. See [program boundaries](adr/ADR-0013-desktop-and-command-boundaries.md) and [CLI examples](usage/plugin-cli.md).

## Plugin workflows and package projects

| Question | Authority |
| --- | --- |
| What can this harness do for a goal? | The [profile](adr/ADR-0010-native-plugin-orchestration.md) binds ordered steps to installed skills. Dispatch combines only the selected goals, lists each shared step once and rejects incompatible ordering. The host executes the plan. |
| What is in this project? | The [archive](../factory/docs/adr/ADR-0028-desktop-projects-and-sync.md#inspect-a-project) supplies the capability list. Its optional decision graph traces inputs and constraints. Both views show the steps of an example or simulation. |
| What changes on disk? | [Opening a trusted collection](adr/ADR-0011-native-project-sync.md) can install eligible skills on enabled profiles. Sync keeps [originals intact](adr/ADR-0012-immutable-plugin-sources.md) and checks [ownership, confirmation and recovery](adr/ADR-0014-plugin-sync-and-recovery.md) per target. |

A profile can use native workflows without a project. Two profiles can share an archive while exposing different goals. Inspect a file with `mukade factory project info FILE.mp` before deciding to enroll it.

## Follow a session transfer

1. **Resolve.** [The catalog](reference/harness-catalog.md), [roots](../src/roots.rs) and [detection](../src/detect/) identify the source store and destination installation. A program's presence and a readable store are independent.
2. **Read.** A native [reader](../src/reader/) reconstructs ordered entries and metadata. The active branch, recorded forks and separately stored children require different treatment. [Native format notes](harnesses/README.md) document the evidence.
3. **Select.** [Hop](../src/hop.rs) chooses history according to the request. A stored summary, a source-model run and a destination [native compaction](../src/native_compaction.rs) have different effects. [Transfer options](usage/what-travels.md) describes the user-visible trade-offs.
4. **Plan.** [Tool conversion](../src/tools.rs), [policy](../src/policy.rs) and the [writer plan](../src/writer/plan.rs) shape the output for the destination. [Strict checks](../src/strict.rs) run before the write.
5. **Write.** A [writer](../src/writer/) creates a native session or invokes a supported importer. [Children](../src/children.rs) follow the parent. The [registry](../src/registry.rs) records mappings used by later fork transfers and duplicate notices.
6. **Report.** The [manifest](../src/manifest.rs) accounts for conversion losses. An optional prompt starts the destination. A failed prompt or child write can leave a valid parent. Preserve the receipt and [handle partial outcomes](usage/troubleshooting.md#moving-a-session).

`dump` and `write` split this pipeline at the [interchange document](session-interchange-spec.md). `document opencode` exposes the native import representation. [Work](../src/work.rs) and [handoff](../src/handoff.rs) use a project path and Git state when no readable history exists.

## The adapter

Each [harness adapter](../src/harnesses/) owns decisions about the native agent. Its [catalog entry](../catalog/harnesses.json) supplies platform and launch metadata. The reader, detector and optional writer live in their respective modules. The registry maps an ID to the adapter.

## The traits

| Interface | Decisions |
| --- | --- |
| `Harness` identity and store | `id`, `reader` and `destination` identify the adapter. Root and store methods locate native files, apply environment variables and detect ownership. |
| `Harness` history | `read_file`, `read_bound`, `read_all_branches` and `read_all_branches_by_id` route file, room-binding and branch reads. `resume_refusal` explains interactive limits. |
| `Harness` process integration | `summary_command`, `parse_summary_reply` and `after_summary` implement summarization. `ask_command`, `parse_ask_reply` and `after_ask` own headless turns. `models` and `parse_models` supply model lists. |
| `Harness` chat | `user_origin` distinguishes typed and injected prompts. `chat_hook_output`, `chat_launch` and `chat_mcp_target` connect native sessions to the service. |
| `Destination` | `writer`, `validate_write`, `claims_id`, `links_children` and `links_forks` govern the new session. Protocol, model, shell, payload, image and tool methods control replay. |
| `Writer` | `new_id`, `child_id` and `child_ids_hold_root` choose identities. The implementation commits the native representation and reports its location. |
| `InterchangeDocument` | `source_tool_map` and `document` prepare a native interchange file for supported destinations. |

## The registry

`harnesses::get` selects a single implementation. `harnesses::all` follows `HarnessId::ALL`. A read-only adapter returns `None` from `destination()`. Destination lookup and writer selection refuse unsupported writes before planning. Inspect [the traits and registry](../src/harnesses/mod.rs) for signatures.

## What stays generic

Shared code handles process deadlines, JSON output, temporary folders, the transfer pipeline, branch and child orchestration, tool dispatch, strict validation, receipts and failure recovery. A new format-specific rule belongs with its adapter. Local model runs use [ask](../src/ask.rs) and [models](../src/models.rs). The remote path uses the [provider integration](../src/chat/remote/provider.rs). An installed harness and a direct API endpoint have different trust boundaries.

## Reading a session of any size

[ADR-0004](adr/ADR-0004-size-agnostic-session-reads.md). A reader that decodes the whole file into
`serde_json::Value`s before it builds holds about five times the file. Three more `Reader` methods
(`overview`, `read_clipped`, `read_streamed`, with defaults over `list_all` and `read`) answer without
that. Claude Code, Codex and Pi have their own. The shared code is `src/reader/clip.rs`; the guide for
callers is [reading-large-sessions](reading-large-sessions.md).

**The threshold.** `reader::STREAM_FROM_BYTES` is 16 MiB. A file at or under it is read as always
(`json::read_jsonl`: `read_to_string`, lines decoded on up to 8 threads, the digest on another) and
its records are then clipped in place. A file over it is read by `clip::decode_streaming`.

**How the streaming decode clips.** The file is read with `BufRead::read_until(b'\n')` into one
reused buffer. Each line is decoded by a `serde::de::DeserializeSeed` (`clip::Seed`) that builds the
`Value` itself: when the decoder hands over a string longer than `max_string_bytes`, the seed keeps a
prefix cut at a UTF-8 boundary and the rest is dropped, so the whole text is never held. Object keys
keep their order (`preserve_order`). Numbers, booleans and nulls are copied. Paths a reader parses and
must see whole (Codex's `payload.arguments` and `payload.input`) are in a keep list the seed does not
cut; the whole-then-clip way applies the same list, so the two give the same records.
`clip::tests::decoding_clipped_equals_decoding_whole_then_clipping` pins that.

**Why the history is the same.** Clipping is done on the source records, before a reader reads them,
and only shortens strings. The reconstruction and the build the full read runs (Claude Code:
`order::reconstruct` and `Builder`; Pi: `active_branch` and `Builder`; Codex: `rolled_back` and
`Builder`) look at the structure of the records: their types, ids, parent links, roles, and the start
of a few texts. They run unchanged on the clipped records, so the same rows are on the resumed
branch, in the same order, merged into the same entries, with the same ids. The tests compare entry
counts, ids, kinds and order with the full read on every fixture, at several limits, with the streaming
threshold forced to zero and not. A text a reader builds from several clipped blocks is shorter than
the full one, never longer.

**`source_sha256`.** The digest of the file's bytes, as the full read gives it. The streaming decode
feeds every byte it reads, in order, to `sha256::Sha256` (`update` per line), so the fingerprint costs
no second pass. A leading BOM is hashed, as the full read hashes it, and dropped before the first
line is decoded.

**A cut-off last line.** A line that does not parse is held until the next non-blank line shows whether
it was the last. A later line makes it an error naming `<file>:<line>`, the full read's message; at the
end it becomes the session's `Unfinished` entry, as text, clipped.

**Memory.** Past the threshold the file's text is never held. What is held is the clipped records (a
string is at most the limit; the structure is small), the entries built from them, and one line. The
largest record, an image pasted into a prompt, bounds the buffer. In the 229 MiB measurement the
clipped read peaks at 70 MiB against 612 MiB for the full read.

**`overview`.** Claude Code, Codex and Pi find the one file from the id and run the listing's own
code on it: `peek` (Claude Code, Pi) over `json::peek_ends` (first 128 KiB, last 384 KiB) or Codex's
`list_in` limited to that thread (`only`), then the store's other facts the listing adds. The file name
is matched exactly, the rows are not decoded beyond the windows. `reader::pick_overview` turns zero or
several matches into `Lookup::NotFound` or `Lookup::Ambiguous`. The default is `list_all` and the same
pick.

**`read_streamed` and the re-read by offset.** Claude Code and Pi do two passes:

1. A clipped pass, `clip::clipped_rows` at the smallest limit, which keeps each record's byte offset
   (`ClippedRows::offsets`). `parse_planned` runs the full build on it, and returns, beside the
   session, the `Plan`: the read order of the rows (`order`), which are on the branch (`on_branch`)
   and, for Claude Code, how many `Relinked` entries follow.
2. A second build with the same `Builder`, fed the **full** rows in the plan's order, each read back
   by its offset (`clip::RowReader::row_at`, a seek only where the order jumps). After each row,
   `Builder::take_final` hands over the entries no later row can change and leaves a placeholder, so
   the builder's indexes stay valid. Only the entries still open stay: the step or results being
   collected, a compaction waiting for its summary, and the last conversation entry, which an
   interruption marker may mark aborted. A compaction's `kept_from`, which needs every later entry,
   is taken from the clipped pass. Every handed-over entry's id is checked against the clipped
   pass's: a mismatch is an error, not a wrong answer.

A Pi session with `context_edit` records, which rewrite earlier records, and a Codex rollout, are read
whole first and handed over entry by entry.

**`wire::DocumentWriter`.** `to_document` projects a session into the interchange document in memory.
`message_of(entry, n)` is its one-entry step (an entry is one message; `messages_of` is `message_of`
over the conversation entries), and `DocumentWriter` writes the document around it to an `io::Write`:
`{"meta":…,"library":…,"messages":[` at `new`, each message from `entry`, `entry_with` or `message`,
then `]`, the branches if any, `}` at `finish`. The bytes are those of `to_writer(to_document(..))`; a
test compares them on every fixture. The document opens with `meta`, which a streamed read has only at
the end, so `Reader::read_streamed_with_meta` hands over the clipped pass's meta first (the first
pass's records are clipped at 1 KiB: the same, unless a fact of the meta is longer) and `finish` checks
it against the final one, refusing rather than closing a wrong document.

**A boxed reader.** `reader::for_harness` boxes the adapters' `&'static dyn Reader`, and `impl Reader
for &R` in `src/harnesses/mod.rs` forwards each method. A method added to `Reader` is forwarded there
too, or a boxed reader runs the trait's default; `a_boxed_or_borrowed_reader_forwards_the_three_reads`
holds it.

## Adding a harness

1. Record a sanitized native conversation and identify the upstream version. Describe its files, ID format, role boundaries, tool records, branch behavior and resume command. Keep unsupported capabilities explicit.
2. Add the ID and parsing rules in `src/model/harness.rs`, roots in `src/roots.rs` and [catalog data](reference/harness-catalog.md). Include the executable overrides in CLI parsing and help. For a managed program, update Vago's catalog and evidence too.
3. Implement a reader and store detector. Register their modules and layout. Handle ambiguous IDs and partially written records. Add canonical tool parsing in `src/model/tool.rs` where appropriate.
4. Implement `Harness` and register it in `harnesses::get` and the enumeration. Check bound reads, provenance, executable lookup, launch, summary, cleanup and tool restrictions. Keep a source-only adapter until writes are supported.
5. For a destination, implement `Writer` and `Destination`. Define ID allocation, supported options, tools, images, branch losses and import verification. Record the verified interactive resume and start forms separately.
6. Add fixtures and coverage for the reader, writer, detector, shared fixture helpers, bus origin and capability tables. Update the adapter exclusions and ID variants in `tests/architecture.rs`. Exercise a destination with the real harness before claiming support.
7. Update the [compatibility matrix](usage/harnesses/README.md), harness guide, [tool tables](tool-conversion-tables.md), configuration and verification records. Keep example results tied to an actual build.

## Changing a harness

Check the installed program, its native layout and the [catalog](reference/harness-catalog.md) independently. A version can keep its executable path while changing its storage or tool schema. Capture the old and new behavior in fixtures. Use [the regression plan](verification/harness-regression-plan.md) to choose further coverage.

## The live runner's table

[The live runner](live-tests.md) isolates installations according to [its own table](../tests/live/harnesses.json). `tests/live_table.rs` compares the executable, npm package, CLI flag, store variable and OpenCode isolation variables with the embedded catalogs. Update affected entries together.

## The architecture test

[The architecture test](../tests/architecture.rs) detects production branches on concrete harness IDs outside adapter code. It scans Rust sources in the core and desktop backend, recognizes test-only items and skips adapter files. Keep the lists of recognized variants and adapter paths current. A new generic caller should ask the adapter for a capability.
