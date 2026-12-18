---
adr_id: ADR-0006
version: 1
title: Antigravity CLI enters as a source; its writer waits for agy to open what mukade wrote
status: Accepted
author: Alfio Caprino
scope:
  paths:
    - src/model/harness.rs
    - catalog/harnesses.json
    - src/roots.rs
    - src/protobuf.rs
    - src/reader/antigravity.rs
    - src/writer/antigravity.rs
    - src/harnesses/antigravity.rs
    - src/detect/antigravity.rs
  modules:
    - "mukade::model"
    - "mukade::reader"
    - "mukade::protobuf"
    - "mukade::harnesses"
  domains:
    - harness-support
    - dependency-policy
governs_symbols:
depends_on:
  - ADR-0002
created_from_task: antigravity-cli-support
proposed_on: 2026-11-28
proposed_at_sha: b9cf447782fd149c94f959953b0a192e1caeda25
accepted_on: 2026-11-28
accepted_at_sha: 5d74fb660287d8e4fed76756f4873783bf00fd5f
last_verified_sha: null
retired_on: null
retired_reason: null
supersedes:
superseded_by: null
changes:
  - 2026-11-29: amendment: agy opens a database written from scratch; the writer is feasible.
  - 2026-11-29: agy 1.5.20 continued a conversation mukade wrote; Antigravity is a destination.
  - 2026-11-29: both amendments accepted by the owner; decision 1 is superseded by them.
---

# ADR-0006: Antigravity CLI enters as a source; its writer waits for agy to open what mukade wrote

<!-- adr-header:start -->
Version 1 · Proposed 2026-11-28 by Alfio Caprino · Accepted 2026-11-28 · Amendments accepted 2026-11-29
<!-- adr-header:end -->

## Amendment 2026-11-29: agy opens a database it did not write

Decision 2's question is answered for the format: agy 1.5.19 listed and continued, with its
history, a conversation database written from scratch
([verification](../verification/2026-11-29-agy-writer-question.md)). The writer is built next;
the condition to register it stands: a database **mukade** wrote must be listed and opened by agy.

**Met the same day.** agy 1.5.20 listed and continued a conversation mukade wrote
([verification](../verification/2026-11-29-agy-writer-live.md)): Antigravity is a destination.

## Context and Problem Statement

The owner uses Google's Antigravity CLI (`agy`, 1.5.19, installed with winget) beside the six
harnesses mukade supports, and asked for its support, writer included
(design: [2026-11-28-antigravity-cli-design.md](https://github.com/acaprino/mukade/blob/70f1e2617dc1558499f4af7f5f326f82e3c06ee6/docs/superpowers/specs/2026-11-28-antigravity-cli-design.md)).

What was found on 2026-11-28:

- agy keeps one SQLite database per conversation, `~/.gemini/antigravity-cli/conversations/<id>.db`,
  schema version 1 with seven tables, every blob unencrypted protobuf. The schema is the same at
  1.2.0 (pond's fixtures) and 1.5.19 (the owner's store). The persistence reference's claim that
  Antigravity keeps no local transcript is out of date.
- agy has no variable that moves its store, and on Windows it ignores `USERPROFILE` and `HOME`:
  a store of agy's cannot be isolated for a test.
- A copied database written by agy resumes in another home (agyh). Whether agy opens a database
  synthesized from another harness's conversation is not known.
- The `.proto` files exist only inside Google's closed binary.

## Decision Drivers

- The owner chose the scope "everything, writer too", tests on pond's fixtures now and a live
  check with the installed agy later.
- mukade writes nothing a destination could refuse (ADR-0002, INV-004 there).
- No dependency for a few hundred lines of code; no vendored files of unclear provenance.

## Decision

1. **Antigravity CLI is mukade's seventh harness, `antigravity`, and a source only for now**
   (`Harness::destination()` is `None`, ADR-0002 decision 3). A hop or write into it is refused
   with exit code 2 before anything is planned.
2. **Its writer is registered only after agy itself lists and opens a conversation database
   mukade wrote** (`agy conversations list`, `agy --conversation <id>`), recorded under
   `docs/verification/` with the agy version. If agy will not open one, Antigravity stays a source
   plus a handoff destination, and this record says so.
3. **mukade's own variable names the store**: `MUKADE_AGY_HOME`, marked `env_is_mukades_own` in
   the catalog. It moves only where mukade reads; the adapter sets no variable on agy's processes.
   The default is `~/.gemini/antigravity-cli` on every platform.
4. **The reader gates on what it was verified against**: `user_version` 1, the seven tables, every
   step of `step_format` 0. Anything else is refused with what was found, and the listing still
   names the conversation with that reason. A legacy `.pb` without a database is listed as
   unreadable (its key is agy's own).
5. **The protobuf wire format is mukade's own code** (`src/protobuf.rs`: varints, length-delimited
   fields, the two fixed widths; unknown fields skipped, groups refused). No protobuf crate, no
   `.proto` files.
6. **A live database is opened read-only**, never `immutable`, never checkpointed; last activity is
   the newer time of the database and its non-empty WAL.

## Consequences

- Good: Antigravity conversations list, read and dump like the others; the desktop window lists
  them with one of Sigrid's icons.
- Good: no new dependency.
- Bad: tests cannot isolate a real agy on Windows; the live check writes into the owner's real
  store only with the owner's go-ahead in that run, and removes what it wrote.
- Bad: until slice 02 the reader keeps tool calls, their results and other step types as internal
  entries with their payload, not as calls.

## Verification

- `tests/antigravity_reader.rs` on pond's agy 1.2.0 capture (`fixtures/antigravity`, Apache-2.0,
  with its NOTICE), run by CI on Linux and Windows.
- `src/protobuf.rs` round-trip unit test.
